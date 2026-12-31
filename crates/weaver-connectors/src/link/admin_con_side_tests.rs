//! **The feed of a fork on the link** (`weaver-link-Spec` section 7), against
//! the fake service and a fake server. No test reaches a service or an agent.

use super::admin_con_rig::*;
use super::admin_service::Purpose;
use super::client::Backoff;
use super::fake_feed::Served;
use super::fake_server::FakeServer;
use super::fake_service::{FakeService, SIDE_INSTANCE};
use super::feed_door::{FeedDoor, Feeds};
use super::feed_rig::I01;
use super::frames::{FromClient, Line, LineReader, ToClient, capability};
use super::tests::SOON;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};

/// A trace connection's `open` at version 11, or a side one's at 15, and
/// `count` lines of its own.
fn served(side: bool, count: u64) -> Served {
    let open = match side {
        true => {
            format!(r#"{{"open":{{"version":15,"instance":"{SIDE_INSTANCE}","beside":"{I01}"}}}}"#)
        }
        false => format!(r#"{{"open":{{"version":11,"instance":"{I01}"}}}}"#),
    };
    Served {
        open: format!("{open}\n").into_bytes(),
        lines: (1..=count)
            .map(|n| {
                format!(
                    "{{\"n\":{n},\"prev\":\"{}\",\"event\":{{\"side\":{side}}}}}\n",
                    "0".repeat(64)
                )
                .into_bytes()
            })
            .collect(),
        closes: false,
    }
}

fn fake(speaks: u64) -> FakeService {
    let fake = FakeService::start(&["show"], "idle");
    fake.with(|s| {
        s.speaks = speaks;
        s.instance = I01.to_owned();
        s.feed_idle = Duration::from_millis(50);
        s.feeds.push_back(served(false, 1));
        s.side_feeds.push_back(served(true, 1));
    });
    fake
}

async fn say(write: &mut (impl AsyncWrite + Unpin), frame: ToClient) {
    let mut line = serde_json::to_vec(&frame).unwrap();
    line.push(b'\n');
    write.write_all(&line).await.unwrap();
}

fn next(side: bool) -> ToClient {
    ToClient::FeedNext {
        instance: None,
        next: 1,
        side,
    }
}

/// The feed's frames until one `ends` them.
async fn heard<R: AsyncRead + Unpin>(
    reader: &mut LineReader<R>,
    ends: impl Fn(&FromClient) -> bool,
) -> Vec<FromClient> {
    let mut frames = Vec::new();
    loop {
        match tokio::time::timeout(SOON, reader.next()).await.unwrap() {
            Line::Frame(line) => {
                let frame: FromClient = serde_json::from_str(&line).unwrap();
                let last = ends(&frame);
                frames.push(frame);
                if last {
                    return frames;
                }
            }
            other => panic!("the connection ended: {other:?}"),
        }
    }
}

/// **The side feed crosses beside the agent's own.** The hello states the
/// word; no side connection opens before the server's; its instance and the
/// agent's own go before its first line; the two connections have two numbers
/// in one count; it reports no door; and what the server stored of each
/// instance is taken on that instance's connection.
///
/// Perturbations: name the side door at the start, and it opens unasked; count
/// each door's connections alone, and both are 1; route every `feed_stored` to
/// the agent's own door, and the side line is never taken.
#[tokio::test]
async fn a_side_feed_crosses_beside_the_agents_own() {
    let server = FakeServer::start().await;
    let fake = fake(15);
    let mut cfg = prompt_config(&server, &Trace::new());
    cfg.admin_socket = Some(fake.socket.clone());
    let con = Running::serving(cfg);
    let (hello, mut reader, mut write) = server.admit_hello(15).await;
    let FromClient::Hello { capabilities, .. } = hello else {
        panic!("not a hello");
    };
    let capabilities = capabilities.expect("a hello of ours names them");
    for word in [capability::FEED, capability::SIDE_FEED] {
        assert!(capabilities.contains(&word.to_owned()), "{word}");
    }

    say(&mut write, next(false)).await;
    let own = heard(&mut reader, |f| {
        matches!(f, FromClient::FeedIdle { next: 2, .. })
    })
    .await;
    assert!(own.iter().any(|f| matches!(f,
        FromClient::FeedInstance { instance, beside: None } if instance == I01)));
    let asked = |fake: &FakeService| fake.with(|s| s.opened.contains(&Purpose::SideTrace));
    assert!(!asked(&fake), "no side connection before the server's word");

    say(&mut write, next(true)).await;
    let side = heard(
        &mut reader,
        |f| matches!(f, FromClient::FeedIdle { instance, .. } if instance == SIDE_INSTANCE),
    )
    .await;
    let of_side: Vec<&FromClient> = side
        .iter()
        .filter(|f| {
            !matches!(f, FromClient::FeedIdle { instance, .. } if instance == I01)
                && !matches!(f, FromClient::Verb { .. })
        })
        .collect();
    let FromClient::FeedInstance {
        instance,
        beside: Some(beside),
    } = of_side[0]
    else {
        panic!("{side:?}");
    };
    assert_eq!((instance.as_str(), beside.as_str()), (SIDE_INSTANCE, I01));
    let FromClient::Feed {
        instance, n, conn, ..
    } = of_side[1]
    else {
        panic!("{side:?}");
    };
    assert_eq!((instance.as_str(), *n, *conn), (SIDE_INSTANCE, 1, 2));
    assert!(
        !side.iter().any(|f| matches!(f, FromClient::Door { .. })),
        "{side:?}"
    );

    for instance in [SIDE_INSTANCE, I01] {
        let stored = ToClient::FeedStored {
            instance: instance.to_owned(),
            n: 1,
        };
        say(&mut write, stored).await;
    }
    let until = tokio::time::Instant::now() + SOON;
    let taken = |fake: &FakeService| {
        fake.with(|s| {
            let mut on: Vec<u64> = s
                .feed_heard
                .iter()
                .filter(|(_, line)| line.starts_with(b"{\"taken\""))
                .map(|(conn, _)| *conn)
                .collect();
            on.sort();
            on
        })
    };
    while taken(&fake) != [1, 2] {
        assert!(
            tokio::time::Instant::now() < until,
            "taken on {:?}",
            taken(&fake)
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    con.stop.send(true).unwrap();
}

/// **A service below version 15 has no side feed**: the word is not stated,
/// and a server that sends it all the same opens nothing. Perturbation: state
/// it with `feed`.
#[tokio::test]
async fn below_version_15_there_is_no_side_feed() {
    let server = FakeServer::start().await;
    let fake = fake(14);
    let mut cfg = prompt_config(&server, &Trace::new());
    cfg.admin_socket = Some(fake.socket.clone());
    let con = Running::serving(cfg);
    let (hello, mut reader, mut write) = server.admit_hello(15).await;
    let FromClient::Hello { capabilities, .. } = hello else {
        panic!("not a hello");
    };
    let capabilities = capabilities.expect("a hello of ours names them");
    assert!(capabilities.contains(&capability::FEED.to_owned()));
    assert!(!capabilities.contains(&capability::SIDE_FEED.to_owned()));
    say(&mut write, next(true)).await;
    say(&mut write, next(false)).await;
    heard(&mut reader, |f| {
        matches!(f, FromClient::FeedIdle { next: 2, .. })
    })
    .await;
    assert!(fake.with(|s| !s.opened.contains(&Purpose::SideTrace)));
    con.stop.send(true).unwrap();
}

/// **Where a line of each waits, the agent's own goes first.** Perturbation:
/// let the read take whichever is ready.
#[tokio::test]
async fn the_agents_own_line_goes_first() {
    let fake = fake(15);
    fake.with(|s| {
        s.feed_idle = Duration::from_secs(60);
        s.feeds = [served(false, 12)].into();
        s.side_feeds = [served(true, 12)].into();
    });
    let backoff = Backoff {
        base: Duration::from_millis(5),
        cap: Duration::from_millis(5),
    };
    let mut feeds = Feeds::new(FeedDoor::new(fake.socket.clone(), "karl", backoff), true);
    for side in [false, true] {
        feeds.named(side).unwrap().name(None, 1);
        assert!(!feeds.open().await.is_empty());
    }
    // Both sockets hold every line before the first read.
    tokio::time::sleep(Duration::from_millis(200)).await;
    let mut order = Vec::new();
    while order.len() < 24 {
        for frame in tokio::time::timeout(SOON, feeds.read()).await.unwrap() {
            if let FromClient::Feed { instance, .. } = frame {
                order.push(instance == I01);
            }
        }
    }
    assert!(order[..12].iter().all(|own| *own), "{order:?}");
}
