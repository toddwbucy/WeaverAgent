//! **The trace's feed** (Spec 7.11, 8): the client against the
//! recorded exchanges, admin-con against a fake server and the fake service
//! replaying them, and the listener's half against a fake connector. No test
//! reaches a service or an agent.

use super::fake_feed::{self};
use super::feed::{self, Dial, Got};
use super::feed_rig::*;
use super::frames::FEED_LINE_BOUND;
use super::tests::SOON;

/// **Every recorded trace connection the service opened reads through the
/// client as it was sent**: each line's bytes exactly, its newline left
/// off, and each `idle`, `gone` and refusal as itself. The rows' own sends
/// after `from` are theirs; the fake answers as the service did whatever
/// the client sends.
///
/// **The recordings are of version 11**, and the feed's form is the same at
/// 14, so the number in the `open` is turned to the client's own and every
/// other byte is the recorded one.
#[tokio::test]
async fn every_recorded_feed_reads_through_the_client_as_it_was_sent() {
    let mut names: Vec<String> = std::fs::read_dir(fake_feed::folder())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".ndjson"))
        .collect();
    names.sort();
    let mut read = 0;
    for name in names {
        let recorded = fake_feed::load(&name);
        for conn in recorded.conns("trace") {
            let received = recorded.received(&conn);
            let Some(open) = received.first() else {
                continue;
            };
            if !open.starts_with(b"{\"open\":{\"version\":11,") {
                continue;
            }
            let agent = serde_json::from_slice::<serde_json::Value>(&recorded.sent(&conn)[0])
                .unwrap()["weaver_admin"]["agent"]
                .as_str()
                .unwrap()
                .to_owned();
            let fake = fake_feeding(&["show"]);
            let mut served = recorded.served(&conn);
            let recorded_open = String::from_utf8(served.open).unwrap();
            served.open = recorded_open
                .replacen(
                    "\"version\":11,",
                    &format!("\"version\":{},", super::admin_service::VERSION),
                    1,
                )
                .into_bytes();
            fake.with(|s| s.feeds.push_back(served));
            let Dial::Open(mut client) = feed::dial(&fake.socket, &agent).await else {
                panic!("{name} {conn}: the opening was not answered open");
            };
            client.from(1).await.unwrap();
            for line in &received[1..] {
                let got = tokio::time::timeout(SOON, client.next())
                    .await
                    .unwrap_or_else(|_| panic!("{name} {conn}: a recorded line never came"));
                let whole = line.strip_suffix(b"\n");
                match (whole, got) {
                    (Some(want), Got::Line { n, bytes, .. }) => {
                        assert_eq!(bytes, want, "{name} {conn}: line {n}");
                        read += 1;
                    }
                    (Some(want), Got::Idle { next }) => {
                        assert_eq!(want, format!("{{\"idle\":{{\"next\":{next}}}}}").as_bytes())
                    }
                    (Some(want), Got::Gone { oldest }) => {
                        assert_eq!(
                            want,
                            format!("{{\"gone\":{{\"oldest\":{oldest}}}}}").as_bytes()
                        )
                    }
                    (Some(want), Got::Refused { word, .. }) => {
                        assert!(want.starts_with(b"{\"refused\":"), "{name} {conn}");
                        assert!(
                            String::from_utf8_lossy(want).contains(&word),
                            "{name} {conn}: {word}"
                        );
                    }
                    (None, Got::Ended(_)) => {}
                    (want, got) => panic!(
                        "{name} {conn}: {:?} read as {got:?}",
                        want.map(String::from_utf8_lossy)
                    ),
                }
            }
        }
    }
    assert_eq!(read, 286, "the lines that the rows carried");
}

/// **A `taken` that the service does not read ends within its bound**
/// (#989), and not with the service. The clock is the test's own, so the wait
/// costs none. Perturbation: write it unbounded.
#[tokio::test]
async fn a_line_the_service_does_not_take_ends_at_its_bound() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let dir = crate::test_dir::tempdir().unwrap();
    let socket = dir.path().join("s");
    let listener = tokio::net::UnixListener::bind(&socket).unwrap();
    let service = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut stream = tokio::io::BufReader::new(stream);
        stream.read_until(b'\n', &mut Vec::new()).await.unwrap();
        let opened = served(vec![big_line(1, 200)]);
        stream.write_all(&opened.open).await.unwrap();
        stream.write_all(&opened.lines[0]).await.unwrap();
        stream
    });
    let Dial::Open(mut client) = feed::dial(&socket, "karl").await else {
        panic!("not opened");
    };
    assert!(matches!(client.next().await, Got::Line { n: 1, .. }));
    let _unread = service.await.unwrap();
    tokio::time::pause();
    let mut sent = 0;
    let why = loop {
        let end = tokio::time::timeout(SOON * 60, client.taken(1)).await;
        match end.expect("a line that nobody takes has no end") {
            Ok(()) => sent += 1,
            Err(feed::Untaken::Failed(why)) => break why,
            Err(other) => panic!("{other:?}"),
        }
        assert!(sent < 1_000_000, "the socket takes no end of lines");
    };
    assert!(why.contains("took no line within"), "{why}");
}

/// **A line at the feed's bound is read whole**, and one past it ends the
/// connection, which a line the service sent could never do.
#[tokio::test]
async fn a_line_at_the_bound_is_read_whole_and_one_past_it_ends_the_connection() {
    let at = big_line(1, FEED_LINE_BOUND);
    let past = big_line(1, FEED_LINE_BOUND + 1);
    for (line, whole) in [(at, true), (past, false)] {
        let fake = fake_feeding(&["show"]);
        fake.with(|s| s.feeds.push_back(served(vec![line.clone()])));
        let Dial::Open(mut client) = feed::dial(&fake.socket, "karl").await else {
            panic!("not opened");
        };
        client.from(1).await.unwrap();
        match tokio::time::timeout(SOON * 4, client.next()).await.unwrap() {
            Got::Line { bytes, .. } if whole => assert_eq!(bytes.len(), FEED_LINE_BOUND),
            Got::Ended(why) if !whole => assert!(why.contains("bound"), "{why}"),
            other => panic!("{whole}: {other:?}"),
        }
    }
}
