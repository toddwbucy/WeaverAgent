//! conforms: web-the-state-is-seeded-at-version-6
//!
//! **The agent's state seeded through admin-con's invoker** (Spec 7.7;
//! `weaver-admin-operator-contract` section 8.14, as WeaverAgent #762 merged
//! it, main `8d4b9556`): `seed_state` against the fake service at version
//! 6, its frame carried byte for byte and its answer as admin wrote it; a
//! frame checked before a byte is sent; and a version 5 service, which is
//! never sent it.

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

/// The sixteen lines a version 6 service may grant, as version 5's.
const SIXTEEN: [&str; 16] = [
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
    "check-model",
];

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

async fn seed(
    invoker: &ServiceInvoker,
    sha256: &str,
    bytes: &[u8],
) -> Result<VerbOutcome, VerbFault> {
    tokio::time::timeout(SOON, invoker.seed_state(AGENT, sha256, bytes, &person()))
        .await
        .expect("the seed was answered in time")
}

/// **Version 6 names version 5's sixteen lines** (the contract's sections
/// 8.3 and 8.14): `seed_state` is asked by `seed`, so no line is added.
///
/// Perturbation (measured 2026-12-11): open at 5 (`VERSION`), and the pin
/// on the version opened fails.
#[test]
fn version_6_names_version_5s_sixteen_lines() {
    assert_eq!(admin_service::SEED_VERSION, 6);
    assert_eq!(admin_service::lines(6), SIXTEEN.to_vec());
    assert_eq!(admin_service::lines(6), admin_service::lines(5));
}

/// **Version 7 names version 6's sixteen lines** (the contract's version
/// 7, WeaverAgent's #771): it adds the run's time to the final lines and no
/// line. admin-con opens at 8 (section 8.16), which
/// `the_ceiling_bound_holds_every_line_admin_con_names` pins.
///
/// Perturbation (measured 2026-12-12): open at 6 (`TIMED_VERSION`), and the
/// pin on the version that carries the time fails.
#[test]
fn version_7_names_version_6s_lines() {
    assert_eq!(admin_service::TIMED_VERSION, 7);
    assert_eq!(admin_service::lines(7), admin_service::lines(6));
}

/// **The seed is carried as sent and answered as admin wrote it** (Spec
/// 7.7; the contract's section 8.14): at version 6 the invoker states
/// `seed`; the seed is a verb ask by `seed`, its own ask on the socket,
/// the frame's bytes reaching the service exactly, answered by `ran` with
/// `state_seeded` naming the prompt's digest and length, a save point, and
/// each entry's key, digest and length in the order sent. The principal
/// reaches the service, and nothing raises an entry.
///
/// Perturbation (measured 2026-12-11): send the seed as an
/// `install_prompt`, and the service answers `prompt_seeded` over the whole
/// frame.
#[tokio::test]
async fn the_seed_is_carried_as_sent_and_answered_as_admin_wrote_it() {
    let fake = FakeService::start(&SIXTEEN, "unloaded");
    let (invoker, entries) = invoker(&fake);
    assert_eq!(invoker.grants().await.unwrap(), SIXTEEN);
    assert_eq!(invoker.version(), Some(10));
    assert!(Invoker::speaks_seed(&invoker));

    let done = seed(
        &invoker,
        &sha256_hex(EXAMPLE.as_bytes()),
        EXAMPLE.as_bytes(),
    )
    .await
    .unwrap();
    assert_eq!(
        (done.verb.as_str(), done.agent.as_str(), done.exit_code),
        ("seed", AGENT, Some(0))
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
        vec![("seed".to_owned(), person())]
    );
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **A seed is checked before a byte is sent** (Spec 7.7; the contract's
/// section 8.14, "a connector checks all of this before it sends"): bytes
/// whose digest is not the one named, a frame whose entry's value is null,
/// one naming a key twice, and one whose prompt holds a control character
/// are each `not_started`, nothing reaching the service.
///
/// Perturbation (measured 2026-12-11): drop the frame's check in
/// `seed_state`, and the null value reaches the service, which refuses it
/// naming `entries`.
#[tokio::test]
async fn a_seed_is_checked_before_a_byte_is_sent() {
    let fake = FakeService::start(&SIXTEEN, "unloaded");
    let (invoker, entries) = invoker(&fake);
    assert_eq!(invoker.grants().await.unwrap(), SIXTEEN);
    let fault = seed(&invoker, &"a".repeat(64), EXAMPLE.as_bytes())
        .await
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(fault.message.contains("digest"), "{fault:?}");
    for frame in [
        r#"{"prompt":"p","entries":[{"key":"k","value":null}]}"#,
        r#"{"prompt":"p","entries":[{"key":"k","value":1},{"key":"k","value":2}]}"#,
        "{\"prompt\":\"p\u{1}\",\"entries\":[]}",
    ] {
        let fault = seed(&invoker, &sha256_hex(frame.as_bytes()), frame.as_bytes())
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

/// **A version 5 service is sent no seed** (Spec 7.2, 7.7): the invoker
/// opens at 6, is refused, and opens at 5; the seed is then `not_started`
/// naming the version, nothing of it reaches the service, and the invoker
/// states no `seed`.
///
/// Perturbation (measured 2026-12-11): drop `Sent::needs`'s arm for the
/// seed, and its line reaches the version 5 service, which refuses it
/// `ask_malformed`.
#[tokio::test]
async fn a_version_5_service_is_sent_no_seed() {
    let fake = FakeService::start(&SIXTEEN, "unloaded");
    fake.with(|s| s.speaks = 5);
    let (invoker, entries) = invoker(&fake);
    assert_eq!(invoker.grants().await.unwrap(), SIXTEEN);
    let fault = seed(
        &invoker,
        &sha256_hex(EXAMPLE.as_bytes()),
        EXAMPLE.as_bytes(),
    )
    .await
    .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(fault.message.contains("speaks version 5"), "{fault:?}");
    assert_eq!(invoker.version(), Some(5));
    assert!(!Invoker::speaks_seed(&invoker));
    assert!(Invoker::speaks_check(&invoker));
    assert_eq!(
        fake.with(|s| s.asked.clone())[..2],
        [admin_service::VERSION, 5]
    );
    assert!(fake.with(|s| s.seeds.is_empty()));
    assert!(fake.with(|s| s.ran.is_empty()), "nothing ran");
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}
