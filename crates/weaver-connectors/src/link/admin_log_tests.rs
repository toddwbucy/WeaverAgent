//! conforms: web-the-admin-log-comes-through-the-service
//!
//! **admin-con's reader of the admin log, against the fake service** (Spec
//! 2.14, 7.2; `weaver-admin-operator-contract` section 8.6): each message
//! becomes its entry, `own` is the service's judgment, every gap is a
//! discontinuity, and each word the log connection can meet is placed. No
//! test reads a file or reaches a service.

use super::admin_log::{self, SOURCE};
use super::admin_service::{Discontinuity, LogEvent, Purpose, Refused, word};
use super::client::Backoff;
use super::entries::Entries;
use super::fake_service::FakeService;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

const SOON: Duration = Duration::from_secs(10);

const SHORT: Backoff = Backoff {
    base: Duration::from_millis(20),
    cap: Duration::from_millis(40),
};

struct Reading {
    entries: Entries,
    ceiling: Arc<admin_log::Ceiling>,
    _stop: watch::Sender<bool>,
    task: tokio::task::JoinHandle<()>,
}

fn follow(fake: &FakeService, backoff: Backoff) -> Reading {
    let entries = Entries::new("admin-con");
    let (stop, shutdown) = watch::channel(false);
    let ceiling = Arc::new(admin_log::Ceiling::default());
    let task = admin_log::follow(
        fake.socket.clone(),
        "karl".into(),
        entries.clone(),
        backoff,
        ceiling.clone(),
        shutdown,
    );
    Reading {
        entries,
        ceiling,
        _stop: stop,
        task,
    }
}

/// A fake service at the one version the log opens at.
fn log_fake() -> FakeService {
    let fake = FakeService::start(&["show"], "idle");
    fake.with(|s| s.speaks = super::admin_service::VERSION);
    fake
}

/// The log connections the fake admitted.
fn logs(fake: &FakeService) -> usize {
    fake.with(|s| s.opened.iter().filter(|p| **p == Purpose::Log).count())
}

async fn wait_logs(fake: &FakeService, n: usize) {
    let until = tokio::time::Instant::now() + SOON;
    while logs(fake) < n {
        assert!(
            tokio::time::Instant::now() < until,
            "never {n} log connections"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    // The connection's sender stands once its opening is answered.
    tokio::time::sleep(Duration::from_millis(30)).await;
}

async fn wait_entries(entries: &Entries, n: usize) -> Vec<serde_json::Value> {
    let until = tokio::time::Instant::now() + SOON;
    loop {
        let pending = entries.pending();
        if pending.len() >= n {
            return pending.into_iter().map(|(_, e)| e).collect();
        }
        assert!(
            tokio::time::Instant::now() < until,
            "never {n} entries: {pending:#?}"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// The source of every entry, and each one's own field or marker.
fn shapes(entries: &Entries) -> Vec<String> {
    entries
        .pending()
        .into_iter()
        .map(|(source, e)| {
            if let Some(kind) = e["kind"].as_str() {
                format!("{source} failure {kind}")
            } else if e.get("discontinuity").is_some() {
                format!("{source} discontinuity")
            } else if e.get("oversized").is_some() {
                format!("{source} oversized")
            } else if e.get("unparsed").is_some() {
                format!("{source} text own={}", e["own"])
            } else {
                format!("{source} line own={}", e["own"])
            }
        })
        .collect()
}

/// **Each message is its entry, and `own` is the service's
/// `through_service`**, whatever the line's caller uid says: a line, a text
/// line, an oversized marker, and the two discontinuities.
///
/// Perturbation (measured 2026-11-27): judge `own` by the line's `uid`
/// against admin-con's real uid again, and the service's judgment is lost.
#[tokio::test]
async fn each_message_is_an_entry_and_own_is_the_services_judgment() {
    let fake = log_fake();
    let r = follow(&fake, SHORT);
    wait_logs(&fake, 1).await;
    // The log opens at the one version the service and admin-con speak.
    assert_eq!(
        fake.with(|s| s.asked.clone()),
        [super::admin_service::VERSION]
    );
    let me = unsafe { libc::getuid() };
    fake.log(&LogEvent::Line {
        line: json!({"verb": "load", "uid": me + 1}),
        through_service: true,
    });
    fake.log(&LogEvent::Line {
        line: json!({"verb": "load", "uid": me}),
        through_service: false,
    });
    fake.log(&LogEvent::Text {
        text: "not json".into(),
        through_service: true,
    });
    fake.log(&LogEvent::Oversized(9000));
    fake.log(&LogEvent::Discontinuity(Discontinuity::Truncated));
    fake.log(&LogEvent::Discontinuity(Discontinuity::Replaced));
    let got = wait_entries(&r.entries, 6).await;
    assert_eq!(
        shapes(&r.entries),
        [
            "admin_log line own=true",
            "admin_log line own=false",
            "admin_log text own=true",
            "admin_log oversized",
            "admin_log discontinuity",
            "admin_log discontinuity",
        ]
    );
    assert_eq!(got[0]["line"]["verb"], "load", "the line as admin wrote it");
    assert_eq!(got[2]["line"], "not json");
    assert_eq!(
        got[4]["discontinuity"],
        "admin.log was truncated; read from its start"
    );
    assert_eq!(
        got[5]["discontinuity"],
        "admin.log was replaced; read from its start"
    );
    assert!(r.entries.pending().iter().all(|(s, _)| s == SOURCE));
}

/// **Every gap is a discontinuity**: the service's close is one, and the
/// connection is reopened on the backoff; an opening admitted after a
/// refusal is one more, since lines appended meanwhile were not read; and
/// `opening_late` and `full` raise no failure.
///
/// Perturbation (measured 2026-11-27): drop the discontinuity at a reopen
/// after a refusal, and the gap reads as continuous.
#[tokio::test]
async fn a_close_and_a_reopening_after_a_refusal_are_each_a_discontinuity() {
    let fake = log_fake();
    let r = follow(&fake, SHORT);
    wait_logs(&fake, 1).await;
    fake.log_close();
    wait_logs(&fake, 2).await;
    fake.log(&LogEvent::Line {
        line: json!({"n": 1}),
        through_service: false,
    });
    wait_entries(&r.entries, 2).await;
    for passing in [word::OPENING_LATE, word::FULL] {
        fake.refuse(Some(Purpose::Log), passing);
        fake.log_close();
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    fake.with(|s| s.refuse = None);
    wait_logs(&fake, 3).await;
    fake.log(&LogEvent::Line {
        line: json!({"n": 2}),
        through_service: false,
    });
    wait_entries(&r.entries, 5).await;
    assert_eq!(
        shapes(&r.entries),
        [
            "admin_log discontinuity",
            "admin_log line own=false",
            "admin_log discontinuity",
            "admin_log discontinuity",
            "admin_log line own=false",
        ]
    );
    let got = r.entries.pending();
    assert!(
        got[3].1["discontinuity"]
            .as_str()
            .unwrap()
            .contains("was refused"),
        "{:?}",
        got[3].1
    );
}

/// **`log_behind` closes the connection with a discontinuity, and it is
/// reopened at once**, not on the backoff.
#[tokio::test]
async fn log_behind_is_a_discontinuity_reopened_at_once() {
    let fake = log_fake();
    let slow = Backoff {
        base: Duration::from_secs(30),
        cap: Duration::from_secs(30),
    };
    let r = follow(&fake, slow);
    wait_logs(&fake, 1).await;
    fake.log_behind();
    tokio::time::timeout(Duration::from_secs(2), wait_logs(&fake, 2))
        .await
        .expect("reopened at once, not on the backoff");
    assert_eq!(shapes(&r.entries), ["admin_log discontinuity"]);
}

/// **A refusal of the opening by `log_unread`, or by a word of admin-con's
/// defect, raises one failure per change of word, not one per retry**; an
/// admission clears it, so the same word after one raises once more.
///
/// Perturbations (measured 2026-11-27): raise the entry at every refused
/// opening, and the retries raise one each; keep the word's memory across
/// an admission, and the same word after it raises nothing.
#[tokio::test]
async fn log_unread_raises_one_entry_per_change_not_per_retry() {
    let fake = log_fake();
    fake.refuse(Some(Purpose::Log), word::LOG_UNREAD);
    let r = follow(&fake, SHORT);
    tokio::time::sleep(Duration::from_millis(400)).await;
    fake.refuse(Some(Purpose::Log), word::NAME_REFUSED);
    tokio::time::sleep(Duration::from_millis(400)).await;
    fake.with(|s| s.refuse = None);
    wait_logs(&fake, 1).await;
    wait_entries(&r.entries, 3).await;
    assert_eq!(
        shapes(&r.entries),
        [
            "admin-con failure service_log_unread",
            "admin-con failure service_name_refused",
            "admin_log discontinuity",
        ]
    );
    fake.refuse(Some(Purpose::Log), word::NAME_REFUSED);
    fake.log_close();
    tokio::time::sleep(Duration::from_millis(400)).await;
    fake.with(|s| s.refuse = None);
    wait_logs(&fake, 2).await;
    wait_entries(&r.entries, 6).await;
    assert_eq!(
        shapes(&r.entries)[3..],
        [
            "admin_log discontinuity",
            "admin-con failure service_name_refused",
            "admin_log discontinuity",
        ],
        "the same word after an admission raises once more"
    );
}

/// **A log still refused when the first grant comes is said again** (#1006).
/// The server raises no alert for the entry of before, since nothing could be
/// read then, so without a second one nobody hears that the log is unread. It
/// is said once more and not at each retry, and only where an empty ceiling
/// was answered before.
///
/// Perturbations: never forget the word at a grant, and the second entry is
/// missing; forget it at every answer that grants, and the last one raises a
/// third.
#[tokio::test]
async fn a_log_still_refused_at_the_first_grant_is_said_again() {
    let fake = log_fake();
    fake.refuse(Some(Purpose::Log), word::LOG_UNREAD);
    let r = follow(&fake, SHORT);
    r.ceiling.answered(false);
    wait_entries(&r.entries, 1).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(shapes(&r.entries).len(), 1, "once, however many retries");
    r.ceiling.answered(true);
    wait_entries(&r.entries, 2).await;
    r.ceiling.answered(true);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        shapes(&r.entries),
        [
            "admin-con failure service_log_unread",
            "admin-con failure service_log_unread",
        ]
    );
}

/// **Each word the contract gives the log's opening is placed** (the
/// brief's word table, the log column), one test over the table: every
/// refusal is no log and a reopening on the backoff, marked at the
/// admission after it; `log_unread` and the four words that say admin-con
/// or its config is at fault raise one entry, `opening_late` and `full`
/// none.
#[tokio::test]
async fn every_word_refusing_the_log_opening_is_placed() {
    let table = [
        (word::OPENING_MALFORMED, true),
        (word::OPENING_LATE, false),
        (word::VERSION_UNKNOWN, true),
        (word::PURPOSE_UNKNOWN, true),
        (word::NAME_REFUSED, true),
        (word::FULL, false),
        (word::LOG_UNREAD, true),
    ];
    for (refusal, raises) in table {
        let fake = log_fake();
        fake.refuse(Some(Purpose::Log), refusal);
        let r = follow(&fake, SHORT);
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(logs(&fake), 0, "{refusal}: no log");
        fake.with(|s| s.refuse = None);
        wait_logs(&fake, 1).await;
        let mut expected = Vec::new();
        if raises {
            expected.push(format!("admin-con failure service_{refusal}"));
        }
        expected.push("admin_log discontinuity".to_owned());
        wait_entries(&r.entries, expected.len()).await;
        assert_eq!(shapes(&r.entries), expected, "{refusal}");
    }
}

/// **An opening admitted and closed at once backs off as a failure
/// does**: only a connection that proved itself resets the backoff, so a
/// service admitting and closing every connection is reopened on a
/// growing wait, not every half step, and raises one discontinuity per
/// opening, no more.
///
/// Perturbation (measured 2026-11-27): reset the backoff at every
/// admission again, and the openings come every half step without end.
#[tokio::test]
async fn an_opening_closed_at_once_does_not_reset_the_backoff() {
    let fake = log_fake();
    fake.with(|s| s.log_closes_at_once = true);
    let backoff = Backoff {
        base: Duration::from_millis(50),
        cap: Duration::from_secs(2),
    };
    let r = follow(&fake, backoff);
    // Ten openings take at least 25+50+100+200+400+800+1000*3 ms once the
    // backoff grows; reset at every admission, they take at most 0.5 s.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let opened = logs(&fake);
    assert!(
        (3..10).contains(&opened),
        "{opened} openings in 1.5 s; the backoff was reset by connections that carried nothing"
    );
    let marked = shapes(&r.entries);
    assert!(
        marked.len() <= opened && marked.iter().all(|e| e == "admin_log discontinuity"),
        "{opened} openings: {marked:?}"
    );
}

/// **A second `log_behind` with no line read since waits on the
/// backoff**: the first is reopened at once; a second with nothing between
/// is not; once a line is read, the next is at once again.
///
/// Perturbation (measured 2026-11-27): reopen at once after every
/// `log_behind`, and the second reopening comes with no wait.
#[tokio::test]
async fn a_second_log_behind_with_no_line_between_waits_on_the_backoff() {
    let fake = log_fake();
    let backoff = Backoff {
        base: Duration::from_secs(2),
        cap: Duration::from_secs(2),
    };
    let r = follow(&fake, backoff);
    wait_logs(&fake, 1).await;
    fake.log_behind();
    tokio::time::timeout(Duration::from_millis(900), wait_logs(&fake, 2))
        .await
        .expect("the first log_behind is reopened at once");
    fake.log_behind();
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(
        logs(&fake),
        2,
        "a second log_behind with no line since waits"
    );
    wait_logs(&fake, 3).await;
    fake.log(&LogEvent::Line {
        line: json!({"n": 1}),
        through_service: false,
    });
    wait_entries(&r.entries, 3).await;
    fake.log_behind();
    tokio::time::timeout(Duration::from_millis(900), wait_logs(&fake, 4))
        .await
        .expect("after a line, log_behind is reopened at once again");
    assert_eq!(
        shapes(&r.entries),
        [
            "admin_log discontinuity",
            "admin_log discontinuity",
            "admin_log line own=false",
            "admin_log discontinuity",
        ]
    );
}

/// **`ask_malformed` on the log connection closes it**: a failure entry,
/// a discontinuity, and the connection reopened.
#[tokio::test]
async fn ask_malformed_on_the_log_closes_it_with_an_entry() {
    let fake = log_fake();
    let r = follow(&fake, SHORT);
    wait_logs(&fake, 1).await;
    let mut line =
        serde_json::to_vec(&json!({"refused": Refused::new(word::ASK_MALFORMED, "a byte")}))
            .unwrap();
    line.push(b'\n');
    fake.log_raw(&line);
    wait_logs(&fake, 2).await;
    assert_eq!(
        shapes(&r.entries),
        [
            "admin-con failure service_ask_malformed",
            "admin_log discontinuity"
        ]
    );
}

/// **The reader ends at the stop wherever it waits**: in the backoff
/// after a refusal, and in an opening the service has not answered.
#[tokio::test]
async fn the_reader_ends_at_the_stop_in_the_backoff_and_in_an_opening() {
    let slow = Backoff {
        base: Duration::from_secs(30),
        cap: Duration::from_secs(30),
    };
    let fake = log_fake();
    fake.refuse(Some(Purpose::Log), word::FULL);
    let r = follow(&fake, slow);
    tokio::time::sleep(Duration::from_millis(200)).await;
    r._stop.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(2), r.task)
        .await
        .expect("ended in the backoff")
        .unwrap();
    let fake = log_fake();
    fake.with(|s| s.answer_delay = Duration::from_secs(60));
    let r = follow(&fake, slow);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(logs(&fake), 0, "the opening is unanswered");
    r._stop.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(2), r.task)
        .await
        .expect("ended in an opening")
        .unwrap();
}

/// **The reader ends at the stop**, and where the stop's sender is gone.
#[tokio::test]
async fn the_reader_ends_at_the_stop() {
    let fake = log_fake();
    let r = follow(&fake, SHORT);
    wait_logs(&fake, 1).await;
    r._stop.send(true).unwrap();
    tokio::time::timeout(SOON, r.task).await.unwrap().unwrap();
    let r = follow(&fake, SHORT);
    wait_logs(&fake, 2).await;
    drop(r._stop);
    tokio::time::timeout(SOON, r.task).await.unwrap().unwrap();
}
