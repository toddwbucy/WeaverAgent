//! **The drain before a verb over a source that never runs dry** (Spec
//! section 5, rule 9): its bound, which no socket holds long enough to test.

use super::drain_feed;
use crate::link::client::{Connect, Link};
use crate::link::fake_server::FakeServer;
use crate::link::feed_door::FeedSource;
use crate::link::frames::{FromClient, Plane};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The bound the drain is given.
const BOUND: Duration = Duration::from_millis(100);

/// When the source gives up and runs dry, so that a drain with no bound of
/// its own ends and fails the test rather than hangs it.
const GIVES_UP: Duration = Duration::from_secs(1);

/// **What the code under test logs on this thread**, each event's message.
#[derive(Clone, Default)]
struct Said(Arc<Mutex<Vec<String>>>);

impl tracing::Subscriber for Said {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        struct Message<'a>(&'a mut Vec<String>);
        impl tracing::field::Visit for Message<'_> {
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                if field.name() == "message" {
                    self.0.push(format!("{value:?}"));
                }
            }
        }
        event.record(&mut Message(&mut self.0.lock().unwrap()));
    }

    fn enter(&self, _: &tracing::span::Id) {}

    fn exit(&self, _: &tracing::span::Id) {}
}

/// A source with a read always ready, once `waits` reads have waited.
struct Endless {
    waits: u32,
    started: Instant,
    reads: u64,
    dry: bool,
    /// The log, and what it held as the first read came.
    said: Said,
    at_first_read: Option<Vec<String>>,
}

impl FeedSource for Endless {
    fn is_open(&self) -> bool {
        !self.dry
    }

    fn settle_due(&self) -> bool {
        false
    }

    async fn settle(&mut self) -> Vec<FromClient> {
        Vec::new()
    }

    async fn read(&mut self) -> Vec<FromClient> {
        self.at_first_read
            .get_or_insert_with(|| self.said.0.lock().unwrap().clone());
        if self.waits > 0 {
            self.waits -= 1;
            tokio::task::yield_now().await;
        }
        self.reads += 1;
        self.dry = self.started.elapsed() >= GIVES_UP;
        Vec::new()
    }

    fn caught(&self) -> bool {
        self.dry
    }

    fn drain_note(&self, bound: Duration) -> String {
        format!("still reading at {bound:?}")
    }
}

/// **The drain ends at its bound though a read is always ready** (Spec
/// 7.11), in the loop that reads without waiting and in the loop that waits
/// for the `idle`, which a source whose first read waits goes straight to.
///
/// **It says that it begins before its first read**, once (rule 9): a test of
/// a stop against a drain waits for that line.
///
/// Perturbations (each measured 2026-12-30): take the deadline after the
/// first loop, with no check inside it, and the first row is read until the
/// source gives up; drop the second loop's check, and the second is. Measured
/// 2027-01-01: drop the line, or log it after the reads, and the test fails.
#[tokio::test]
async fn the_drain_ends_at_its_bound_over_a_source_that_never_runs_dry() {
    let server = FakeServer::start().await;
    let link = Link::new(server.link(Plane::Admin)).unwrap();
    let (_held, attempt) = tokio::join!(
        server.admit(15),
        link.connect(FromClient::Hello {
            agent: "karl".into(),
            plane: Plane::Admin,
            tail: None,
            ceiling: None,
            door: None,
            no_transfer: None,
            uid: None,
            capabilities: None,
        })
    );
    let Connect::Admitted(conn) = attempt else {
        panic!("admitted by the fake server");
    };
    for (waits, loop_read) in [(0, "without waiting"), (1, "waiting for the idle")] {
        let said = Said::default();
        let _log = tracing::subscriber::set_default(said.clone());
        let mut source = Endless {
            waits,
            started: Instant::now(),
            reads: 0,
            dry: false,
            said,
            at_first_read: None,
        };
        assert!(drain_feed(&conn, &mut source, BOUND).await.is_ok());
        assert!(
            !source.dry,
            "{loop_read}: read until the source gave up, {} reads",
            source.reads
        );
        assert!(source.started.elapsed() >= BOUND, "{loop_read}");
        assert_eq!(
            source.at_first_read.as_deref(),
            Some(&["the drain before a verb begins".to_string()][..]),
            "{loop_read}"
        );
    }
    conn.close().await;
}
