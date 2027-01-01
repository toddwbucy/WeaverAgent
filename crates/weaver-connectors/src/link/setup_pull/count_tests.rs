//! The bytes a fetch counts where its partial cannot be written.

use super::tests::{answer, fetch_abc, quick};
use super::*;
use crate::link::client::Link;
use crate::link::fake_server::FakeServer;

const REFUSED: &str = "WEAVER_TEST_WRITES_REFUSED";

/// **Bytes received and not written are counted in the fault.** The test
/// runs itself again in a process whose files may hold no byte, so the
/// partial's write fails. Perturbation: count after the write, and the fault
/// counts 0.
#[test]
fn bytes_received_and_not_written_are_counted() {
    if std::env::var_os(REFUSED).is_none() {
        let name = "link::setup_pull::count_tests::bytes_received_and_not_written_are_counted";
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture"])
            .env(REFUSED, "1")
            .output()
            .unwrap();
        let out = String::from_utf8_lossy(&run.stdout);
        assert!(
            run.status.success() && out.contains("1 passed"),
            "{out}{}",
            String::from_utf8_lossy(&run.stderr)
        );
        return;
    }
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: both calls change this process alone, which runs this test
    // alone: a write past the limit then fails rather than kills.
    unsafe {
        libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
        assert_eq!(libc::setrlimit(libc::RLIMIT_FSIZE, &none), 0);
    }
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let server = FakeServer::start().await;
        let link = Link::new(server.link(Plane::Admin)).unwrap();
        let serving = async {
            let serving = ToClient::Serving {
                blob: super::tests::SHA.to_owned(),
                bytes: 3,
                offset: 0,
            };
            answer(&server, serving, b"abc").await;
            std::future::pending::<()>().await;
        };
        tokio::select! {
            fetched = fetch_abc(link, quick()) => match fetched {
                Fetched::Fault(why, sent) => {
                    assert!(why.starts_with("writing "), "{why}");
                    assert_eq!(sent, 3, "the bytes received");
                }
                _ => panic!("the fetch did not end in a fault"),
            },
            () = serving => unreachable!(),
        }
    });
}
