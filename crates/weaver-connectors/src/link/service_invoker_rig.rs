//! **What the service invoker's tests stand on**: the agent they name and an
//! invoker on the fake service.

use super::admin_con::Invoker;
use super::entries::Entries;
use super::fake_service::FakeService;
use super::frames::{Principal, VerbFault, VerbOutcome};
use super::service_invoker::ServiceInvoker;
use super::tests::SOON;
use std::time::Duration;

pub const AGENT: &str = "karl";

pub fn person() -> Principal {
    Principal::Person {
        person_id: "pe-0123456789abcdef".to_owned(),
    }
}

/// An invoker of the fake, its entries attached, its poll short.
pub fn invoker(fake: &FakeService, bound: Duration) -> (ServiceInvoker, Entries) {
    let mut invoker = ServiceInvoker::new(&fake.socket, AGENT, bound);
    invoker.poll = Duration::from_millis(50);
    let entries = Entries::new("admin-con");
    invoker.attach(&entries);
    (invoker, entries)
}

pub async fn install(
    invoker: &ServiceInvoker,
    sha: &str,
    bytes: &[u8],
) -> Result<VerbOutcome, VerbFault> {
    tokio::time::timeout(SOON, invoker.install_loop(AGENT, sha, bytes, &person()))
        .await
        .expect("the install was answered in time")
}
