//! **A replay asked over the link** (`weaver-link-Spec` section 5): a running
//! admin-con between a stand-in for Weaver Web and the fake service.

use super::admin_con_rig::{Running, Service, Trace, prompt_config};
use super::admin_con_tests::{admission_show, answer_to, frame_line};
use super::admin_service;
use super::fake_server::FakeServer;
use super::frames::{
    FromClient, Line, LineReader, Principal, ToClient, VerbFault, VerbOutcome, WireBytes,
    capability,
};
use super::replay::{Line as Asked, Named, Waits};
use super::service_replay_tests::{named, stream};
use super::tests::SOON;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncWriteExt, ReadHalf, WriteHalf};

/// `weaver-link-Spec` section 5.2's own figure, not read from the code.
const PART_BYTES: usize = 1_048_576;

/// Admin-con up on one connection, its admission past.
struct Rig {
    server: FakeServer,
    _trace: Trace,
    service: Arc<Service>,
    con: Running,
}

type Tls = tokio_rustls::server::TlsStream<tokio::net::TcpStream>;
struct Link {
    reader: LineReader<ReadHalf<Tls>>,
    write: WriteHalf<Tls>,
    capabilities: Vec<String>,
}

fn person() -> Principal {
    Principal::Person {
        person_id: "pe-0123456789abcdef".into(),
    }
}

impl Rig {
    async fn up(speaks: u64, grants: &[&str], waits: Waits) -> (Self, Link) {
        let server = FakeServer::start().await;
        let trace = Trace::new();
        let service = Service::new(grants, "unloaded");
        service.fake.with(|s| s.speaks = speaks);
        let mut config = prompt_config(&server, &trace);
        config.replay_waits = waits;
        let con = Running::start(config, service.clone());
        let rig = Self {
            server,
            _trace: trace,
            service,
            con,
        };
        let link = rig.link().await;
        (rig, link)
    }

    async fn link(&self) -> Link {
        let (hello, mut reader, mut write) = self.server.admit_hello(15).await;
        let FromClient::Hello { capabilities, .. } = hello else {
            panic!("{hello:?}");
        };
        admission_show(&mut reader, &mut write).await;
        Link {
            reader,
            write,
            capabilities: capabilities.unwrap_or_default(),
        }
    }

    fn frames(&self) -> usize {
        self.service.fake.with(|s| s.replay_frames.len())
    }

    fn asks(&self) -> usize {
        self.service.fake.with(|s| s.replays.len())
    }
}

impl Link {
    async fn say(&mut self, frame: ToClient) {
        self.write.write_all(&frame_line(&frame)).await.unwrap();
    }

    async fn ask(&mut self, id: u64, named: &Named) {
        let principal = person();
        let Named {
            line,
            source,
            session,
            go_on,
            elect,
            bytes,
            sha256,
        } = named.clone();
        self.say(match line {
            Asked::Replay => ToClient::Replay {
                id,
                principal,
                source,
                session,
                go_on,
                elect,
                bytes,
                sha256,
            },
            Asked::Fork => ToClient::Fork {
                id,
                principal,
                source,
                session,
                go_on,
                elect,
                bytes,
                sha256,
            },
        })
        .await;
    }

    async fn part(&mut self, id: u64, n: u64, bytes: &[u8]) {
        self.say(ToClient::ReplayPart {
            id,
            n,
            bytes: WireBytes::of(bytes),
        })
        .await;
    }

    async fn verb(&mut self, id: u64, verb: &str) {
        self.say(ToClient::Verb {
            id,
            verb: verb.into(),
            principal: person(),
        })
        .await;
    }

    /// The next frame that answers a replay.
    async fn answered(&mut self) -> FromClient {
        loop {
            match tokio::time::timeout(SOON, self.reader.next())
                .await
                .expect("an answer")
            {
                Line::Frame(line) => {
                    let frame = serde_json::from_str(&line).unwrap();
                    if let FromClient::ReplayHeld { .. } | FromClient::Verb { .. } = frame {
                        return frame;
                    }
                }
                other => panic!("the connection ended: {other:?}"),
            }
        }
    }

    async fn held(&mut self, id: u64, n: u64) {
        match self.answered().await {
            FromClient::ReplayHeld { id: of, n: held } => assert_eq!((of, held), (id, n)),
            other => panic!("held {n} is due: {other:?}"),
        }
    }

    async fn fault(&mut self, id: u64) -> VerbFault {
        match answer_to(&mut self.reader, id).await {
            FromClient::Verb {
                outcome: None,
                error: Some(fault),
                ..
            } => fault,
            other => panic!("{other:?}"),
        }
    }

    async fn outcome(&mut self, id: u64) -> VerbOutcome {
        match answer_to(&mut self.reader, id).await {
            FromClient::Verb {
                outcome: Some(outcome),
                error: None,
                ..
            } => outcome,
            other => panic!("{other:?}"),
        }
    }

    /// The whole of a stream, each part after the `replay_held` before it.
    async fn whole(&mut self, id: u64, bytes: &[u8]) {
        self.ask(id, &named(bytes)).await;
        self.held(id, 0).await;
        for (n, part) in (1..).zip(bytes.chunks(PART_BYTES)) {
            self.part(id, n, part).await;
            self.held(id, n).await;
        }
    }
}

fn lines() -> Vec<&'static str> {
    admin_service::lines(13)
}

/// **A stream crosses in parts and reaches the service byte for byte**: one of
/// one part, and one of three between which a `show` is asked and answered.
/// The hello states `replay`, each part is answered by the count held, and the
/// answer is admin's object, a refusal's too.
///
/// Perturbations: let a verb asked meanwhile wait for the stream; answer a
/// part before it is held; or join the parts in another order.
#[tokio::test]
async fn a_stream_crosses_in_parts() {
    let (rig, mut link) = Rig::up(13, &lines(), Waits::default()).await;
    assert!(link.capabilities.contains(&capability::REPLAY.to_owned()));
    let answer = json!({"kind": "replaying", "run": "r-9-replay", "turns": 7});
    rig.service
        .fake
        .with(|s| s.replay_answer = (0, answer.clone()));
    link.whole(1, b"one\npart\n").await;
    assert_eq!(link.outcome(1).await.answer, Some(answer.clone()));

    let refusal =
        json!({"kind": "replay_refused", "cause": "model", "recorded": ["a"], "declared": ["b"]});
    rig.service.fake.with(|s| {
        s.replay_answer = (1, refusal.clone());
        s.replay_frames.clear();
    });
    let bytes = stream(2 * PART_BYTES + 7);
    let mut parts = bytes.chunks(PART_BYTES);
    link.ask(2, &named(&bytes)).await;
    link.held(2, 0).await;
    for n in 1..=2 {
        link.part(2, n, parts.next().unwrap()).await;
        link.held(2, n).await;
        link.verb(20 + n, "show").await;
        assert_eq!(link.outcome(20 + n).await.verb, "show", "between two parts");
        assert_eq!(rig.asks(), 1, "nothing is asked before the last part");
    }
    link.part(2, 3, parts.next().unwrap()).await;
    link.held(2, 3).await;
    let outcome = link.outcome(2).await;
    assert_eq!(
        (outcome.verb.as_str(), outcome.exit_code, outcome.answer),
        ("replay", Some(1), Some(refusal))
    );
    let sent = rig.service.fake.with(|s| s.replay_frames.clone());
    assert!(sent.into_iter().flat_map(|(_, b)| b).eq(bytes));
}

/// **Playing on crosses as it was sent**, a word that is not built among it:
/// what `go_on` holds is the root program's to judge. Its refusal comes back
/// untouched.
///
/// Perturbations: refuse every object; send the service `null`.
#[tokio::test]
async fn what_go_on_holds_reaches_the_service() {
    let (rig, mut link) = Rig::up(13, &lines(), Waits::default()).await;
    let refusal = json!({"kind": "replay_refused", "cause": "go_on"});
    rig.service
        .fake
        .with(|s| s.replay_answer = (1, refusal.clone()));
    let go_on = json!({
        "tools": "on",
        "change": {"at": 3, "what": "message", "from_sha256": null},
        "state": {"save_point": "c".repeat(64), "bytes": 4, "sha256": "d".repeat(64)},
    });
    let mut ask = named(b"two streams");
    ask.go_on = go_on.clone();
    link.ask(1, &ask).await;
    link.held(1, 0).await;
    link.part(1, 1, b"two streams").await;
    link.held(1, 1).await;
    assert_eq!(link.outcome(1).await.answer, Some(refusal));
    assert_eq!(
        rig.service
            .fake
            .with(|s| s.replays[0].get("go_on").cloned()),
        Some(go_on)
    );
}

/// **An ask is refused before any part**: a member out of its range, a `go_on`
/// of another kind, a second replay, and the line asked in a `verb` frame; and no part of a
/// refused ask is answered.
///
/// Perturbations: judge no member, or hold no permit.
#[tokio::test]
async fn an_ask_is_judged_before_any_part() {
    let (rig, mut link) = Rig::up(13, &lines(), Waits::default()).await;
    let bytes = b"a stream\n";
    let good = named(bytes);
    type Change = fn(&mut Named);
    let rows: [(&str, Change); 14] = [
        ("source.session", |n| n.source.session.clear()),
        ("source.session", |n| {
            n.source.session = "\u{e9}".repeat(257)
        }),
        ("source.run", |n| n.source.run = "r".repeat(129)),
        ("source.run", |n| n.source.run = "r\u{e9}".into()),
        ("source.through", |n| n.source.through = 0),
        ("source.through", |n| n.source.through = 1 << 53),
        ("session", |n| n.session = "a\nb".into()),
        ("session", |n| n.session = n.source.session.clone()),
        ("go_on", |n| n.go_on = json!("off")),
        ("bytes", |n| n.bytes = 0),
        ("bytes", |n| n.bytes = 64 * 1024 * 1024 + 1),
        ("sha256", |n| n.sha256 = "A".repeat(64)),
        ("sha256", |n| n.sha256.truncate(63)),
        ("sha256", |n| n.sha256.clear()),
    ];
    for (id, (member, change)) in (1..).zip(rows) {
        let mut bad = good.clone();
        change(&mut bad);
        link.ask(id, &bad).await;
        let fault = link.fault(id).await;
        assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{member}: {fault:?}");
        assert!(fault.message.contains(member), "{member}: {fault:?}");
        // Dropped with no answer, so the next answer is the next ask's.
        link.part(id, 1, bytes).await;
    }
    link.ask(30, &good).await;
    link.held(30, 0).await;
    link.ask(31, &good).await;
    let fault = link.fault(31).await;
    assert_eq!(fault.kind, VerbFault::BUSY, "{fault:?}");
    // A part of the refused one is not taken for the one that is collected.
    link.part(31, 2, b"other").await;
    link.verb(32, "replay").await;
    let fault = link.fault(32).await;
    assert!(fault.message.contains("own frame"), "{fault:?}");
    assert_eq!(rig.asks(), 0);
    // The first is untouched by what came between.
    link.part(30, 1, bytes).await;
    link.held(30, 1).await;
    assert_eq!(link.outcome(30).await.exit_code, Some(0));
    // One past the last is dropped.
    link.part(30, 2, bytes).await;
    link.verb(33, "show").await;
    assert!(matches!(
        link.answered().await,
        FromClient::Verb { id: 33, .. }
    ));
}

/// **Without the line or the version there is no replay**: outside the
/// ceiling, and below version 13 no capability either.
#[tokio::test]
async fn a_replay_needs_its_line_and_its_version() {
    for (speaks, grants, states) in [(13, vec!["show"], true), (11, lines(), false)] {
        let (rig, mut link) = Rig::up(speaks, &grants, Waits::default()).await;
        for word in [capability::REPLAY, capability::PLAY_ON] {
            let stated = link.capabilities.contains(&word.to_owned());
            assert_eq!(stated, states, "{word}: {:?}", link.capabilities);
        }
        link.ask(1, &named(b"x")).await;
        assert_eq!(link.fault(1).await.kind, VerbFault::OUTSIDE_CEILING);
        assert_eq!(rig.asks(), 0);
    }
}

/// **A wrong or late part refuses the ask and drops what is held**: one out of
/// order, one of the wrong size, one that is no base64, a digest that is not
/// the stream's, and one that does not come. Nothing goes to the service, and
/// another replay may be asked at once.
///
/// Perturbations: judge no number, no size or no digest, keep no wait, or keep
/// the permit past a refusal.
#[tokio::test]
async fn a_wrong_or_late_part_refuses_the_ask() {
    let waits = Waits {
        part: Duration::from_millis(1500),
        parts: Duration::from_secs(60),
    };
    let (rig, mut link) = Rig::up(13, &lines(), waits).await;
    let bytes = stream(PART_BYTES + 9);
    let (first, last) = bytes.split_at(PART_BYTES);
    let part = |id, n, bytes: &[u8]| ToClient::ReplayPart {
        id,
        n,
        bytes: WireBytes::of(bytes),
    };
    let raw = |id, n, text: String| ToClient::ReplayPart {
        id,
        n,
        bytes: WireBytes(text),
    };
    let rows: Vec<(Vec<ToClient>, &str)> = vec![
        (vec![part(1, 2, last)], "part 2 came where part 1"),
        (vec![part(2, 1, first), part(2, 1, first)], "part 1 came"),
        (vec![part(3, 1, last)], "holds 9 bytes where 1048576"),
        (
            vec![part(4, 1, first), part(4, 2, first)],
            "where 9 are due",
        ),
        (vec![raw(5, 1, "*".repeat(8))], "not standard base64"),
        (vec![raw(6, 1, "A".repeat(1_398_108))], "pass the base64"),
        (
            vec![part(7, 1, first), part(7, 2, b"123456789")],
            "not of the digest",
        ),
        (vec![], "part 1 did not come in its time"),
        (vec![part(9, 1, first)], "part 2 did not come in its time"),
    ];
    for (id, (parts, says)) in (1..).zip(rows) {
        link.ask(id, &named(&bytes)).await;
        link.held(id, 0).await;
        let more = parts.len();
        for (n, frame) in (1..).zip(parts) {
            link.say(frame).await;
            if n < more {
                link.held(id, n as u64).await;
            }
        }
        if says == "part 2 did not come in its time" {
            link.held(id, 1).await;
        }
        let fault = link.fault(id).await;
        assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{says}: {fault:?}");
        assert!(fault.message.contains(says), "{says}: {fault:?}");
    }
    assert_eq!((rig.asks(), rig.frames()), (0, 0));
    link.whole(10, &bytes).await;
    assert_eq!(link.outcome(10).await.exit_code, Some(0));
}

/// **All the parts have one bound**, however prompt each is. Perturbation:
/// bound each part alone, and the third is held.
#[tokio::test]
async fn the_parts_have_one_bound_together() {
    let waits = Waits {
        part: Duration::from_secs(10),
        parts: Duration::from_millis(1200),
    };
    let (_rig, mut link) = Rig::up(13, &lines(), waits).await;
    let bytes = stream(PART_BYTES + 9);
    link.ask(1, &named(&bytes)).await;
    link.held(1, 0).await;
    link.part(1, 1, &bytes[..PART_BYTES]).await;
    link.held(1, 1).await;
    let fault = link.fault(1).await;
    assert!(fault.message.contains("part 2 did not come"), "{fault:?}");
}

/// **The ask takes its place with its last part**, and where 16 wait there is
/// none: `busy`, and what was held is dropped.
///
/// Perturbation: queue it with no look, and it is held.
#[tokio::test]
async fn a_full_queue_refuses_the_last_part() {
    let (rig, mut link) = Rig::up(13, &lines(), Waits::default()).await;
    rig.service.slow("load", Duration::from_millis(1500));
    link.ask(1, &named(b"stream")).await;
    link.held(1, 0).await;
    link.verb(100, "load").await;
    let until = tokio::time::Instant::now() + SOON;
    while !rig
        .service
        .fake
        .with(|s| s.runs.contains(&"start load".to_owned()))
    {
        assert!(tokio::time::Instant::now() < until, "the load starts");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    for id in 101..=116 {
        link.verb(id, "stop").await;
    }
    link.part(1, 1, b"stream").await;
    let fault = link.fault(1).await;
    assert_eq!(fault.kind, VerbFault::BUSY, "{fault:?}");
    for id in 100..=116 {
        assert_eq!(link.outcome(id).await.exit_code, Some(0), "{id}");
    }
    assert_eq!(rig.asks(), 0);
}

/// **Nothing of an exchange outlives its link** (section 5.6): cut between two
/// parts, the stream is gone and the next link's ask begins; cut while the
/// replay runs, the run goes on, and a second replay is `busy` until it has
/// ended, whichever link asks it.
///
/// Perturbations: keep the permit with the process past a cut link; or drop it
/// with the link while the run stands.
#[tokio::test]
async fn a_cut_link_drops_the_parts_and_not_the_run() {
    let (rig, mut link) = Rig::up(13, &lines(), Waits::default()).await;
    let bytes = stream(PART_BYTES + 9);
    link.ask(1, &named(&bytes)).await;
    link.held(1, 0).await;
    link.part(1, 1, &bytes[..PART_BYTES]).await;
    link.held(1, 1).await;
    drop(link);
    let mut link = rig.link().await;
    link.part(1, 2, &bytes[PART_BYTES..]).await;
    rig.service.slow("replay", Duration::from_millis(2500));
    link.whole(1, b"again").await;
    let until = tokio::time::Instant::now() + SOON;
    while rig.asks() == 0 {
        assert!(tokio::time::Instant::now() < until, "the replay runs");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    drop(link);
    // The admission's `show` waits for the slot, so the ask goes ahead of it.
    let (_, reader, write) = rig.server.admit_hello(15).await;
    let mut link = Link {
        reader,
        write,
        capabilities: Vec::new(),
    };
    link.ask(2, &named(b"x")).await;
    assert_eq!(link.fault(2).await.kind, VerbFault::BUSY);
    let until = tokio::time::Instant::now() + SOON;
    let mut id = 3;
    loop {
        link.ask(id, &named(b"x")).await;
        match link.answered().await {
            FromClient::ReplayHeld { n: 0, .. } => break,
            FromClient::Verb { error: Some(f), .. } => assert_eq!(f.kind, VerbFault::BUSY),
            other => panic!("{other:?}"),
        }
        assert!(tokio::time::Instant::now() < until, "the run ends");
        tokio::time::sleep(Duration::from_millis(100)).await;
        id += 1;
    }
    assert_eq!((rig.asks(), rig.frames()), (1, 1), "the first run, whole");
}

/// **A stop answers a stream that is collected**: `not_started`, as an ask
/// that waits is. Perturbation: decline the waiting asks alone.
#[tokio::test]
async fn a_stop_answers_a_stream_that_is_collected() {
    let (rig, mut link) = Rig::up(13, &lines(), Waits::default()).await;
    link.ask(1, &named(b"stream")).await;
    link.held(1, 0).await;
    rig.con.stop.send_replace(true);
    let fault = link.fault(1).await;
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(fault.message.contains("stopped"), "{fault:?}");
}

/// A fork of `bytes`, its state the member's.
fn forked(bytes: &[u8]) -> Named {
    let mut named = named(bytes);
    named.line = Asked::Fork;
    named.go_on = json!({"tools": "off", "state": {"from": "member"}});
    named
}

/// **A fork that waits for a verb is declined under its own name** at a stop.
/// Perturbation: queue it as `replay`, and the words name that.
#[tokio::test]
async fn a_stop_declines_a_waiting_fork_by_its_name() {
    let (rig, mut link) = Rig::up(15, &admin_service::lines(15), Waits::default()).await;
    rig.service.slow("load", Duration::from_millis(1500));
    link.verb(100, "load").await;
    let until = tokio::time::Instant::now() + SOON;
    while !rig
        .service
        .fake
        .with(|s| s.runs.contains(&"start load".to_owned()))
    {
        assert!(tokio::time::Instant::now() < until, "the load starts");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    link.ask(1, &forked(b"x")).await;
    link.held(1, 0).await;
    link.part(1, 1, b"x").await;
    link.held(1, 1).await;
    rig.con.stop.send_replace(true);
    let fault = link.fault(1).await;
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(fault.message.contains("before fork"), "{fault:?}");
}

/// **A fork crosses as a replay does and is answered under its own line**, its
/// end and an unload that cut one as admin wrote them. The hello states `fork`
/// at version 15 and not below, and without its line in the ceiling, or below
/// that version, nothing is asked.
///
/// Perturbations: state it at version 14, or judge its
/// ceiling by `replay`'s line.
#[tokio::test]
async fn a_fork_crosses_as_a_replay_and_ends() {
    let bytes = stream(PART_BYTES + 7);
    let (rig, mut link) = Rig::up(15, &admin_service::lines(15), Waits::default()).await;
    assert!(link.capabilities.contains(&capability::FORK.to_owned()));
    let answer = json!({"kind": "forking", "run": "r-9-play-on", "beside": "r-9"});
    rig.service
        .fake
        .with(|s| s.replay_answer = (0, answer.clone()));
    link.ask(1, &forked(&bytes)).await;
    link.held(1, 0).await;
    link.ask(2, &named(b"another")).await;
    assert_eq!(link.fault(2).await.kind, VerbFault::BUSY, "one is held");
    for (n, part) in (1..).zip(bytes.chunks(PART_BYTES)) {
        link.part(1, n, part).await;
        link.held(1, n).await;
    }
    let outcome = link.outcome(1).await;
    assert_eq!(outcome.verb, "fork");
    assert_eq!(outcome.answer, Some(answer));
    let sent = rig.service.fake.with(|s| s.replay_frames.clone());
    assert!(sent.into_iter().flat_map(|(_, b)| b).eq(bytes));
    link.say(ToClient::EndFork {
        id: 3,
        principal: person(),
    })
    .await;
    let ended = link.outcome(3).await;
    assert_eq!(ended.verb, "end-fork");
    assert_eq!(ended.answer.unwrap()["lost"], 0);

    let mut null = forked(b"x");
    null.go_on = serde_json::Value::Null;
    link.ask(4, &null).await;
    let fault = link.fault(4).await;
    assert!(
        fault.message.contains("go_on is null; fork did"),
        "{fault:?}"
    );
    for (id, line) in [(5, "fork"), (6, "end-fork")] {
        link.verb(id, line).await;
        let fault = link.fault(id).await;
        assert!(fault.message.contains("own frame"), "{fault:?}");
    }
    rig.service.fake.with(|s| s.side_heard = false);
    link.ask(7, &forked(b"x")).await;
    link.held(7, 0).await;
    link.part(7, 1, b"x").await;
    link.held(7, 1).await;
    let fault = link.fault(7).await;
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(fault.message.contains("side_feed_closed"), "{fault:?}");

    for (speaks, grants, states) in [
        (14, admin_service::lines(14), false),
        (15, admin_service::lines(14), true),
    ] {
        let (rig, mut link) = Rig::up(speaks, &grants, Waits::default()).await;
        let stated = link.capabilities.contains(&capability::FORK.to_owned());
        assert_eq!(stated, states, "{speaks}");
        link.ask(1, &forked(b"x")).await;
        assert_eq!(link.fault(1).await.kind, VerbFault::OUTSIDE_CEILING);
        link.say(ToClient::EndFork {
            id: 2,
            principal: person(),
        })
        .await;
        assert_eq!(link.fault(2).await.kind, VerbFault::OUTSIDE_CEILING);
        assert_eq!(rig.asks(), 0);
    }
}
