//! **The save points kept through admin-con's invoker**
//! (`weaver-admin-operator-contract` section 8.22), against the fake
//! service.

use super::admin_con::Invoker;
use super::admin_service::{self, KeepAsk, SavePointMark};
use super::fake_service::FakeService;
use super::frames::{Principal, VerbFault, VerbOutcome};
use super::service_invoker::ServiceInvoker;
use super::tests::SOON;
use serde_json::{Value, json};
use std::time::Duration;

const AGENT: &str = "karl";

fn person() -> Principal {
    Principal::Person {
        person_id: "pe-0123456789abcdef".to_owned(),
    }
}

fn service(speaks: u64) -> (FakeService, ServiceInvoker) {
    let fake = FakeService::start(&admin_service::lines(speaks), "unloaded");
    fake.with(|s| s.speaks = speaks);
    let mut invoker = ServiceInvoker::new(&fake.socket, AGENT, SOON);
    invoker.poll = Duration::from_millis(50);
    (fake, invoker)
}

async fn ask(invoker: &ServiceInvoker, asked: &KeepAsk) -> Result<VerbOutcome, VerbFault> {
    tokio::time::timeout(
        SOON,
        Invoker::keep_save_points(invoker, AGENT, asked, &person()),
    )
    .await
    .unwrap()
}

async fn answer(invoker: &ServiceInvoker, asked: &KeepAsk) -> (Option<i32>, Value) {
    let outcome = ask(invoker, asked).await.unwrap();
    assert_eq!(outcome.verb, "keep-save-points");
    (outcome.exit_code, outcome.answer.unwrap())
}

fn mark(digit: &str, owner: &str) -> SavePointMark {
    SavePointMark {
        save_point: digit.repeat(64),
        owner: owner.to_owned(),
    }
}

/// **Each form reaches the service and its answer comes back untouched**: the
/// number, a mark put twice with the same answer, a mark on a digest the
/// listing lacks, and an unmark of one that stands and of one that is gone.
/// The listing then names the number and each line's owners.
///
/// Perturbations: ask `mark` where `unmark` was asked, or answer the listing
/// without `marks`.
#[tokio::test]
async fn each_form_reaches_the_service_and_is_answered() {
    let (fake, invoker) = service(14);
    fake.with(|s| {
        s.save_points = json!({"kind": "save_points", "lines": [{"sha256": "a".repeat(64)}]})
    });
    assert_eq!(invoker.grants().await.unwrap().len(), 25);
    assert!(invoker.speaks_keep());
    let kept = |keep: u64, marks: Value| {
        (
            Some(0),
            json!({"kind": "save_points_kept", "keep": keep, "marks": marks}),
        )
    };
    let stands = json!([{"save_point": "a".repeat(64), "owner": "person"}]);
    let put = KeepAsk::Mark(mark("a", "person"));
    let off = KeepAsk::Unmark(mark("a", "person"));
    assert_eq!(
        answer(&invoker, &KeepAsk::Keep(3)).await,
        kept(3, json!([]))
    );
    assert_eq!(answer(&invoker, &put).await, kept(3, stands.clone()));
    assert_eq!(answer(&invoker, &put).await, kept(3, stands));
    assert_eq!(
        answer(&invoker, &KeepAsk::Mark(mark("b", "person"))).await,
        (
            Some(0),
            json!({"kind": "save_point_not_here", "save_point": "b".repeat(64)})
        )
    );
    let listed = tokio::time::timeout(SOON, invoker.save_points(AGENT, &person()))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        listed.answer,
        Some(json!({"kind": "save_points", "keep": 3,
            "lines": [{"sha256": "a".repeat(64), "marks": ["person"]}]}))
    );
    assert_eq!(answer(&invoker, &off).await, kept(3, json!([])));
    assert_eq!(answer(&invoker, &off).await, kept(3, json!([])));
    let principal = json!({"kind": "person", "person_id": "pe-0123456789abcdef"});
    let asks = fake.with(|s| s.keeps.clone());
    assert_eq!(asks[0], json!({"keep": 3, "principal": principal}));
    let object = json!({"save_point": "a".repeat(64), "owner": "person"});
    assert_eq!(asks[1], json!({"mark": object, "principal": principal}));
    assert_eq!(asks[4], json!({"unmark": object, "principal": principal}));
    assert_eq!(asks.len(), 6);
}

/// **A mark past the hundredth is the root program's refusal**, carried as it
/// came: exit 1, `keep_refused` naming `count`.
///
/// Perturbation: drop the fake's bound.
#[tokio::test]
async fn a_refusal_is_carried_as_it_came() {
    let (fake, invoker) = service(14);
    fake.with(|s| {
        s.save_points = json!({"kind": "save_points", "lines": [{"sha256": "a".repeat(64)}]});
        s.marks = (0..100u64)
            .map(|n| mark("a", &format!("tp-{n:016x}")))
            .collect();
    });
    assert_eq!(
        answer(&invoker, &KeepAsk::Mark(mark("a", "person"))).await,
        (Some(1), json!({"kind": "keep_refused", "cause": "count"}))
    );
}

/// **A value out of its shape is not sent**: `not_started` before a
/// connection opens.
///
/// Perturbation: drop the invoker's `admitted` check.
#[tokio::test]
async fn a_value_out_of_shape_is_not_sent() {
    let (fake, invoker) = service(14);
    for asked in [
        KeepAsk::Keep(0),
        KeepAsk::Keep(1001),
        KeepAsk::Mark(mark("A", "person")),
        KeepAsk::Unmark(mark("a", "nobody")),
    ] {
        let fault = ask(&invoker, &asked).await.unwrap_err();
        assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    }
    assert!(
        fake.with(|s| s.asked.is_empty()),
        "no connection was opened"
    );
}

/// **A service of version 13 is opened at 13 and sent no such ask**: it is
/// asked the connector's own, 15, once more and held at 13, and the invoker states no `keep`.
///
/// Perturbations: drop `Sent::needs`'s arm, or state `keep` from version 13.
#[tokio::test]
async fn a_version_13_service_is_sent_no_keep() {
    let (fake, invoker) = service(13);
    assert_eq!(invoker.grants().await.unwrap().len(), 24);
    invoker.grants().await.unwrap();
    assert_eq!(fake.with(|s| s.asked.clone()), [15, 13, 15, 13]);
    assert_eq!(invoker.version(), Some(13));
    assert!(!invoker.speaks_keep());
    assert!(invoker.speaks_replay());
    let fault = ask(&invoker, &KeepAsk::Keep(2)).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(fault.message.contains("speaks version 13"), "{fault:?}");
    assert!(fake.with(|s| s.keeps.is_empty()));
}
