//! admin-con against a fake trace relay serving a temporary trace file
//! (`fake_relay`) and the real listener, with the fake weaver-admin service
//! (`fake_service`) behind admin-con's real client of it where a verb must
//! run, and against a fake server where the real one cannot be made to ask
//! outside the ceiling. No agent is reached and no verb is invoked for
//! real.

use super::admin_con::{self, AdminConConfig, NoVerbs};
pub use super::admin_con_rig::*;
use super::fake_server::FakeServer;
use super::frames::{FromClient, Line, Plane, Principal, ToClient, VerbFault};
use super::gate_con_rig::{key_file_in, write_mode};
use super::tests::SOON;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

/// A person's identity a fake server's ask frame names: a claim the box
/// never reads (Spec 8).
const ADA: &str = "pe-00000000000000ad";

/// **admin-con answers an ask outside its ceiling with a typed error, runs
/// nothing, and keeps the connection** (Spec 8): a fake server asks `stop`
/// of a connector whose ceiling is `show`, then asks `show`.
#[tokio::test]
async fn admin_con_answers_an_ask_outside_its_ceiling_and_keeps_the_connection() {
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let invoker = Service::new(&["show"], "idle");
    let cfg = AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
        backfill_bytes: admin_con::DEFAULT_BACKFILL_BYTES,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: admin_con::BOUNDARY_BOUND,
        drain_bound: admin_con::DRAIN_BOUND,
    };
    let con = Running::start(cfg, invoker.clone());
    let (mut reader, mut write) = server.admit(15).await;
    let ask = |id: u64, verb: &str| {
        let mut line = serde_json::to_vec(&ToClient::Verb {
            id,
            verb: verb.to_owned(),
            principal: Principal::Server,
        })
        .unwrap();
        line.push(b'\n');
        line
    };
    let answer = async |reader: &mut super::frames::LineReader<_>, want: u64| loop {
        match tokio::time::timeout(SOON, reader.next())
            .await
            .expect("an answer")
        {
            Line::Frame(line) => {
                if let FromClient::Verb { id, outcome, error } =
                    serde_json::from_str::<FromClient>(&line).unwrap()
                    && id == want
                {
                    return (outcome, error);
                }
            }
            other => panic!("the connection ended: {other:?}"),
        }
    };
    write.write_all(&ask(1, "stop")).await.unwrap();
    let (outcome, error) = answer(&mut reader, 1).await;
    assert!(outcome.is_none());
    let error = error.expect("a typed error");
    assert_eq!(error.kind, VerbFault::OUTSIDE_CEILING);
    assert!(error.message.contains("show"), "{}", error.message);
    write.write_all(&ask(2, "show")).await.unwrap();
    let (outcome, error) = answer(&mut reader, 2).await;
    assert!(
        error.is_none() && outcome.is_some(),
        "the connection was kept"
    );
    assert_eq!(invoker.ran(), ["show"], "stop ran nothing");
    con.stop().await;
}

/// **An admin-con config that is minted for the gate plane, lacks its trace
/// socket or names it relatively, or names a backfill past the bound is
/// refused at start.**
#[tokio::test]
async fn an_admin_con_config_that_is_not_trusted_is_refused_at_start() {
    use std::os::unix::fs::PermissionsExt;
    let server = FakeServer::start().await;
    let dir = crate::test_dir::tempdir().unwrap();
    let text = |plane: Plane, extra: &str| {
        let link = server.link(plane);
        let key_file = key_file_in(dir.path(), &link);
        let mut table = toml::Table::new();
        table.insert("server".into(), link.server.into());
        table.insert("server_name".into(), link.server_name.into());
        table.insert("agent".into(), link.agent.into());
        table.insert("agent_id".into(), link.agent_id.into());
        table.insert("plane".into(), plane.as_str().into());
        table.insert("server_certificate".into(), link.server_certificate.into());
        table.insert("key_file".into(), key_file.into());
        table.insert("certificate".into(), link.certificate.into());
        format!("{}{extra}", toml::to_string(&table).unwrap())
    };
    let write = |name: &str, content: String| {
        let path = dir.path().join(name);
        std::fs::write(&path, content).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        path
    };
    let good = write("good.toml", text(Plane::Admin, "admin_socket = \"/w\"\n"));
    let cfg = AdminConConfig::load(&good).unwrap();
    assert_eq!(cfg.backfill_bytes, admin_con::DEFAULT_BACKFILL_BYTES);
    let refused = |path: &Path| AdminConConfig::load(path).unwrap_err().to_string();
    let gate = write("gate.toml", text(Plane::Gate, "admin_socket = \"/w\"\n"));
    assert!(refused(&gate).contains("gate plane"));
    // With no agent laid the two box facts are absent, and the config
    // loads (Spec 7.2).
    let bare = write("bare.toml", text(Plane::Admin, ""));
    let bare = AdminConConfig::load(&bare).unwrap();
    assert_eq!(bare.admin_socket, None);
    let relative = write(
        "relative.toml",
        text(Plane::Admin, "admin_socket = \"admin.sock\"\n"),
    );
    assert!(refused(&relative).contains("admin_socket"));
    let unnamed = write(
        "unnamed.toml",
        text(Plane::Admin, "admin_socket = \"/w\"\n")
            .lines()
            .filter(|l| !l.starts_with("agent_id"))
            .map(|l| format!("{l}\n"))
            .collect(),
    );
    assert!(refused(&unnamed).contains("agent_id"));
    let big = write(
        "big.toml",
        text(
            Plane::Admin,
            &format!(
                "admin_socket = \"/w\"\nbackfill_bytes = {}\n",
                admin_con::MAX_BACKFILL_BYTES + 1
            ),
        ),
    );
    assert!(refused(&big).contains("backfill_bytes"));
}

/// **An ask during the replay waits behind a few frames, never a
/// step, and behind no more than the link's unsent bound**: a fake server
/// with a small receive buffer reads the replay slowly, a millisecond every
/// four lines, so a megabyte of records, the step a reader might batch,
/// takes longer to cross than the shortest admission deadline, and asks
/// `show` once the replay is under way. The answer comes back within a
/// tenth of such a step and inside that deadline.
#[tokio::test]
async fn an_ask_during_the_replay_does_not_wait_behind_a_step() {
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let mut body = String::new();
    let mut n = 0u64;
    while body.len() < 12 * 1024 * 1024 {
        n += 1;
        body.push_str(&format!("{{\"wall_ms\":1,\"payload\":{{\"n\":{n}}}}}\n"));
    }
    trace.append_raw(body.as_bytes());
    let per_step = 1024 * 1024 / format!("{{\"wall_ms\":1,\"payload\":{{\"n\":{n}}}}}\n").len();
    // A millisecond every four lines: slow enough that a step outlasts the
    // deadline, fast enough that admin-con's own write bound, a cadence,
    // never takes the reader for a server that is gone.
    let throttle = Duration::from_millis(1);
    let throttle_every = 4usize;
    let deadline = Duration::from_secs(4);
    assert!(
        throttle * (per_step / throttle_every) as u32 > deadline,
        "one step must outlast the shortest deadline for this test to say anything"
    );
    let invoker = Service::new(&["show"], "idle");
    let cfg = AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
        backfill_bytes: 16 * 1024 * 1024,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: admin_con::BOUNDARY_BOUND,
        drain_bound: admin_con::DRAIN_BOUND,
    };
    let con = Running::start(cfg, invoker.clone());
    let status = con.status.clone();
    let (mut reader, mut write) = server.admit_with(15, Some(64 * 1024)).await;
    let lines = std::cell::Cell::new(0usize);
    let next = async |reader: &mut super::frames::LineReader<_>| {
        let line = match tokio::time::timeout(SOON * 4, reader.next())
            .await
            .expect("a frame")
        {
            Line::Frame(line) => line,
            other => {
                tokio::time::sleep(Duration::from_millis(500)).await;
                panic!(
                    "the connection ended: {other:?} {:?}",
                    status.borrow().clone()
                )
            }
        };
        lines.set(lines.get() + 1);
        if lines.get().is_multiple_of(throttle_every) {
            tokio::time::sleep(throttle).await;
        }
        serde_json::from_str::<FromClient>(&line).unwrap()
    };
    // The step is under way: its first frames have crossed.
    let mut read = 0usize;
    while read < 200 {
        if let FromClient::Event { .. } = next(&mut reader).await {
            read += 1;
        }
    }
    let mut ask = serde_json::to_vec(&ToClient::Verb {
        id: 1,
        verb: "show".into(),
        principal: Principal::Server,
    })
    .unwrap();
    ask.push(b'\n');
    write.write_all(&ask).await.unwrap();
    let asked = tokio::time::Instant::now();
    let mut behind = 0usize;
    loop {
        match next(&mut reader).await {
            FromClient::Event { .. } => behind += 1,
            FromClient::Verb { id: 1, outcome, .. } => {
                assert!(outcome.is_some());
                break;
            }
            _ => {}
        }
        assert!(
            behind < per_step,
            "the answer waits behind the step: {behind} events since the ask"
        );
    }
    let answered = asked.elapsed();
    assert!(
        behind < per_step / 10,
        "{behind} events crossed ahead of the answer, of a step of {per_step}"
    );
    assert!(answered < deadline, "answered after {answered:?}");
    assert_eq!(invoker.ran(), ["show"]);
    drop(reader);
    drop(write);
    con.stop().await;
}

/// **An ordinary verb asked during the replay waits for `caught_up` and the
/// drain**: only a `show` the server asked is served during the replay. A
/// fake server asks the admission's `show` and then a `show` for a person
/// right behind the hello's answer, and a record is appended after the
/// hello, live and unread: the admission's answer comes before `caught_up`,
/// and the ordinary answer after `caught_up` and after that record.
#[tokio::test]
async fn an_ordinary_verb_asked_during_the_replay_waits_for_caught_up_and_the_drain() {
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let mut body = String::new();
    let mut n = 0u64;
    while body.len() < 2 * 1024 * 1024 {
        n += 1;
        body.push_str(&format!("{{\"wall_ms\":1,\"payload\":{{\"n\":{n}}}}}\n"));
    }
    trace.append_raw(body.as_bytes());
    let invoker = Service::new(&["show"], "idle");
    let cfg = AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
        backfill_bytes: 4 * 1024 * 1024,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: admin_con::BOUNDARY_BOUND,
        drain_bound: admin_con::DRAIN_BOUND,
    };
    let con = Running::start(cfg, invoker.clone());
    let (mut reader, mut write) = server.admit(15).await;
    // Live and unread: after the hello, beyond the boundary, and the poll
    // too slow to read it on its own.
    trace.append(999_999, "unload");
    let mut asks = Vec::new();
    let person = Principal::Person {
        person_id: ADA.into(),
    };
    for (id, principal) in [(1u64, Principal::Server), (2, person)] {
        asks.extend(
            serde_json::to_vec(&ToClient::Verb {
                id,
                verb: "show".into(),
                principal,
            })
            .unwrap(),
        );
        asks.push(b'\n');
    }
    write.write_all(&asks).await.unwrap();

    let mut order = Vec::new();
    while !order.contains(&"ordinary") {
        let line = match tokio::time::timeout(SOON * 4, reader.next())
            .await
            .expect("a frame")
        {
            Line::Frame(line) => line,
            other => panic!("the connection ended: {other:?}"),
        };
        match serde_json::from_str::<FromClient>(&line).unwrap() {
            FromClient::CaughtUp => order.push("caught_up"),
            FromClient::Verb { id: 1, .. } => {
                write.write_all(&landed(1)).await.unwrap();
                order.push("admission")
            }
            FromClient::Verb { id: 2, .. } => order.push("ordinary"),
            FromClient::Event { event, .. } if event.raw["payload"]["n"] == 999_999 => {
                order.push("live")
            }
            _ => {}
        }
    }
    assert_eq!(order, ["admission", "caught_up", "live", "ordinary"]);
    drop(reader);
    drop(write);
    con.stop().await;
}

/// **A stop is bounded by its grace even against a server that stopped
/// reading**: a fake server admits admin-con and never reads, the replay's
/// sends back up, and the stop returns within the grace rather than after
/// a send's cadence and a close's cadence more.
#[tokio::test]
async fn a_stop_against_a_server_that_stopped_reading_returns_within_the_grace() {
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let mut body = String::new();
    let mut n = 0u64;
    while body.len() < 16 * 1024 * 1024 {
        n += 1;
        body.push_str(&format!("{{\"wall_ms\":1,\"payload\":{{\"n\":{n}}}}}\n"));
    }
    trace.append_raw(body.as_bytes());
    let cfg = AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
        backfill_bytes: 32 * 1024 * 1024,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: admin_con::BOUNDARY_BOUND,
        drain_bound: admin_con::DRAIN_BOUND,
    };
    let con = Running::start(cfg, Arc::new(NoVerbs));
    // Admitted on a cadence far past the grace, then never read: the
    // replay fills the path and its sends wait.
    let (reader, write) = server.admit(60).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let Running { stop, task, .. } = con;
    let started = tokio::time::Instant::now();
    let _ = stop.send(true);
    let finished = tokio::time::timeout(GRACE * 2, task).await;
    let took = started.elapsed();
    finished
        .unwrap_or_else(|_| panic!("the stop was still waiting after {took:?}"))
        .expect("the connector's task ended in a panic")
        .expect("the connector ended in an error");
    assert!(
        took <= GRACE + Duration::from_millis(500),
        "the stop took {took:?}, past the {:?} grace",
        GRACE
    );
    drop(reader);
    drop(write);
}

/// **A stop that waits for a verb still reports what the server stored**
/// (#989): under `hold` with a full buffer an `unload` ends only once the
/// service may drop a line, so the wait would last the whole grace. The
/// `taken` goes out before the verb has ended, and an ask that comes in the
/// wait is answered `not_started`, a `trace_full` and a transfer among them,
/// which begin with no place in the queue. Perturbations: wait for the verb
/// alone; hand a `trace_full`, or a transfer, on as before the stop.
#[tokio::test]
async fn a_stop_that_waits_for_a_verb_still_reports_what_the_server_stored() {
    use super::fake_service::{Act, Script};
    use super::feed_rig::{I01, fake_at_11, served};
    let server = FakeServer::start().await;
    let fake = fake_at_11(&["show", "unload"]);
    let line = format!(
        "{{\"n\":1,\"prev\":\"{}\",\"event\":{{\"wall_ms\":1}}}}\n",
        "0".repeat(64)
    );
    fake.with(|s| {
        s.instance = I01.to_owned();
        s.feed_idle = Duration::from_millis(50);
        s.feeds.push_back(served(vec![line.into_bytes()]));
    });
    let release = Arc::new(tokio::sync::Notify::new());
    let mut script = Script::of(Some("unload"), Act::State);
    script.release = Some(release.clone());
    fake.script(script);
    let mut cfg = prompt_config(&server, &Trace::new());
    cfg.admin_socket = Some(fake.socket.clone());
    cfg.stop_grace = SOON;
    let con = Running::serving(cfg);
    let (mut reader, mut write) = server.admit(15).await;
    let send = |frame: ToClient| {
        let mut line = serde_json::to_vec(&frame).unwrap();
        line.push(b'\n');
        line
    };
    let ask = |id: u64, verb: &str| {
        send(ToClient::Verb {
            id,
            verb: verb.to_owned(),
            principal: Principal::Server,
        })
    };
    let next = ToClient::FeedNext {
        instance: Some(I01.to_owned()),
        next: 1,
    };
    write.write_all(&send(next)).await.unwrap();
    // The hello's `show` and then the one of the feed's opening, each landed,
    // free the ordinary asks.
    for (id, door) in [(9, false), (10, true)] {
        let mut opened = !door;
        let mut answered = false;
        if !door {
            write.write_all(&ask(id, "show")).await.unwrap();
        }
        while !(opened && answered) {
            match tokio::time::timeout(SOON, reader.next()).await.unwrap() {
                Line::Frame(line) => match serde_json::from_str(&line).unwrap() {
                    FromClient::Door { open: true, .. } if door => {
                        opened = true;
                        write.write_all(&ask(id, "show")).await.unwrap();
                    }
                    FromClient::Verb { id: of, .. } if of == id => answered = true,
                    _ => {}
                },
                other => panic!("the connection ended: {other:?}"),
            }
        }
        write
            .write_all(&send(ToClient::Landed { id }))
            .await
            .unwrap();
    }
    write.write_all(&ask(1, "unload")).await.unwrap();
    let until = tokio::time::Instant::now() + SOON;
    while !fake.with(|s| s.ran.iter().any(|(verb, _)| verb == "unload")) {
        assert!(tokio::time::Instant::now() < until, "the unload ran");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let Running { stop, task, .. } = con;
    stop.send(true).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let stored = ToClient::FeedStored {
        instance: I01.to_owned(),
        n: 1,
    };
    write.write_all(&ask(2, "show")).await.unwrap();
    let full = ToClient::TraceFull {
        id: 3,
        on_full: None,
        buffer: Some(1 << 20),
    };
    write.write_all(&send(full)).await.unwrap();
    let transfer = ToClient::Transfer {
        transfer: "tr-1".to_owned(),
        ticket: "ticket".to_owned(),
        described: Box::new(super::frames::Described {
            agent: "karl".to_owned(),
            agent_id: "ag-1".to_owned(),
            replacement: false,
            models: None,
            bytes: 0,
            laying: None,
            ssh_keys: Vec::new(),
        }),
    };
    write.write_all(&send(transfer)).await.unwrap();
    write.write_all(&send(stored)).await.unwrap();
    while !fake.with(|s| {
        s.feed_heard
            .iter()
            .any(|(_, line)| line.starts_with(b"{\"taken\""))
    }) {
        assert!(tokio::time::Instant::now() < until, "no taken went out");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    release.notify_one();
    let mut answers = Vec::new();
    let mut transfers = Vec::new();
    while let Line::Frame(line) = tokio::time::timeout(SOON, reader.next()).await.unwrap() {
        match serde_json::from_str(&line).unwrap() {
            FromClient::Verb { id, error, .. } | FromClient::TraceFull { id, error, .. } => {
                answers.push((id, error.map(|e| e.kind.to_string())));
            }
            FromClient::TransferDone {
                transfer,
                outcome,
                reason,
                ..
            } => transfers.push((transfer, outcome, reason.unwrap())),
            _ => {}
        }
    }
    answers.sort();
    let not_started = Some(VerbFault::NOT_STARTED.to_owned());
    assert_eq!(
        answers,
        [(1, None), (2, not_started.clone()), (3, not_started)]
    );
    let [(transfer, outcome, reason)] = &transfers[..] else {
        panic!("one end of the one transfer: {transfers:?}");
    };
    assert_eq!((transfer.as_str(), outcome.as_str()), ("tr-1", "failed"));
    assert!(reason.contains("stopping"), "{reason}");
    tokio::time::timeout(SOON, task)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
}

/// **The feed's opening holds the ordinary asks too** (#1168, Spec 7.2): the
/// server asks a `show` after its door frame as after any other, and closes the
/// connection where that one does not land. So a person's `load` asked before
/// the landing is not run, and the feed's door does not open again before it
/// either. Perturbations: open the feed's door with no hold, and the `load`
/// runs first; let the feed open under the hold, and its second opening comes
/// before the landing.
#[tokio::test]
async fn the_feeds_opening_holds_the_ordinary_asks_until_its_show_landed() {
    use super::feed_rig::{I01, fake_at_11, served};
    let server = FakeServer::start().await;
    let fake = fake_at_11(&["show", "load"]);
    fake.with(|s| {
        s.instance = I01.to_owned();
        s.feed_idle = Duration::from_millis(50);
        s.feeds.push_back(super::fake_feed::Served {
            closes: true,
            ..served(Vec::new())
        });
        s.feeds.push_back(served(Vec::new()));
    });
    let mut cfg = prompt_config(&server, &Trace::new());
    cfg.admin_socket = Some(fake.socket.clone());
    let con = Running::serving(cfg);
    let (mut reader, mut write) = server.admit(15).await;
    let send = |frame: ToClient| {
        let mut line = serde_json::to_vec(&frame).unwrap();
        line.push(b'\n');
        line
    };
    let ask = |id: u64, verb: &str, principal: Principal| {
        send(ToClient::Verb {
            id,
            verb: verb.to_owned(),
            principal,
        })
    };
    let next = || {
        send(ToClient::FeedNext {
            instance: Some(I01.to_owned()),
            next: 1,
        })
    };
    // The next door frame or answer to a verb, or none within `wait`.
    let heard = async |reader: &mut super::frames::LineReader<_>, wait: Duration| loop {
        match tokio::time::timeout(wait, reader.next()).await {
            Err(_) => return None,
            Ok(Line::Frame(line)) => match serde_json::from_str::<FromClient>(&line).unwrap() {
                FromClient::Door { open, .. } => return Some(format!("door {open}")),
                FromClient::Verb { id, .. } => return Some(format!("verb {id}")),
                _ => {}
            },
            Ok(other) => panic!("the connection ended: {other:?}"),
        }
    };
    // The hello's `show` is landed before the feed is named, so the hold that
    // follows is the feed's own.
    let server_asks = |id| ask(id, "show", Principal::Server);
    write.write_all(&server_asks(1)).await.unwrap();
    assert_eq!(heard(&mut reader, SOON).await.as_deref(), Some("verb 1"));
    write.write_all(&landed(1)).await.unwrap();
    write.write_all(&next()).await.unwrap();
    assert_eq!(heard(&mut reader, SOON).await.as_deref(), Some("door true"));

    assert_eq!(
        heard(&mut reader, SOON).await.as_deref(),
        Some("door false")
    );

    // The feed is named again, so its second opening is due and waits.
    write.write_all(&next()).await.unwrap();
    let person = Principal::Person {
        person_id: ADA.into(),
    };
    write.write_all(&ask(2, "load", person)).await.unwrap();
    write.write_all(&server_asks(3)).await.unwrap();
    assert_eq!(heard(&mut reader, SOON).await.as_deref(), Some("verb 3"));
    let quiet = Duration::from_millis(700);
    assert_eq!(heard(&mut reader, quiet).await, None, "before the landing");
    let ran = || fake.with(|s| s.ran.iter().map(|(v, _)| v.clone()).collect::<Vec<_>>());
    assert_eq!(ran(), ["show", "show"], "the load ran before the landing");

    write.write_all(&landed(3)).await.unwrap();
    assert_eq!(heard(&mut reader, SOON).await.as_deref(), Some("verb 2"));
    assert_eq!(ran(), ["show", "show", "load"]);
    assert_eq!(heard(&mut reader, SOON).await.as_deref(), Some("door true"));
    drop(reader);
    drop(write);
    drop(con);
}

/// **An opening that waits on its read is interrupted by a stop**: the
/// relay sends its header, naming a length past the opening's position,
/// and then nothing, so the hello's opening waits, within its bound; the
/// runtime stays free, and a stop asked meanwhile returns within the grace,
/// nothing admitted.
#[tokio::test]
async fn a_stop_during_an_opening_that_waits_on_its_read_returns_within_the_grace() {
    let server = FakeServer::start().await;
    let trace = Trace::new();
    trace.append(1, "turn");
    trace.relay.hold(true);
    let cfg = AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
        backfill_bytes: admin_con::DEFAULT_BACKFILL_BYTES,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: admin_con::BOUNDARY_BOUND,
        drain_bound: admin_con::DRAIN_BOUND,
    };
    let begun = std::time::Instant::now();
    let con = Running::start(cfg, Arc::new(NoVerbs));
    tokio::time::sleep(Duration::from_secs(1)).await;
    // The runtime stayed free while the opening waited.
    let asked = begun.elapsed();
    assert!(
        asked < Duration::from_secs(2),
        "the runtime was held for {asked:?} by the opening"
    );
    let Running {
        stop, status, task, ..
    } = con;
    let started = tokio::time::Instant::now();
    let _ = stop.send(true);
    let finished = tokio::time::timeout(GRACE * 3, task).await;
    let took = started.elapsed();
    finished
        .unwrap_or_else(|_| panic!("the stop was still waiting after {took:?}"))
        .expect("the connector's task ended in a panic")
        .expect("the connector ended in an error");
    assert!(
        took < GRACE,
        "the stop took {took:?}, past the {:?} grace",
        GRACE
    );
    assert_eq!(
        status.borrow().admissions,
        0,
        "the opening was still waiting"
    );
    assert!(
        trace
            .relay
            .counts
            .connections
            .load(std::sync::atomic::Ordering::Relaxed)
            >= 1
    );
}

/// **No new opening while an opening's hold stands**: a fake server takes
/// an opening's door frame and holds back its `show`; the relay closes and
/// comes back, and admin-con does not open the door again until that
/// `show` is asked and served, so the earlier opening's `show` can never
/// clear a later opening's hold.
#[tokio::test]
async fn no_opening_is_taken_while_an_openings_hold_stands() {
    let server = FakeServer::start().await;
    let mut trace = Trace::closed();
    let invoker = Service::new(&["show"], "idle");
    let cfg = AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
        backfill_bytes: admin_con::DEFAULT_BACKFILL_BYTES,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: admin_con::BOUNDARY_BOUND,
        drain_bound: admin_con::DRAIN_BOUND,
    };
    let con = Running::start(cfg, invoker.clone());
    let (mut reader, mut write) = server.admit(15).await;
    admission_show(&mut reader, &mut write).await;
    // The next frame that is not a heartbeat, or none within `wait`.
    let next = async |reader: &mut super::frames::LineReader<_>, wait: Duration| loop {
        match tokio::time::timeout(wait, reader.next()).await {
            Err(_) => return None,
            Ok(Line::Frame(line)) => match serde_json::from_str::<FromClient>(&line).unwrap() {
                FromClient::Heartbeat => continue,
                frame => return Some(frame),
            },
            Ok(other) => panic!("the connection ended: {other:?}"),
        }
    };

    trace.relay.start();
    match next(&mut reader, SOON).await {
        Some(FromClient::Door { open: true, .. }) => {}
        other => panic!("expected the door opening, got {other:?}"),
    }
    // The opening's `show` is not asked yet. The relay closes and returns.
    trace.relay.stop().await;
    loop {
        match next(&mut reader, SOON).await {
            Some(FromClient::Door { open: false, .. }) => break,
            Some(FromClient::CaughtUp) => continue,
            other => panic!("expected the door closing, got {other:?}"),
        }
    }
    trace.relay.start();
    let early = next(&mut reader, Duration::from_millis(1500)).await;
    assert!(
        early.is_none(),
        "the door opened again while the hold stood: {early:?}"
    );

    let mut ask = serde_json::to_vec(&ToClient::Verb {
        id: 1,
        verb: "show".into(),
        principal: Principal::Server,
    })
    .unwrap();
    ask.push(b'\n');
    write.write_all(&ask).await.unwrap();
    match next(&mut reader, SOON).await {
        Some(FromClient::Verb { id: 1, outcome, .. }) => assert!(outcome.is_some()),
        other => panic!("expected the show's answer, got {other:?}"),
    }
    write.write_all(&landed(1)).await.unwrap();
    match next(&mut reader, SOON).await {
        Some(FromClient::Door { open: true, .. }) => {}
        other => panic!("expected the door opening again, got {other:?}"),
    }
    drop(reader);
    drop(write);
    con.stop().await;
}

/// **An opening's `show` asked late is still served first**: a fake server
/// on a one-second cadence takes the door frame, asks a person's slow
/// `validate` at once, and asks the opening's `show` 4.5 s after the frame.
/// The hold on ordinary asks runs on no clock of admin-con's, so the `show`
/// is served first.
#[tokio::test]
async fn an_openings_show_asked_late_is_still_served_first() {
    let server = FakeServer::start().await;
    let mut trace = Trace::closed();
    let invoker = Service::new(&["show", "validate"], "idle");
    invoker.slow("validate", Duration::from_secs(3));
    let cfg = AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
        backfill_bytes: admin_con::DEFAULT_BACKFILL_BYTES,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: admin_con::BOUNDARY_BOUND,
        drain_bound: admin_con::DRAIN_BOUND,
    };
    let con = Running::start(cfg, invoker.clone());
    let (mut reader, mut write) = server.admit(1).await;
    admission_show(&mut reader, &mut write).await;
    let next = async |reader: &mut super::frames::LineReader<_>, wait: Duration| loop {
        match tokio::time::timeout(wait, reader.next()).await {
            Err(_) => return None,
            Ok(Line::Frame(line)) => match serde_json::from_str::<FromClient>(&line).unwrap() {
                FromClient::Heartbeat => continue,
                frame => return Some(frame),
            },
            Ok(other) => panic!("the connection ended: {other:?}"),
        }
    };
    let ask = |id: u64, verb: &str, principal: Principal| {
        let mut line = serde_json::to_vec(&ToClient::Verb {
            id,
            verb: verb.into(),
            principal,
        })
        .unwrap();
        line.push(b'\n');
        line
    };

    trace.relay.start();
    match next(&mut reader, SOON).await {
        Some(FromClient::Door { open: true, .. }) => {}
        other => panic!("expected the door opening, got {other:?}"),
    }
    let opened = tokio::time::Instant::now();
    let person = Principal::Person {
        person_id: ADA.into(),
    };
    write.write_all(&ask(2, "validate", person)).await.unwrap();
    match next(&mut reader, SOON).await {
        Some(FromClient::CaughtUp) => {}
        other => panic!("expected caught_up, got {other:?}"),
    }
    tokio::time::sleep_until(opened + Duration::from_millis(4500)).await;
    write
        .write_all(&ask(1, "show", Principal::Server))
        .await
        .unwrap();
    let mut answered = Vec::new();
    while answered.len() < 2 {
        match next(&mut reader, SOON * 2).await {
            Some(FromClient::Verb { id, .. }) => {
                if id == 1 {
                    write.write_all(&landed(1)).await.unwrap();
                }
                answered.push(id)
            }
            Some(_) => {}
            None => panic!("the answers never came: {answered:?}"),
        }
    }
    assert_eq!(answered, [1, 2], "the opening's show was served first");
    drop(reader);
    drop(write);
    con.stop().await;
}

/// **The opening's hold covers whatever deadline the server keeps**: a
/// fake server with a seven-second silence bound, so a one-second cadence,
/// takes the door frame, asks a person's slow `validate`, and asks the
/// opening's `show` six seconds after the frame. No bound admin-con could
/// compute from the cadence holds that long; the hold has none, and the
/// `show` is served first.
#[tokio::test]
async fn the_openings_hold_covers_the_servers_deadline() {
    let server = FakeServer::start().await;
    let mut trace = Trace::closed();
    let invoker = Service::new(&["show", "validate"], "idle");
    invoker.slow("validate", Duration::from_secs(3));
    let cfg = AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
        backfill_bytes: admin_con::DEFAULT_BACKFILL_BYTES,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: admin_con::BOUNDARY_BOUND,
        drain_bound: admin_con::DRAIN_BOUND,
    };
    let con = Running::start(cfg, invoker.clone());
    let (mut reader, mut write) = server.admit_answering(1, Some(7), None).await;
    admission_show(&mut reader, &mut write).await;
    let next = async |reader: &mut super::frames::LineReader<_>, wait: Duration| loop {
        match tokio::time::timeout(wait, reader.next()).await {
            Err(_) => return None,
            Ok(Line::Frame(line)) => match serde_json::from_str::<FromClient>(&line).unwrap() {
                FromClient::Heartbeat => continue,
                frame => return Some(frame),
            },
            Ok(other) => panic!("the connection ended: {other:?}"),
        }
    };
    let ask = |id: u64, verb: &str, principal: Principal| {
        let mut line = serde_json::to_vec(&ToClient::Verb {
            id,
            verb: verb.into(),
            principal,
        })
        .unwrap();
        line.push(b'\n');
        line
    };

    trace.relay.start();
    match next(&mut reader, SOON).await {
        Some(FromClient::Door { open: true, .. }) => {}
        other => panic!("expected the door opening, got {other:?}"),
    }
    let opened = tokio::time::Instant::now();
    let person = Principal::Person {
        person_id: ADA.into(),
    };
    write.write_all(&ask(2, "validate", person)).await.unwrap();
    tokio::time::sleep_until(opened + Duration::from_secs(6)).await;
    write
        .write_all(&ask(1, "show", Principal::Server))
        .await
        .unwrap();
    let mut answered = Vec::new();
    while answered.len() < 2 {
        match next(&mut reader, SOON * 2).await {
            Some(FromClient::Verb { id, .. }) => {
                if id == 1 {
                    write.write_all(&landed(1)).await.unwrap();
                }
                answered.push(id)
            }
            Some(_) => {}
            None => panic!("the answers never came: {answered:?}"),
        }
    }
    assert_eq!(answered, [1, 2], "the opening's show was served first");
    drop(reader);
    drop(write);
    con.stop().await;
}

/// **The server connection's time is not charged to the hello's opening**:
/// the opening reads a slow relay for its whole read bound, its boundary
/// falling short of the server's position, and the server answers the hello
/// only after a delay longer than the reserve. The verification still has
/// what the measurement left it, so the door stays open and the replay
/// ends, rather than the door closing at once after admission.
#[tokio::test]
async fn a_hello_answered_late_still_leaves_the_verification_its_reserve() {
    use std::os::unix::fs::MetadataExt;
    use std::sync::atomic::Ordering;
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let mut body = String::new();
    let mut n = 0u64;
    let mut last = String::new();
    while body.len() < 1024 * 1024 {
        n += 1;
        last = format!("{{\"wall_ms\":1,\"payload\":{{\"n\":{n}}}}}\n");
        body.push_str(&last);
    }
    trace.append_raw(body.as_bytes());
    // The server holds the file's end, as the relay names it.
    let meta = std::fs::metadata(&trace.path).unwrap();
    let birth = meta
        .created()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let acknowledged = super::frames::Position {
        generation: format!("{}:{}:{birth}", meta.dev(), meta.ino()),
        offset: trace.len(),
        digest: super::relay::digest(last.as_bytes()),
    };
    trace
        .relay
        .counts
        .chunk_pause_ms
        .store(300, Ordering::SeqCst);
    let cfg = AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
        backfill_bytes: admin_con::DEFAULT_BACKFILL_BYTES,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: Duration::from_secs(2),
        drain_bound: admin_con::DRAIN_BOUND,
    };
    let con = Running::start(cfg, Arc::new(NoVerbs));
    let (mut reader, write) = server
        .admit_late(15, Some(acknowledged), Duration::from_secs(1))
        .await;
    let mut frames = Vec::new();
    let until = tokio::time::Instant::now() + Duration::from_secs(3);
    while let Ok(line) = tokio::time::timeout_at(until, reader.next()).await {
        match line {
            Line::Frame(line) => match serde_json::from_str::<FromClient>(&line).unwrap() {
                FromClient::Heartbeat => {}
                frame => frames.push(frame),
            },
            other => panic!("the connection ended: {other:?}"),
        }
    }
    assert!(
        frames.iter().any(|f| matches!(f, FromClient::CaughtUp)),
        "the replay never ended: {frames:?}"
    );
    assert!(
        !frames
            .iter()
            .any(|f| matches!(f, FromClient::Door { open: false, .. })),
        "the door closed after admission: {frames:?}"
    );
    drop(reader);
    drop(write);
    con.stop().await;
}

/// The frame by which a fake server reports a `show` it asked landed.
pub(super) fn landed(id: u64) -> Vec<u8> {
    let mut line = serde_json::to_vec(&ToClient::Landed { id }).unwrap();
    line.push(b'\n');
    line
}

/// **The admission's `show`, asked, answered and reported landed** as the
/// listener does at every admission where the ceiling grants it: a fake
/// server owes admin-con this before anything else, since the hello holds
/// ordinary asks until the server reports that `show` landed.
pub(super) async fn admission_show<R, W>(reader: &mut super::frames::LineReader<R>, write: &mut W)
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    let id = u64::MAX;
    let mut ask = serde_json::to_vec(&ToClient::Verb {
        id,
        verb: "show".into(),
        principal: Principal::Server,
    })
    .unwrap();
    ask.push(b'\n');
    write.write_all(&ask).await.unwrap();
    let until = tokio::time::Instant::now() + SOON;
    loop {
        match tokio::time::timeout_at(until, reader.next()).await {
            Ok(Line::Frame(line)) => {
                if let FromClient::Verb { id: answered, .. } = serde_json::from_str(&line).unwrap()
                    && answered == id
                {
                    write.write_all(&landed(id)).await.unwrap();
                    return;
                }
            }
            Ok(other) => panic!("the connection ended: {other:?}"),
            Err(_) => panic!("the admission's show was never answered"),
        }
    }
}

/// **A `show` that faults keeps the opening's hold**: the opening's `show`
/// answers with a fault, which the listener will not land, so it is about
/// to close the connection; a person's `load` queued at the opening waits
/// rather than running in that window, and the hold ends only with the
/// connection.
#[tokio::test]
async fn a_faulting_openings_show_keeps_the_hold() {
    let server = FakeServer::start().await;
    let mut trace = Trace::closed();
    let invoker = Service::new(&["show", "load"], "idle");
    let cfg = AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
        backfill_bytes: admin_con::DEFAULT_BACKFILL_BYTES,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: admin_con::BOUNDARY_BOUND,
        drain_bound: admin_con::DRAIN_BOUND,
    };
    let con = Running::start(cfg, invoker.clone());
    let (mut reader, mut write) = server.admit(15).await;
    admission_show(&mut reader, &mut write).await;
    invoker.fail("show");
    let next = async |reader: &mut super::frames::LineReader<_>, wait: Duration| loop {
        match tokio::time::timeout(wait, reader.next()).await {
            Err(_) => return None,
            Ok(Line::Frame(line)) => match serde_json::from_str::<FromClient>(&line).unwrap() {
                FromClient::Heartbeat => continue,
                frame => return Some(frame),
            },
            Ok(other) => panic!("the connection ended: {other:?}"),
        }
    };
    let ask = |id: u64, verb: &str, principal: Principal| {
        let mut line = serde_json::to_vec(&ToClient::Verb {
            id,
            verb: verb.into(),
            principal,
        })
        .unwrap();
        line.push(b'\n');
        line
    };

    trace.relay.start();
    match next(&mut reader, SOON).await {
        Some(FromClient::Door { open: true, .. }) => {}
        other => panic!("expected the door opening, got {other:?}"),
    }
    let person = Principal::Person {
        person_id: ADA.into(),
    };
    write.write_all(&ask(2, "load", person)).await.unwrap();
    write
        .write_all(&ask(1, "show", Principal::Server))
        .await
        .unwrap();
    let mut answered = Vec::new();
    while let Some(frame) = next(&mut reader, Duration::from_secs(2)).await {
        if let FromClient::Verb { id, .. } = frame {
            answered.push(id);
        }
    }
    assert_eq!(answered, [1], "only the faulting show was answered");
    assert_eq!(
        invoker.ran(),
        ["show", "show"],
        "the load ran under the hold"
    );
    drop(reader);
    drop(write);
    con.stop().await;
}

/// **A server slow to ask the opening's `show` still finds it first**: the
/// server lands the door slowly and asks the `show` seven seconds after the
/// frame, past any bound of a four-second silence's, with a person's verb
/// queued at the frame. The verb waits.
#[tokio::test]
async fn a_late_openings_show_still_runs_before_a_queued_verb() {
    let server = FakeServer::start().await;
    let mut trace = Trace::closed();
    let invoker = Service::new(&["show", "validate"], "idle");
    let cfg = AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
        backfill_bytes: admin_con::DEFAULT_BACKFILL_BYTES,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: admin_con::BOUNDARY_BOUND,
        drain_bound: admin_con::DRAIN_BOUND,
    };
    let con = Running::start(cfg, invoker.clone());
    let (mut reader, mut write) = server.admit(1).await;
    admission_show(&mut reader, &mut write).await;
    let next = async |reader: &mut super::frames::LineReader<_>, wait: Duration| loop {
        match tokio::time::timeout(wait, reader.next()).await {
            Err(_) => return None,
            Ok(Line::Frame(line)) => match serde_json::from_str::<FromClient>(&line).unwrap() {
                FromClient::Heartbeat => continue,
                frame => return Some(frame),
            },
            Ok(other) => panic!("the connection ended: {other:?}"),
        }
    };
    let ask = |id: u64, verb: &str, principal: Principal| {
        let mut line = serde_json::to_vec(&ToClient::Verb {
            id,
            verb: verb.into(),
            principal,
        })
        .unwrap();
        line.push(b'\n');
        line
    };

    trace.relay.start();
    match next(&mut reader, SOON).await {
        Some(FromClient::Door { open: true, .. }) => {}
        other => panic!("expected the door opening, got {other:?}"),
    }
    let opened = tokio::time::Instant::now();
    let person = Principal::Person {
        person_id: ADA.into(),
    };
    write.write_all(&ask(2, "validate", person)).await.unwrap();
    tokio::time::sleep_until(opened + Duration::from_secs(7)).await;
    assert_eq!(invoker.ran(), ["show"], "the verb ran under the hold");
    write
        .write_all(&ask(1, "show", Principal::Server))
        .await
        .unwrap();
    let mut answered = Vec::new();
    while answered.len() < 2 {
        match next(&mut reader, SOON).await {
            Some(FromClient::Verb { id, .. }) => {
                if id == 1 {
                    write.write_all(&landed(1)).await.unwrap();
                }
                answered.push(id)
            }
            Some(_) => {}
            None => panic!("the answers never came: {answered:?}"),
        }
    }
    assert_eq!(answered, [1, 2], "the opening's show was served first");
    drop(reader);
    drop(write);
    con.stop().await;
}

/// **A closed door's hello holds ordinary asks until its `show` is
/// answered** (Spec 7.2), at the hello as at every opening: the relay is
/// down, a person's `load` is queued, and the admission's `show` faults, so
/// the listener will close the connection. Only the `show` runs; the `load`
/// never starts in that window.
#[tokio::test]
async fn a_closed_door_hello_holds_ordinary_asks_until_its_show() {
    let server = FakeServer::start().await;
    let trace = Trace::closed();
    let invoker = Service::new(&["show", "load"], "idle");
    invoker.fail("show");
    let cfg = AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
        backfill_bytes: admin_con::DEFAULT_BACKFILL_BYTES,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: admin_con::BOUNDARY_BOUND,
        drain_bound: admin_con::DRAIN_BOUND,
    };
    let con = Running::start(cfg, invoker.clone());
    let (mut reader, mut write) = server.admit(15).await;
    let ask = |id: u64, verb: &str, principal: Principal| {
        let mut line = serde_json::to_vec(&ToClient::Verb {
            id,
            verb: verb.into(),
            principal,
        })
        .unwrap();
        line.push(b'\n');
        line
    };
    let person = Principal::Person {
        person_id: ADA.into(),
    };
    write.write_all(&ask(2, "load", person)).await.unwrap();
    write
        .write_all(&ask(1, "show", Principal::Server))
        .await
        .unwrap();
    let mut answered = Vec::new();
    let until = tokio::time::Instant::now() + Duration::from_secs(2);
    while let Ok(line) = tokio::time::timeout_at(until, reader.next()).await {
        match line {
            Line::Frame(line) => {
                if let FromClient::Verb { id, .. } = serde_json::from_str(&line).unwrap() {
                    answered.push(id);
                }
            }
            other => panic!("the connection ended: {other:?}"),
        }
    }
    assert_eq!(answered, [1], "only the faulting show was answered");
    assert_eq!(
        invoker.ran(),
        ["show"],
        "the load ran under the hello's hold"
    );
    drop(reader);
    drop(write);
    con.stop().await;
}

/// **The hold ends when the server reports the `show` landed, and not when
/// its answer is sent** (Spec 7.2): a fake server reads the admission's
/// `show`, answered with a state, and reports nothing landed, with a
/// person's `load` queued. The `load` does not run; a `landed` for another
/// id releases nothing; the `landed` for the `show` releases the hold.
#[tokio::test]
async fn a_show_answered_but_not_landed_keeps_the_hold() {
    let server = FakeServer::start().await;
    let trace = Trace::closed();
    let invoker = Service::new(&["show", "load"], "idle");
    let cfg = AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
        backfill_bytes: admin_con::DEFAULT_BACKFILL_BYTES,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: admin_con::BOUNDARY_BOUND,
        drain_bound: admin_con::DRAIN_BOUND,
    };
    let con = Running::start(cfg, invoker.clone());
    let (mut reader, mut write) = server.admit(15).await;
    let ask = |id: u64, verb: &str, principal: Principal| {
        let mut line = serde_json::to_vec(&ToClient::Verb {
            id,
            verb: verb.into(),
            principal,
        })
        .unwrap();
        line.push(b'\n');
        line
    };
    let answers = async |reader: &mut super::frames::LineReader<_>, wait: Duration| {
        let mut answered = Vec::new();
        let until = tokio::time::Instant::now() + wait;
        while let Ok(line) = tokio::time::timeout_at(until, reader.next()).await {
            match line {
                Line::Frame(line) => {
                    if let FromClient::Verb { id, outcome, .. } =
                        serde_json::from_str(&line).unwrap()
                    {
                        answered.push((id, outcome.is_some()));
                    }
                }
                other => panic!("the connection ended: {other:?}"),
            }
        }
        answered
    };
    write
        .write_all(&ask(1, "show", Principal::Server))
        .await
        .unwrap();
    let person = Principal::Person {
        person_id: ADA.into(),
    };
    write.write_all(&ask(2, "load", person)).await.unwrap();
    assert_eq!(
        answers(&mut reader, Duration::from_secs(2)).await,
        [(1, true)],
        "the show answered with a state, and nothing else"
    );
    assert_eq!(invoker.ran(), ["show"], "the load ran before the landing");

    write.write_all(&landed(99)).await.unwrap();
    assert_eq!(
        answers(&mut reader, Duration::from_secs(1)).await,
        [],
        "another id's landing released the hold"
    );
    assert_eq!(invoker.ran(), ["show"], "the load ran on another landing");

    write.write_all(&landed(1)).await.unwrap();
    assert_eq!(
        answers(&mut reader, Duration::from_secs(2)).await,
        [(2, true)],
        "the show's landing released the hold"
    );
    assert_eq!(invoker.ran(), ["show", "load"]);
    drop(reader);
    drop(write);
    con.stop().await;
}

/// **A mistyped `local_address` is refused naming the member** (Spec 8):
/// the member is appended after every adopt, so it is a likely error, and
/// both connectors' loads name it; a well-formed one loads.
///
/// Perturbation: drop `local_address` from admin-con's member list, and its
/// refusal names no member; drop the check by name in `client::parse_config`,
/// and the refusal names the file's first member, since serde's flatten
/// drops the member's place (each measured 2026-11-25).
#[tokio::test]
async fn a_mistyped_local_address_is_refused_naming_the_member() {
    use std::os::unix::fs::PermissionsExt;
    let dir = crate::test_dir::tempdir().unwrap();
    let authority = super::fake_server::FakeAuthority::new("weaver-web");
    for (plane, extra) in [
        (Plane::Admin, ""),
        (Plane::Gate, "gate_socket = \"/g.sock\"\n"),
    ] {
        let credential = authority.mint_client("karl", plane);
        let key_file = dir.path().join(format!("{}-con.key", plane.as_str()));
        write_mode(&key_file, &credential.key_pem, 0o640);
        let key_file = key_file.display().to_string();
        let mut table = toml::Table::new();
        for (k, v) in [
            ("server", "127.0.0.1:1"),
            ("server_name", "weaver-web"),
            ("agent", "karl"),
            ("agent_id", "ag-0000000000000001"),
            ("plane", plane.as_str()),
            ("server_certificate", authority.certificate_pem()),
            ("certificate", &credential.certificate_pem),
            ("key_file", &key_file),
        ] {
            table.insert(k.into(), v.into());
        }
        let base = format!("{}{extra}", toml::to_string(&table).unwrap());
        let load = |local: &str| {
            let path = dir.path().join(format!("{}.toml", plane.as_str()));
            std::fs::write(&path, format!("{base}local_address = \"{local}\"\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
            match plane {
                Plane::Admin => AdminConConfig::load(&path).map(|c| c.link.local_address),
                Plane::Gate => {
                    super::gate_con::GateConConfig::load(&path).map(|c| c.link.local_address)
                }
            }
        };
        assert_eq!(
            load("10.0.0.7").unwrap(),
            Some("10.0.0.7".parse().unwrap()),
            "{plane:?}"
        );
        let why = load("10.0.0.300").unwrap_err().to_string();
        assert!(why.contains("the member local_address"), "{plane:?}: {why}");
        assert!(
            !why.contains("10.0.0.300"),
            "the value is never quoted: {why}"
        );
    }
}

/// **admin-con answers a loop frame it may not run without running it**
/// (Spec 7.4, 8): an install whose bytes are not the digest it names is
/// answered `not_started` as malformed; an install and a read outside the
/// ceiling are answered `outside_ceiling`, the read in a `loop` frame; a
/// `verb` frame naming a loop's line is answered `not_started`. Nothing
/// reaches the service, and the connection is kept.
///
/// Perturbation (measured 2026-12-01): drop the digest check at the frame,
/// and the first install is answered `outside_ceiling` rather than as
/// malformed.
#[tokio::test]
async fn admin_con_answers_a_loop_frame_it_may_not_run_without_running_it() {
    use super::frames::WireBytes;
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let invoker = Service::new(&["show"], "idle");
    let cfg = AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        backfill_bytes: admin_con::DEFAULT_BACKFILL_BYTES,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: admin_con::BOUNDARY_BOUND,
        drain_bound: admin_con::DRAIN_BOUND,
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
    };
    let con = Running::start(cfg, invoker.clone());
    let (mut reader, mut write) = server.admit(15).await;
    let line = |frame: &ToClient| {
        let mut line = serde_json::to_vec(frame).unwrap();
        line.push(b'\n');
        line
    };
    let answer = async |reader: &mut super::frames::LineReader<_>, want: u64| loop {
        match tokio::time::timeout(SOON, reader.next())
            .await
            .expect("an answer")
        {
            Line::Frame(line) => match serde_json::from_str::<FromClient>(&line).unwrap() {
                FromClient::Verb { id, error, .. } if id == want => return ("verb", error),
                FromClient::Loop { id, error, .. } if id == want => return ("loop", error),
                _ => {}
            },
            other => panic!("the connection ended: {other:?}"),
        }
    };
    let bytes = b"loop = 1\n".to_vec();
    let sha = super::admin_service::sha256_hex(&bytes);
    let other = super::admin_service::sha256_hex(b"loop = 2\n");
    let asks = [
        (
            ToClient::InstallLoop {
                id: 1,
                principal: Principal::Server,
                sha256: other,
                bytes: WireBytes::of(&bytes),
                name: None,
                max_decodes: None,
            },
            "verb",
            VerbFault::NOT_STARTED,
            "malformed",
        ),
        (
            ToClient::InstallLoop {
                id: 2,
                principal: Principal::Server,
                sha256: sha,
                bytes: WireBytes::of(&bytes),
                name: None,
                max_decodes: None,
            },
            "verb",
            VerbFault::OUTSIDE_CEILING,
            "install-loop",
        ),
        (
            ToClient::ReadLoop {
                id: 3,
                principal: Principal::Server,
                name: None,
            },
            "loop",
            VerbFault::OUTSIDE_CEILING,
            "read-loop",
        ),
        (
            ToClient::Verb {
                id: 4,
                verb: "read-loop".into(),
                principal: Principal::Server,
            },
            "verb",
            VerbFault::NOT_STARTED,
            "own frame",
        ),
    ];
    for (n, (ask, frame, kind, says)) in asks.into_iter().enumerate() {
        write.write_all(&line(&ask)).await.unwrap();
        let (came, error) = answer(&mut reader, n as u64 + 1).await;
        let error = error.expect("a typed error");
        assert_eq!(came, frame, "ask {}", n + 1);
        assert_eq!(error.kind, kind, "ask {}: {error:?}", n + 1);
        assert!(error.message.contains(says), "ask {}: {error:?}", n + 1);
    }
    write
        .write_all(&line(&ToClient::Verb {
            id: 5,
            verb: "show".into(),
            principal: Principal::Server,
        }))
        .await
        .unwrap();
    let (_, error) = answer(&mut reader, 5).await;
    assert!(error.is_none(), "the connection was kept");
    assert_eq!(invoker.ran(), ["show"], "nothing of the loop ran");
    assert!(invoker.fake.with(|s| s.installs.is_empty()));
    con.stop().await;
}

/// The fifteen lines of the operator contract's version 4.
const PROMPT_FIFTEEN: [&str; 15] = [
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
];

/// A frame as one line.
pub(super) fn frame_line(frame: &ToClient) -> Vec<u8> {
    let mut line = serde_json::to_vec(frame).unwrap();
    line.push(b'\n');
    line
}

/// The next `verb`, `prompt` or `loop` frame answering `want`, others
/// passed over.
pub(super) async fn answer_to(
    reader: &mut super::frames::LineReader<impl tokio::io::AsyncRead + Unpin>,
    want: u64,
) -> FromClient {
    loop {
        match tokio::time::timeout(SOON, reader.next())
            .await
            .expect("an answer")
        {
            Line::Frame(line) => match serde_json::from_str::<FromClient>(&line).unwrap() {
                answer @ (FromClient::Verb { id, .. }
                | FromClient::Prompt { id, .. }
                | FromClient::Loop { id, .. })
                    if id == want =>
                {
                    return answer;
                }
                _ => {}
            },
            other => panic!("the connection ended: {other:?}"),
        }
    }
}

/// **admin-con carries the prompt and a previous state at version 4**
/// (Spec 7.4, 8; the contract's section 8.12): its hello states `prompt`
/// beside a ceiling carrying `seed`, `read-prompt` and `list-save-points`;
/// an `install_prompt` reaches the service as sent and is answered by a
/// `verb` frame carrying `prompt_seeded`; a `read_prompt` is answered by a
/// `prompt` frame carrying the prompt kept and its bytes; a `verb` frame
/// naming `list-save-points` is answered with the listing; and a
/// `restore_named` reaches the service by name and is answered by a `verb`
/// frame. On a version 3 service the hello states no `prompt`.
///
/// Perturbation (measured 2026-12-05): drop `prompts` from the hello's
/// capabilities, and the first assertion fails.
#[tokio::test]
async fn admin_con_carries_the_prompt_and_a_previous_state_at_version_4() {
    use super::frames::WireBytes;
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let invoker = Service::new(&PROMPT_FIFTEEN, "unloaded");
    invoker.fake.with(|s| {
        // Version 4's prompt at a service of version 7, whose prompt runs
        // on `seed`; version 8's is the next test's.
        s.speaks = 7;
        s.bytes_wait = Duration::from_millis(500);
        s.save_points = serde_json::json!({"kind": "save_points", "lines": [{
            "name": "0001-a.save-point",
            "sha256": super::admin_service::sha256_hex(b"0001"),
            "ordinal": 1,
            "taken": "2026-12-04T23:15:00Z",
            "how": "published",
            "prompt": null,
            "loadable": true,
        }]});
    });
    let con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (hello, mut reader, mut write) = server.admit_hello(15).await;
    let FromClient::Hello {
        ceiling,
        capabilities,
        ..
    } = hello
    else {
        panic!("{hello:?}");
    };
    assert!(
        capabilities
            .unwrap_or_default()
            .contains(&super::frames::capability::PROMPT.to_owned()),
        "the hello states prompt"
    );
    let ceiling = ceiling.expect("a ceiling");
    for line in ["seed", "read-prompt", "list-save-points"] {
        assert!(ceiling.contains(&line.to_owned()), "{line}: {ceiling:?}");
    }

    // **The opening's `show`, as the server asks it, and its landing**:
    // every other ask waits for the replay's end, which follows them.
    write
        .write_all(&frame_line(&ToClient::Verb {
            id: 100,
            verb: "show".into(),
            principal: Principal::Server,
        }))
        .await
        .unwrap();
    assert!(matches!(
        answer_to(&mut reader, 100).await,
        FromClient::Verb { error: None, .. }
    ));
    write.write_all(&landed(100)).await.unwrap();
    let bytes = b"You are a careful agent.\n".to_vec();
    let sha = super::admin_service::sha256_hex(&bytes);
    write
        .write_all(&frame_line(&ToClient::InstallPrompt {
            id: 1,
            principal: Principal::Server,
            sha256: sha.clone(),
            bytes: WireBytes::of(&bytes),
        }))
        .await
        .unwrap();
    let published = match answer_to(&mut reader, 1).await {
        FromClient::Verb {
            outcome: Some(outcome),
            error: None,
            ..
        } => {
            assert_eq!(outcome.exit_code, Some(0), "{outcome:?}");
            let answer = outcome.answer.expect("an answer");
            assert_eq!(answer["kind"], "prompt_seeded");
            assert_eq!(answer["sha256"], sha);
            answer["save_point"].as_str().unwrap().to_owned()
        }
        other => panic!("{other:?}"),
    };
    write
        .write_all(&frame_line(&ToClient::ReadPrompt {
            id: 2,
            principal: Principal::Server,
        }))
        .await
        .unwrap();
    match answer_to(&mut reader, 2).await {
        FromClient::Prompt {
            kept: Some(kept),
            none: false,
            unkept: None,
            unknown: None,
            outcome: None,
            error: None,
            ..
        } => {
            assert_eq!(kept.sha256, sha);
            assert_eq!(kept.save_point, published);
            assert_eq!(kept.bytes.decode().unwrap(), bytes);
        }
        other => panic!("{other:?}"),
    }
    write
        .write_all(&frame_line(&ToClient::Verb {
            id: 3,
            verb: "list-save-points".into(),
            principal: Principal::Server,
        }))
        .await
        .unwrap();
    match answer_to(&mut reader, 3).await {
        FromClient::Verb {
            outcome: Some(outcome),
            error: None,
            ..
        } => {
            assert_eq!(outcome.exit_code, Some(0), "{outcome:?}");
            let answer = outcome.answer.expect("an answer");
            assert_eq!(answer["kind"], "save_points");
            assert_eq!(answer["lines"][0]["name"], "0001-a.save-point");
        }
        other => panic!("{other:?}"),
    }
    write
        .write_all(&frame_line(&ToClient::RestoreNamed {
            id: 4,
            principal: Principal::Server,
            save_point: "0001-a.save-point".into(),
        }))
        .await
        .unwrap();
    match answer_to(&mut reader, 4).await {
        FromClient::Verb {
            outcome: Some(outcome),
            error: None,
            ..
        } => {
            assert_eq!(outcome.exit_code, Some(0), "{outcome:?}");
            assert_eq!(outcome.answer.expect("an answer")["kind"], "restore_named");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(invoker.fake.with(|s| s.prompts.clone()), vec![bytes]);
    assert_eq!(
        invoker.fake.with(|s| s.restores.clone()),
        vec!["0001-a.save-point"]
    );
    let ran: Vec<String> = invoker.ran().into_iter().filter(|v| v != "show").collect();
    assert_eq!(ran, ["seed", "read-prompt", "list-save-points", "restore"]);
    con.stop().await;

    let server = FakeServer::start().await;
    let invoker = Service::new(&PROMPT_FIFTEEN, "unloaded");
    invoker.fake.with(|s| s.speaks = 3);
    let con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (hello, _reader, _write) = server.admit_hello(15).await;
    let FromClient::Hello {
        ceiling,
        capabilities,
        ..
    } = hello
    else {
        panic!("{hello:?}");
    };
    assert!(
        !capabilities
            .unwrap_or_default()
            .contains(&super::frames::capability::PROMPT.to_owned()),
        "a version 3 service: no prompt stated"
    );
    assert!(!ceiling.unwrap_or_default().contains(&"seed".to_owned()));
    con.stop().await;
}

/// **admin-con asks the model's check at version 5, under its own bound**
/// (Spec 7.6, 7.2, 8; the contract's section 8.13): its hello states `check`
/// beside a ceiling of sixteen carrying `check-model`; a `verb` frame naming
/// `check-model` that runs past the verb's bound but within the check's is
/// answered with `model_checked` as the service wrote it, while a verb
/// running as long answers `unknown`. On a version 4 service the hello
/// states no `check` and the ceiling carries no `check-model`.
///
/// Perturbation (measured 2026-12-10): take the verb's bound for every ask,
/// and the check is answered `unknown`.
#[tokio::test]
async fn admin_con_asks_the_models_check_at_version_5_under_its_own_bound() {
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let mut sixteen = PROMPT_FIFTEEN.to_vec();
    sixteen.push("check-model");
    let invoker = Service::new(&sixteen, "unloaded");
    let mut cfg = prompt_config(&server, &trace);
    cfg.verb_bound = Duration::from_millis(300);
    cfg.check_bound = Duration::from_secs(10);
    let con = Running::start(cfg, invoker.clone());
    let (hello, mut reader, mut write) = server.admit_hello(15).await;
    let FromClient::Hello {
        ceiling,
        capabilities,
        ..
    } = hello
    else {
        panic!("{hello:?}");
    };
    assert!(
        capabilities
            .unwrap_or_default()
            .contains(&super::frames::capability::CHECK.to_owned()),
        "the hello states check"
    );
    let ceiling = ceiling.expect("a ceiling");
    assert_eq!(ceiling.len(), 16, "{ceiling:?}");
    assert!(ceiling.contains(&"check-model".to_owned()), "{ceiling:?}");

    write
        .write_all(&frame_line(&ToClient::Verb {
            id: 100,
            verb: "show".into(),
            principal: Principal::Server,
        }))
        .await
        .unwrap();
    assert!(matches!(
        answer_to(&mut reader, 100).await,
        FromClient::Verb { error: None, .. }
    ));
    write.write_all(&landed(100)).await.unwrap();

    invoker.slow("check-model", Duration::from_millis(1500));
    write
        .write_all(&frame_line(&ToClient::Verb {
            id: 1,
            verb: "check-model".into(),
            principal: Principal::Server,
        }))
        .await
        .unwrap();
    match answer_to(&mut reader, 1).await {
        FromClient::Verb {
            outcome: Some(outcome),
            error: None,
            ..
        } => {
            assert_eq!(outcome.verb, "check-model");
            assert_eq!(outcome.exit_code, Some(0), "{outcome:?}");
            let answer = outcome.answer.expect("an answer");
            assert_eq!(answer["kind"], "model_checked");
            assert_eq!(answer["artifact"], super::fake_service::FAKE_ARTIFACT);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(invoker.fake.with(|s| s.checks), 1);

    invoker.slow("validate", Duration::from_millis(1500));
    write
        .write_all(&frame_line(&ToClient::Verb {
            id: 2,
            verb: "validate".into(),
            principal: Principal::Server,
        }))
        .await
        .unwrap();
    match answer_to(&mut reader, 2).await {
        FromClient::Verb {
            error: Some(fault), ..
        } => assert_eq!(fault.kind, VerbFault::UNKNOWN, "{fault:?}"),
        other => panic!("{other:?}"),
    }
    con.stop().await;

    let server = FakeServer::start().await;
    let invoker = Service::new(&sixteen, "unloaded");
    invoker.fake.with(|s| s.speaks = 4);
    let con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (hello, _reader, _write) = server.admit_hello(15).await;
    let FromClient::Hello {
        ceiling,
        capabilities,
        ..
    } = hello
    else {
        panic!("{hello:?}");
    };
    assert!(
        !capabilities
            .unwrap_or_default()
            .contains(&super::frames::capability::CHECK.to_owned()),
        "a version 4 service: no check stated"
    );
    let ceiling = ceiling.unwrap_or_default();
    assert_eq!(ceiling.len(), 15, "{ceiling:?}");
    assert!(!ceiling.contains(&"check-model".to_owned()));
    con.stop().await;
}

/// **admin-con carries the state's seed at version 6** (Spec 7.7, 8; the
/// contract's section 8.14): its hello states `seed` where its service
/// opened at 6 or later; a `seed_state` frame reaches the service as its own ask,
/// the frame's bytes exactly, answered `state_seeded` in a `verb` frame;
/// a frame whose bytes are not the digest it names, or whose frame is not
/// of the seed's rules, is answered `not_started` as malformed, nothing of
/// it reaching the service; and a service of version 5 leaves `seed` out
/// of the hello.
///
/// Perturbation (measured 2026-12-11): drop the frame's rule at admin-con's
/// intake, and the frame whose value is null reaches the invoker, which
/// answers `not_started` naming its own check rather than the frame's
/// malformation.
#[tokio::test]
async fn admin_con_carries_the_states_seed_at_version_6() {
    use super::frames::WireBytes;
    let example = weaver_link::examples::EXAMPLE_FRAME.as_bytes();
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let mut sixteen = PROMPT_FIFTEEN.to_vec();
    sixteen.push("check-model");
    let invoker = Service::new(&sixteen, "unloaded");
    let con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (hello, mut reader, mut write) = server.admit_hello(15).await;
    let FromClient::Hello {
        ceiling,
        capabilities,
        ..
    } = hello
    else {
        panic!("{hello:?}");
    };
    assert!(
        capabilities
            .unwrap_or_default()
            .contains(&super::frames::capability::SEED.to_owned()),
        "the hello states seed"
    );
    let ceiling = ceiling.expect("a ceiling");
    assert!(ceiling.contains(&"seed".to_owned()), "{ceiling:?}");

    write
        .write_all(&frame_line(&ToClient::Verb {
            id: 100,
            verb: "show".into(),
            principal: Principal::Server,
        }))
        .await
        .unwrap();
    assert!(matches!(
        answer_to(&mut reader, 100).await,
        FromClient::Verb { error: None, .. }
    ));
    write.write_all(&landed(100)).await.unwrap();

    let person = Principal::Person {
        person_id: "pe-0123456789abcdef".into(),
    };
    write
        .write_all(&frame_line(&ToClient::SeedState {
            id: 1,
            principal: person.clone(),
            sha256: super::admin_service::sha256_hex(example),
            bytes: WireBytes::of(example),
        }))
        .await
        .unwrap();
    match answer_to(&mut reader, 1).await {
        FromClient::Verb {
            outcome: Some(outcome),
            error: None,
            ..
        } => {
            assert_eq!(outcome.verb, "seed");
            assert_eq!(outcome.exit_code, Some(0), "{outcome:?}");
            let answer = outcome.answer.expect("an answer");
            assert_eq!(answer["kind"], "state_seeded");
            assert_eq!(answer["entries"].as_array().map(Vec::len), Some(2));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        invoker.fake.with(|s| s.seeds.clone()),
        vec![example.to_vec()]
    );

    let null = br#"{"prompt":"p","entries":[{"key":"k","value":null}]}"#;
    for (id, sha256, bytes) in [
        (2, "a".repeat(64), example),
        (3, super::admin_service::sha256_hex(null), &null[..]),
    ] {
        write
            .write_all(&frame_line(&ToClient::SeedState {
                id,
                principal: person.clone(),
                sha256,
                bytes: WireBytes::of(bytes),
            }))
            .await
            .unwrap();
        match answer_to(&mut reader, id).await {
            FromClient::Verb {
                error: Some(fault), ..
            } => {
                assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
                assert!(
                    fault.message.contains("seed_state frame was malformed"),
                    "{fault:?}"
                );
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(
        invoker.fake.with(|s| s.seeds.len()),
        1,
        "nothing more reached the service"
    );
    con.stop().await;

    let server = FakeServer::start().await;
    let invoker = Service::new(&sixteen, "unloaded");
    invoker.fake.with(|s| s.speaks = 5);
    let con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (hello, _reader, _write) = server.admit_hello(15).await;
    let FromClient::Hello { capabilities, .. } = hello else {
        panic!("{hello:?}");
    };
    let capabilities = capabilities.unwrap_or_default();
    assert!(
        !capabilities.contains(&super::frames::capability::SEED.to_owned()),
        "a version 5 service: no seed stated"
    );
    assert!(capabilities.contains(&super::frames::capability::CHECK.to_owned()));
    con.stop().await;
}

/// **admin-con lays the schema and installs the state at version 8**
/// (Spec 7.5; the contract's section 8.16): its hello states `move` where
/// its service opened at 8; a `lay_schema` frame reaches the service as its
/// own ask, the file's bytes exactly with the frame's version and origin,
/// answered `schema_laid` in a `verb` frame; an `install_state` frame is
/// run on `install-state` and answered `state_seeded`; an `install_prompt`
/// is run on `install-state` too and answered under `seed`, the server's
/// line for it; a frame whose bytes are not the digest it names, a file the
/// grammar refuses or an origin outside its rule is answered `not_started`
/// as malformed, nothing of it reaching the service. A version 8 service
/// that grants neither new line has the lay and the prompt's install
/// answered `outside_ceiling`, and a service of version 7 leaves `move` out
/// of the hello.
///
/// Perturbation (measured 2026-12-15): drop the schema's check at
/// admin-con's intake, and the file the grammar refuses reaches the
/// invoker, which answers `not_started` naming its own check rather than
/// the frame's malformation. Perturbation (measured 2026-12-15): admit the
/// prompt's install under `seed` at version 8, and the service granting
/// sixteen is asked it and the `outside_ceiling` answer never comes.
/// Perturbation (measured 2026-12-15): leave the prompt's outcome named as
/// the service's `ran` names it, and the answer names `install-state`, not
/// `seed`.
///
/// Perturbation (measured 2026-12-15): admit the prompt's install as if
/// every hello stated `move`, and a hello at 7 lets the upgraded service
/// run it on `install-state`. Perturbation (measured 2026-12-15): let a
/// hello below 8 take the version 8 refusal, and its words name version 8.
#[tokio::test]
async fn admin_con_lays_the_schema_and_installs_the_state_at_version_8() {
    use super::frames::WireBytes;
    let schema = weaver_link::examples::SCHEMA_EXAMPLE;
    let example = weaver_link::examples::EXAMPLE_FRAME.as_bytes();
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let mut sixteen = PROMPT_FIFTEEN.to_vec();
    sixteen.push("check-model");
    let mut eighteen = sixteen.clone();
    eighteen.extend(super::admin_service::MOVE_LINES);
    let invoker = Service::new(&eighteen, "unloaded");
    // A version 8 service: at 9 the lay of a file declaring no `routes`
    // is refused, and this test's file declares none.
    invoker.fake.with(|s| s.speaks = 8);
    let con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (hello, mut reader, mut write) = server.admit_hello(15).await;
    let FromClient::Hello {
        ceiling,
        capabilities,
        ..
    } = hello
    else {
        panic!("{hello:?}");
    };
    assert!(
        capabilities
            .unwrap_or_default()
            .contains(&super::frames::capability::MOVE.to_owned()),
        "the hello states move"
    );
    let ceiling = ceiling.expect("a ceiling");
    assert_eq!(ceiling.len(), 18, "{ceiling:?}");

    write
        .write_all(&frame_line(&ToClient::Verb {
            id: 100,
            verb: "show".into(),
            principal: Principal::Server,
        }))
        .await
        .unwrap();
    assert!(matches!(
        answer_to(&mut reader, 100).await,
        FromClient::Verb { error: None, .. }
    ));
    write.write_all(&landed(100)).await.unwrap();

    let person = Principal::Person {
        person_id: "pe-0123456789abcdef".into(),
    };
    let lay = |id: u64, sha256: String, version: u64, origin: &str, bytes: &[u8]| {
        frame_line(&ToClient::LaySchema {
            id,
            principal: person.clone(),
            sha256,
            version,
            origin: origin.to_owned(),
            bytes: WireBytes::of(bytes),
        })
    };
    let schema_sha = super::admin_service::sha256_hex(schema);
    write
        .write_all(&lay(
            1,
            schema_sha.clone(),
            3,
            "sv-0123456789abcdef",
            schema,
        ))
        .await
        .unwrap();
    match answer_to(&mut reader, 1).await {
        FromClient::Verb {
            outcome: Some(outcome),
            error: None,
            ..
        } => {
            assert_eq!(outcome.verb, "lay-schema");
            assert_eq!(outcome.exit_code, Some(0), "{outcome:?}");
            let answer = outcome.answer.expect("an answer");
            assert_eq!(answer["kind"], "schema_laid");
            assert_eq!(answer["version"], 3);
            assert_eq!(answer["origin"], "sv-0123456789abcdef");
            assert_eq!(answer["again"], false);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(invoker.fake.with(|s| s.lays.clone()), vec![schema.to_vec()]);

    write
        .write_all(&frame_line(&ToClient::InstallState {
            id: 2,
            principal: person.clone(),
            sha256: super::admin_service::sha256_hex(example),
            bytes: WireBytes::of(example),
        }))
        .await
        .unwrap();
    match answer_to(&mut reader, 2).await {
        FromClient::Verb {
            outcome: Some(outcome),
            error: None,
            ..
        } => {
            assert_eq!(outcome.verb, "install-state");
            assert_eq!(outcome.exit_code, Some(0), "{outcome:?}");
            assert_eq!(outcome.answer.expect("an answer")["kind"], "state_seeded");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        invoker.fake.with(|s| s.seed_lines.clone()),
        ["install-state"]
    );

    let prompt = b"a prompt\n";
    write
        .write_all(&frame_line(&ToClient::InstallPrompt {
            id: 3,
            principal: person.clone(),
            sha256: super::admin_service::sha256_hex(prompt),
            bytes: WireBytes::of(prompt),
        }))
        .await
        .unwrap();
    match answer_to(&mut reader, 3).await {
        FromClient::Verb {
            outcome: Some(outcome),
            error: None,
            ..
        } => {
            assert_eq!(outcome.verb, "seed");
            assert_eq!(outcome.exit_code, Some(0), "{outcome:?}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(invoker.fake.with(|s| s.prompts.len()), 1);

    let refused = b"[[table]]\nname = 1\n";
    for (id, frame) in [
        (4, lay(4, "a".repeat(64), 3, "o", schema)),
        (
            5,
            lay(
                5,
                super::admin_service::sha256_hex(refused),
                3,
                "o",
                refused,
            ),
        ),
        (6, lay(6, schema_sha.clone(), 3, "a\tb", schema)),
        (7, lay(7, schema_sha.clone(), 0, "o", schema)),
    ] {
        write.write_all(&frame).await.unwrap();
        match answer_to(&mut reader, id).await {
            FromClient::Verb {
                error: Some(fault), ..
            } => {
                assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
                assert!(
                    fault.message.contains("lay_schema frame was malformed"),
                    "{id}: {fault:?}"
                );
            }
            other => panic!("{other:?}"),
        }
    }
    write
        .write_all(&frame_line(&ToClient::InstallState {
            id: 8,
            principal: person.clone(),
            sha256: "a".repeat(64),
            bytes: WireBytes::of(example),
        }))
        .await
        .unwrap();
    match answer_to(&mut reader, 8).await {
        FromClient::Verb {
            error: Some(fault), ..
        } => {
            assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
            assert!(
                fault.message.contains("install_state frame was malformed"),
                "{fault:?}"
            );
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        invoker.fake.with(|s| (s.lays.len(), s.seeds.len())),
        (1, 1),
        "nothing more reached the service"
    );
    con.stop().await;

    // **A version 8 service granting neither new line**: the lay and the
    // prompt's install are outside the ceiling, the prompt's naming the
    // line it runs on.
    let server = FakeServer::start().await;
    let invoker = Service::new(&sixteen, "unloaded");
    let con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (mut reader, mut write) = server.admit(15).await;
    write
        .write_all(&lay(1, schema_sha.clone(), 3, "o", schema))
        .await
        .unwrap();
    write
        .write_all(&frame_line(&ToClient::InstallPrompt {
            id: 2,
            principal: person.clone(),
            sha256: super::admin_service::sha256_hex(prompt),
            bytes: WireBytes::of(prompt),
        }))
        .await
        .unwrap();
    for (id, names) in [(1, "lay-schema"), (2, "install-state")] {
        match answer_to(&mut reader, id).await {
            FromClient::Verb {
                error: Some(fault), ..
            } => {
                assert_eq!(fault.kind, VerbFault::OUTSIDE_CEILING, "{fault:?}");
                assert!(fault.message.contains(names), "{fault:?}");
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(
        invoker.fake.with(|s| (s.lays.len(), s.prompts.len())),
        (0, 0)
    );
    con.stop().await;

    // **A hello at 7, then the service upgraded to 8**: the hello's ceiling
    // judged `seed` alone, so a prompt's install on a connection the
    // restarted service opens at 8, where it would run on `install-state`,
    // is refused before a byte is written, though the service grants it.
    let server = FakeServer::start().await;
    let mut granted = sixteen.clone();
    granted.push("install-state");
    let invoker = Service::new(&granted, "unloaded");
    invoker.fake.with(|s| s.speaks = 7);
    let con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (hello, mut reader, mut write) = server.admit_hello(15).await;
    let FromClient::Hello { capabilities, .. } = hello else {
        panic!("{hello:?}");
    };
    let capabilities = capabilities.unwrap_or_default();
    assert!(
        !capabilities.contains(&super::frames::capability::MOVE.to_owned()),
        "a version 7 service: no move stated"
    );
    assert!(capabilities.contains(&super::frames::capability::SEED.to_owned()));
    write
        .write_all(&frame_line(&ToClient::Verb {
            id: 100,
            verb: "show".into(),
            principal: Principal::Server,
        }))
        .await
        .unwrap();
    assert!(matches!(
        answer_to(&mut reader, 100).await,
        FromClient::Verb { error: None, .. }
    ));
    write.write_all(&landed(100)).await.unwrap();
    // A new `instance` alone, the service's start, so the trace's relay,
    // which the fake's restart would also close, stays open.
    invoker.fake.with(|s| {
        s.speaks = 8;
        s.instance = "fedcba9876543210".into();
    });
    let prompt = b"a prompt\n".to_vec();
    write
        .write_all(&frame_line(&ToClient::InstallPrompt {
            id: 1,
            principal: Principal::Server,
            sha256: super::admin_service::sha256_hex(&prompt),
            bytes: WireBytes::of(&prompt),
        }))
        .await
        .unwrap();
    match answer_to(&mut reader, 1).await {
        FromClient::Verb { error, .. } => {
            let fault = error.expect("refused");
            assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
            assert!(fault.message.contains("next hello"), "{fault:?}");
        }
        other => panic!("{other:?}"),
    }
    assert!(
        invoker.fake.with(|s| s.prompts.is_empty()),
        "nothing of the prompt ran"
    );
    con.stop().await;

    // **Below 8 the prompt's line is `seed`**, judged by `admit` in its own
    // words, which name no version 8.
    let server = FakeServer::start().await;
    let invoker = Service::new(&["show"], "unloaded");
    invoker.fake.with(|s| s.speaks = 7);
    let con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (mut reader, mut write) = server.admit(15).await;
    write
        .write_all(&frame_line(&ToClient::InstallPrompt {
            id: 1,
            principal: Principal::Server,
            sha256: super::admin_service::sha256_hex(&prompt),
            bytes: WireBytes::of(&prompt),
        }))
        .await
        .unwrap();
    match answer_to(&mut reader, 1).await {
        FromClient::Verb { error, .. } => {
            let fault = error.expect("refused");
            assert_eq!(fault.kind, VerbFault::OUTSIDE_CEILING, "{fault:?}");
            assert!(fault.message.contains("seed"), "{fault:?}");
            assert!(!fault.message.contains("version 8"), "{fault:?}");
        }
        other => panic!("{other:?}"),
    }
    con.stop().await;
}

/// **admin-con takes a held turn's answer and the tables at version 9**
/// (the contract's sections 8.17 and 8.18): a service of version 9 granting
/// the twenty-two has the hello state `hold` and a ceiling of twenty-two; a
/// `held_turn` frame is its own ask on the line of its answer, the run and
/// turn reaching the service as sent, answered `turn_released` or
/// `turn_refused` in a `verb` frame naming that line; an `install_tables`
/// frame is run on `install-tables` and answered `tables_installed`; a
/// held turn whose turn passes 256 bytes or holds a control character, and
/// tables whose bytes are not the digest they name or are not one object of
/// one member, are answered `not_started` as malformed, and a `verb` frame
/// naming either answer's line `not_started`, nothing of them reaching the
/// service. A version 9 service granting the eighteen alone has both asks
/// answered `outside_ceiling`, and a service of version 8 leaves `hold` out
/// of the hello.
///
/// Perturbation (measured 2026-12-16): drop the run and turn's check at
/// admin-con's intake, and the turn past 256 bytes reaches the invoker,
/// which answers `not_started` naming its own check rather than the frame's
/// malformation. Perturbation (measured 2026-12-16): state `hold` at every
/// hello, and the version 8 service's hello names it.
#[tokio::test]
async fn admin_con_takes_a_held_turns_answer_and_the_tables_at_version_9() {
    use super::admin_service::HeldAnswer;
    use super::frames::WireBytes;
    let tables = br#"{"entries":{"tools":[],"rules":[]}}"#;
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let twenty_two = super::admin_service::lines(9);
    let invoker = Service::new(&twenty_two, "unloaded");
    let con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (hello, mut reader, mut write) = server.admit_hello(15).await;
    let FromClient::Hello {
        ceiling,
        capabilities,
        ..
    } = hello
    else {
        panic!("{hello:?}");
    };
    assert!(
        capabilities
            .unwrap_or_default()
            .contains(&super::frames::capability::HOLD.to_owned()),
        "the hello states hold"
    );
    let ceiling = ceiling.expect("a ceiling");
    assert_eq!(ceiling.len(), 22, "{ceiling:?}");

    write
        .write_all(&frame_line(&ToClient::Verb {
            id: 100,
            verb: "show".into(),
            principal: Principal::Server,
        }))
        .await
        .unwrap();
    assert!(matches!(
        answer_to(&mut reader, 100).await,
        FromClient::Verb { error: None, .. }
    ));
    write.write_all(&landed(100)).await.unwrap();

    let person = Principal::Person {
        person_id: "pe-0123456789abcdef".into(),
    };
    let held = |id: u64, answer: HeldAnswer, turn: &str| {
        frame_line(&ToClient::HeldTurn {
            id,
            principal: person.clone(),
            answer,
            run: "0123456789abcdef".into(),
            turn: turn.to_owned(),
        })
    };
    for (id, answer, line, kind) in [
        (1, HeldAnswer::Release, "release-turn", "turn_released"),
        (2, HeldAnswer::Refuse, "refuse-turn", "turn_refused"),
    ] {
        write.write_all(&held(id, answer, "t-7")).await.unwrap();
        match answer_to(&mut reader, id).await {
            FromClient::Verb {
                outcome: Some(outcome),
                error: None,
                ..
            } => {
                assert_eq!(outcome.verb, line);
                assert_eq!(outcome.exit_code, Some(0), "{outcome:?}");
                let answer = outcome.answer.expect("an answer");
                assert_eq!(answer["kind"], kind);
                assert_eq!(answer["run"], "0123456789abcdef");
                assert_eq!(answer["turn"], "t-7");
            }
            other => panic!("{other:?}"),
        }
    }
    let tables_frame = |id: u64, sha256: String, bytes: &[u8]| {
        frame_line(&ToClient::InstallTables {
            id,
            principal: person.clone(),
            sha256,
            bytes: WireBytes::of(bytes),
        })
    };
    write
        .write_all(&tables_frame(
            3,
            super::admin_service::sha256_hex(tables),
            tables,
        ))
        .await
        .unwrap();
    match answer_to(&mut reader, 3).await {
        FromClient::Verb {
            outcome: Some(outcome),
            error: None,
            ..
        } => {
            assert_eq!(outcome.verb, "install-tables");
            assert_eq!(outcome.exit_code, Some(0), "{outcome:?}");
            assert_eq!(
                outcome.answer.expect("an answer")["kind"],
                "tables_installed"
            );
        }
        other => panic!("{other:?}"),
    }

    let long = "t".repeat(257);
    let two = br#"{"entries":{},"prompt":"p"}"#;
    for (id, frame, says) in [
        (
            4,
            held(4, HeldAnswer::Release, &long),
            "held_turn frame was malformed",
        ),
        (
            5,
            held(5, HeldAnswer::Refuse, "t\u{7}"),
            "held_turn frame was malformed",
        ),
        (
            6,
            tables_frame(6, "a".repeat(64), tables),
            "install_tables frame was malformed",
        ),
        (
            7,
            tables_frame(7, super::admin_service::sha256_hex(two), two),
            "install_tables frame was malformed",
        ),
        (
            8,
            frame_line(&ToClient::Verb {
                id: 8,
                verb: "release-turn".into(),
                principal: person.clone(),
            }),
            "own frame",
        ),
    ] {
        write.write_all(&frame).await.unwrap();
        match answer_to(&mut reader, id).await {
            FromClient::Verb {
                error: Some(fault), ..
            } => {
                assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
                assert!(fault.message.contains(says), "{id}: {fault:?}");
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(
        invoker.fake.with(|s| s.holds.clone()),
        vec![
            (
                "release-turn",
                "0123456789abcdef".to_owned(),
                "t-7".to_owned()
            ),
            (
                "refuse-turn",
                "0123456789abcdef".to_owned(),
                "t-7".to_owned()
            ),
        ]
    );
    assert_eq!(
        invoker.fake.with(|s| s.tables.clone()),
        vec![tables.to_vec()],
        "nothing more reached the service"
    );
    con.stop().await;

    // **A version 9 service granting the eighteen alone**: both asks are
    // outside the ceiling, each naming its line.
    let server = FakeServer::start().await;
    let invoker = Service::new(&super::admin_service::lines(8), "unloaded");
    let con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (mut reader, mut write) = server.admit(15).await;
    write
        .write_all(&held(1, HeldAnswer::Release, "t-7"))
        .await
        .unwrap();
    write
        .write_all(&tables_frame(
            2,
            super::admin_service::sha256_hex(tables),
            tables,
        ))
        .await
        .unwrap();
    for (id, names) in [(1, "release-turn"), (2, "install-tables")] {
        match answer_to(&mut reader, id).await {
            FromClient::Verb {
                error: Some(fault), ..
            } => {
                assert_eq!(fault.kind, VerbFault::OUTSIDE_CEILING, "{fault:?}");
                assert!(fault.message.contains(names), "{fault:?}");
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(
        invoker
            .fake
            .with(|s| s.holds.is_empty() && s.tables.is_empty())
    );
    con.stop().await;

    // **A version 8 service**: no `hold` stated, `move` standing.
    let server = FakeServer::start().await;
    let invoker = Service::new(&super::admin_service::lines(8), "unloaded");
    invoker.fake.with(|s| s.speaks = 8);
    let con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (hello, _reader, _write) = server.admit_hello(15).await;
    let FromClient::Hello { capabilities, .. } = hello else {
        panic!("{hello:?}");
    };
    let capabilities = capabilities.unwrap_or_default();
    assert!(
        !capabilities.contains(&super::frames::capability::HOLD.to_owned()),
        "a version 8 service: no hold stated"
    );
    assert!(capabilities.contains(&super::frames::capability::MOVE.to_owned()));
    con.stop().await;
}

/// **admin-con answers a prompt frame it may not run without running it**
/// (Spec 7.4, 8): an `install_prompt` whose bytes are not the digest it
/// names, and a `restore_named` naming no save point of its shape, are
/// answered `not_started` as malformed; an install, a read, a listing and
/// a restore outside the ceiling are answered `outside_ceiling`, the read
/// in a `prompt` frame, the install's at version 8 naming `seed`, the line
/// it runs on and the ceiling; a `verb` frame naming `seed`, `read-prompt`,
/// `lay-schema` or `install-state` is answered `not_started`. Nothing
/// reaches the service, and the connection is kept.
///
/// Perturbation (measured 2026-12-05): drop the save point's shape check at
/// the frame, and the empty name is answered `outside_ceiling` rather than
/// as malformed. Perturbation (measured 2026-12-15): leave `lay-schema` out
/// of the lines a `verb` frame may not name, and it is admitted as a plain
/// verb.
#[tokio::test]
async fn admin_con_answers_a_prompt_frame_it_may_not_run_without_running_it() {
    use super::frames::WireBytes;
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let invoker = Service::new(&["show"], "unloaded");
    let con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (mut reader, mut write) = server.admit(15).await;
    let bytes = b"a prompt\n".to_vec();
    let sha = super::admin_service::sha256_hex(&bytes);
    let other = super::admin_service::sha256_hex(b"another prompt\n");
    let asks = [
        (
            ToClient::InstallPrompt {
                id: 1,
                principal: Principal::Server,
                sha256: other,
                bytes: WireBytes::of(&bytes),
            },
            "verb",
            VerbFault::NOT_STARTED,
            "malformed",
        ),
        (
            ToClient::InstallPrompt {
                id: 2,
                principal: Principal::Server,
                sha256: sha,
                bytes: WireBytes::of(&bytes),
            },
            "verb",
            VerbFault::OUTSIDE_CEILING,
            "seed",
        ),
        (
            ToClient::ReadPrompt {
                id: 3,
                principal: Principal::Server,
            },
            "prompt",
            VerbFault::OUTSIDE_CEILING,
            "read-prompt",
        ),
        (
            ToClient::Verb {
                id: 4,
                verb: "list-save-points".into(),
                principal: Principal::Server,
            },
            "verb",
            VerbFault::OUTSIDE_CEILING,
            "list-save-points",
        ),
        (
            ToClient::RestoreNamed {
                id: 5,
                principal: Principal::Server,
                save_point: String::new(),
            },
            "verb",
            VerbFault::NOT_STARTED,
            "malformed",
        ),
        (
            ToClient::RestoreNamed {
                id: 6,
                principal: Principal::Server,
                save_point: "0001-a.save-point".into(),
            },
            "verb",
            VerbFault::OUTSIDE_CEILING,
            "restore",
        ),
        (
            ToClient::Verb {
                id: 7,
                verb: "seed".into(),
                principal: Principal::Server,
            },
            "verb",
            VerbFault::NOT_STARTED,
            "own frame",
        ),
        (
            ToClient::Verb {
                id: 8,
                verb: "read-prompt".into(),
                principal: Principal::Server,
            },
            "verb",
            VerbFault::NOT_STARTED,
            "own frame",
        ),
        (
            ToClient::Verb {
                id: 9,
                verb: "lay-schema".into(),
                principal: Principal::Server,
            },
            "verb",
            VerbFault::NOT_STARTED,
            "own frame",
        ),
        (
            ToClient::Verb {
                id: 10,
                verb: "install-state".into(),
                principal: Principal::Server,
            },
            "verb",
            VerbFault::NOT_STARTED,
            "own frame",
        ),
    ];
    for (n, (ask, frame, kind, says)) in asks.into_iter().enumerate() {
        write.write_all(&frame_line(&ask)).await.unwrap();
        let (came, error) = match answer_to(&mut reader, n as u64 + 1).await {
            FromClient::Verb { error, .. } => ("verb", error),
            FromClient::Prompt { error, .. } => ("prompt", error),
            other => panic!("{other:?}"),
        };
        let error = error.expect("a typed error");
        assert_eq!(came, frame, "ask {}", n + 1);
        assert_eq!(error.kind, kind, "ask {}: {error:?}", n + 1);
        assert!(error.message.contains(says), "ask {}: {error:?}", n + 1);
    }
    write
        .write_all(&frame_line(&ToClient::Verb {
            id: 11,
            verb: "show".into(),
            principal: Principal::Server,
        }))
        .await
        .unwrap();
    match answer_to(&mut reader, 11).await {
        FromClient::Verb { error, .. } => assert!(error.is_none(), "the connection was kept"),
        other => panic!("{other:?}"),
    }
    assert_eq!(invoker.ran(), ["show"], "nothing of the prompt ran");
    assert!(
        invoker
            .fake
            .with(|s| s.prompts.is_empty() && s.restores.is_empty())
    );
    con.stop().await;
}

/// **admin-con carries the faces' frames at version 10** (the operator
/// contract's sections 8.9 and 8.19, as WeaverAgent's main `1d869a61`
/// states them; Spec 7.12): over the fake service at version 10 its hello
/// states `named` and `conversation` and a ceiling of twenty-three; an
/// install named `triage` at cap 3 is laid under that name, read back by
/// name with its cap, listed beside `default`, and removed, the read after
/// the removal answering none; and a channel's conversation set is answered
/// `conversation_kept`. At version 9 the hello states `conversation` and no
/// `named`.
///
/// Perturbation (measured 2026-12-18): state `named` at every hello, and the
/// version 9 service's hello names it.
#[tokio::test]
async fn admin_con_carries_the_faces_frames_at_version_10() {
    use super::frames::{WireBytes, capability};
    let person = Principal::Person {
        person_id: "pe-0123456789abcdef".into(),
    };
    for (version, named) in [(9, false), (10, true)] {
        let server = FakeServer::start().await;
        let trace = Trace::new();
        let lines = super::admin_service::lines(version);
        let invoker = Service::new(&lines, "unloaded");
        invoker.fake.with(|s| s.speaks = version);
        let _con = Running::start(prompt_config(&server, &trace), invoker.clone());
        let (hello, mut reader, mut write) = server.admit_hello(15).await;
        let FromClient::Hello {
            ceiling,
            capabilities,
            ..
        } = hello
        else {
            panic!("{hello:?}");
        };
        let capabilities = capabilities.unwrap_or_default();
        assert!(
            capabilities.contains(&capability::CONVERSATION.to_owned()),
            "{capabilities:?}"
        );
        assert_eq!(
            capabilities.contains(&capability::NAMED.to_owned()),
            named,
            "{version}: {capabilities:?}"
        );
        assert_eq!(ceiling.expect("a ceiling").len(), lines.len());
        write
            .write_all(&frame_line(&ToClient::Verb {
                id: 100,
                verb: "show".into(),
                principal: Principal::Server,
            }))
            .await
            .unwrap();
        assert!(matches!(
            answer_to(&mut reader, 100).await,
            FromClient::Verb { error: None, .. }
        ));
        write.write_all(&landed(100)).await.unwrap();

        write
            .write_all(&frame_line(&ToClient::SetConversation {
                id: 1,
                principal: person.clone(),
                channel: 0,
                conversation: Some("c-1".into()),
            }))
            .await
            .unwrap();
        match answer_to(&mut reader, 1).await {
            FromClient::Verb {
                outcome: Some(outcome),
                error: None,
                ..
            } => {
                assert_eq!(outcome.verb, "set-conversation");
                assert_eq!(outcome.exit_code, Some(0), "{outcome:?}");
                let answer = outcome.answer.expect("an answer");
                assert_eq!(answer["kind"], "conversation_kept");
                assert_eq!(
                    (answer["channel"].as_u64(), answer["conversation"].as_str()),
                    (Some(0), Some("c-1"))
                );
            }
            other => panic!("{other:?}"),
        }
        if !named {
            continue;
        }

        let bytes = b"loop = 1\n";
        let sha = super::admin_service::sha256_hex(bytes);
        write
            .write_all(&frame_line(&ToClient::InstallLoop {
                id: 2,
                principal: person.clone(),
                sha256: sha.clone(),
                bytes: WireBytes::of(bytes),
                name: Some("triage".into()),
                max_decodes: Some(3),
            }))
            .await
            .unwrap();
        match answer_to(&mut reader, 2).await {
            FromClient::Verb {
                outcome: Some(outcome),
                error: None,
                ..
            } => {
                assert_eq!(outcome.exit_code, Some(0), "{outcome:?}");
                let answer = outcome.answer.expect("an answer");
                assert_eq!(
                    (answer["name"].as_str(), answer["max_decodes"].as_u64()),
                    (Some("triage"), Some(3))
                );
            }
            other => panic!("{other:?}"),
        }
        write
            .write_all(&frame_line(&ToClient::ReadLoop {
                id: 3,
                principal: person.clone(),
                name: Some("triage".into()),
            }))
            .await
            .unwrap();
        match answer_to(&mut reader, 3).await {
            FromClient::Loop {
                laid: Some(laid), ..
            } => {
                assert_eq!(
                    (laid.name.as_deref(), laid.max_decodes),
                    (Some("triage"), Some(3))
                );
                assert_eq!(laid.sha256, sha);
            }
            other => panic!("{other:?}"),
        }
        write
            .write_all(&frame_line(&ToClient::ListLoops {
                id: 4,
                principal: person.clone(),
            }))
            .await
            .unwrap();
        match answer_to(&mut reader, 4).await {
            FromClient::Loop {
                loops: Some(loops), ..
            } => {
                let names: Vec<&str> = loops.iter().map(|l| l.name.as_str()).collect();
                assert!(names.contains(&"triage"), "{names:?}");
            }
            other => panic!("{other:?}"),
        }
        write
            .write_all(&frame_line(&ToClient::RemoveLoop {
                id: 5,
                principal: person.clone(),
                name: "triage".into(),
            }))
            .await
            .unwrap();
        match answer_to(&mut reader, 5).await {
            FromClient::Verb {
                outcome: Some(outcome),
                error: None,
                ..
            } => {
                assert_eq!(outcome.verb, "remove-loop");
                assert_eq!(outcome.exit_code, Some(0), "{outcome:?}");
                assert_eq!(outcome.answer.expect("an answer")["kind"], "loop_removed");
            }
            other => panic!("{other:?}"),
        }
        write
            .write_all(&frame_line(&ToClient::ReadLoop {
                id: 6,
                principal: person.clone(),
                name: Some("triage".into()),
            }))
            .await
            .unwrap();
        assert!(
            matches!(
                answer_to(&mut reader, 6).await,
                FromClient::Loop { none: true, .. }
            ),
            "the read after the removal answers none"
        );
    }
}

/// What one `grants` ask of a [`Faltering`] invoker comes to.
enum Grant {
    Fails,
    Hangs,
    Lists(&'static [&'static str]),
}

/// An invoker whose `grants` asks come to the scripted ends in order, and
/// past the script to the last one again. It runs nothing.
struct Faltering {
    script: &'static [Grant],
    asked: std::sync::atomic::AtomicUsize,
}

impl Faltering {
    fn new(script: &'static [Grant]) -> Arc<Self> {
        Arc::new(Self {
            script,
            asked: Default::default(),
        })
    }

    fn asked(&self) -> usize {
        self.asked.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl admin_con::Invoker for Faltering {
    async fn grants(&self) -> anyhow::Result<Vec<String>> {
        let n = self.asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        match self.script[n.min(self.script.len() - 1)] {
            Grant::Fails => anyhow::bail!("the service is not up"),
            Grant::Hangs => std::future::pending().await,
            Grant::Lists(verbs) => Ok(verbs.iter().map(|v| (*v).to_owned()).collect()),
        }
    }

    async fn run(
        &self,
        agent: &str,
        verb: &str,
        principal: &Principal,
    ) -> Result<super::frames::VerbOutcome, VerbFault> {
        admin_con::Invoker::run(&NoVerbs, agent, verb, principal).await
    }
}

/// The hello's ceiling.
fn declared(hello: FromClient) -> Vec<String> {
    match hello {
        FromClient::Hello { ceiling, .. } => ceiling.expect("a ceiling"),
        other => panic!("{other:?}"),
    }
}

/// The `ceiling_not_read` entries read off a connection, by sequence with
/// their text, until the outage's own entry and a quiet after it.
async fn unread_entries<R: tokio::io::AsyncRead + Unpin>(
    reader: &mut super::frames::LineReader<R>,
) -> std::collections::BTreeMap<u64, String> {
    let mut unread = std::collections::BTreeMap::new();
    let mut outage = false;
    loop {
        let bound = if outage {
            Duration::from_millis(300)
        } else {
            SOON
        };
        let line = match tokio::time::timeout(bound, reader.next()).await {
            Ok(Line::Frame(line)) => line,
            Ok(other) => panic!("the connection ended: {other:?}"),
            Err(_) if outage => return unread,
            Err(_) => panic!("no outage entry: {unread:?}"),
        };
        if let FromClient::Entry { seq, entry, .. } =
            serde_json::from_str::<FromClient>(&line).unwrap()
        {
            match entry["kind"].as_str() {
                Some("ceiling_not_read") => {
                    let said = entry["message"].as_str().expect("a message").to_owned();
                    unread.insert(seq, said);
                }
                Some("link_outage") => outage = true,
                _ => {}
            }
        }
    }
}

/// **A `grants` ask that fails says no hello** (Spec 8): the attempt fails
/// and is made again, so the one hello the server reads carries the whole
/// list. A stretch of failures is one entry however long it is, and the
/// next stretch is another.
///
/// Perturbations: say the hello with an empty ceiling on a failed ask, and
/// the first hello declares nothing; write the entry at each failure, and
/// the first stretch holds two; never mark the stretch ended, and the
/// second writes none.
#[tokio::test]
async fn a_failed_grants_ask_says_no_hello_and_is_asked_again() {
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let invoker = Faltering::new(&[
        Grant::Fails,
        Grant::Fails,
        Grant::Lists(&["show", "load"]),
        Grant::Fails,
        Grant::Lists(&["show", "load"]),
    ]);
    let mut con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (hello, mut reader, write) = server.admit_hello(15).await;
    assert_eq!(declared(hello), ["load", "show"]);
    let status = con.wait("the admission", |s| s.admitted).await;
    assert_eq!((status.attempts, status.admissions), (3, 1), "{status:?}");
    let first = unread_entries(&mut reader).await;
    assert_eq!(first.len(), 1, "{first:?}");
    let said = first.values().next().unwrap();
    assert!(
        said.contains("the service is not up") && said.contains("no hello is said"),
        "{said}"
    );
    drop(reader);
    drop(write);
    let (hello, mut reader, write) = server.admit_hello(15).await;
    assert_eq!(declared(hello), ["load", "show"]);
    // The first stretch's entry is sent again, since nothing was
    // acknowledged.
    let both = unread_entries(&mut reader).await;
    assert_eq!(both.len(), 2, "{both:?}");
    assert_eq!(invoker.asked(), 5);
    drop(reader);
    drop(write);
    con.stop().await;
}

/// **A `grants` ask past its bound says no hello** (Spec 8), as a failed
/// one: it is asked again, and the hello carries the list.
///
/// Perturbation: say the hello with an empty ceiling where the bound is
/// passed, and the hello declares nothing.
#[tokio::test]
async fn a_grants_ask_past_its_bound_says_no_hello_and_is_asked_again() {
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let invoker = Faltering::new(&[Grant::Hangs, Grant::Hangs, Grant::Lists(&["show"])]);
    let mut cfg = prompt_config(&server, &trace);
    cfg.grants_bound = Duration::from_millis(100);
    let mut con = Running::start(cfg, invoker.clone());
    let (hello, mut reader, write) = server.admit_hello(15).await;
    assert_eq!(declared(hello), ["show"]);
    let status = con.wait("the admission", |s| s.admitted).await;
    assert_eq!((status.attempts, status.admissions), (3, 1), "{status:?}");
    let unread = unread_entries(&mut reader).await;
    assert_eq!(unread.len(), 1, "{unread:?}");
    let said = unread.values().next().unwrap();
    assert!(said.contains("passed its 100ms bound"), "{said}");
    drop(reader);
    drop(write);
    con.stop().await;
}

/// **An answer that grants nothing is an answer** (Spec 8): the hello goes
/// out with an empty ceiling, at the first ask.
///
/// Perturbation: take an empty list for a failed ask, and no hello is said.
#[tokio::test]
async fn a_grants_answer_of_nothing_is_said_in_the_hello() {
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let invoker = Faltering::new(&[Grant::Lists(&[])]);
    let con = Running::start(prompt_config(&server, &trace), invoker.clone());
    let (hello, reader, write) = tokio::time::timeout(SOON, server.admit_hello(15))
        .await
        .expect("a hello");
    assert!(declared(hello).is_empty());
    assert_eq!((con.status().attempts, invoker.asked()), (1, 1));
    drop(reader);
    drop(write);
    con.stop().await;
}

/// **The log reader hears of the first grant from the hello's own ask**
/// (#1006): the first hello declares nothing, the second something, and the
/// log is refused all the while, so it is said twice.
///
/// Perturbation: leave the answer out of `Ceiling`, and the second is missing.
#[tokio::test]
async fn an_unread_log_is_said_again_after_the_hello_that_first_grants() {
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let service = super::fake_service::FakeService::start(&["show"], "idle");
    service.refuse(
        Some(super::admin_service::Purpose::Log),
        super::admin_service::word::LOG_UNREAD,
    );
    let mut cfg = prompt_config(&server, &trace);
    cfg.admin_socket = Some(service.socket.clone());
    let con = Running::start(
        cfg,
        Faltering::new(&[Grant::Lists(&[]), Grant::Lists(&["show"])]),
    );
    let mut said = std::collections::BTreeSet::new();
    let (hello, mut reader, write) = server.admit_hello(15).await;
    assert!(declared(hello).is_empty());
    said_unread(&mut reader, &mut said, 1).await;
    drop((reader, write));
    let (hello, mut reader, write) = server.admit_hello(15).await;
    assert_eq!(declared(hello), ["show"]);
    said_unread(&mut reader, &mut said, 2).await;
    drop((reader, write));
    con.stop().await;
}

/// Reads entries until `said` holds `n` of the kind `service_log_unread`, by
/// their sequence, since an entry nobody acknowledged is sent again.
async fn said_unread<R: tokio::io::AsyncRead + Unpin>(
    reader: &mut super::frames::LineReader<R>,
    said: &mut std::collections::BTreeSet<u64>,
    n: usize,
) {
    while said.len() < n {
        let Ok(Line::Frame(line)) = tokio::time::timeout(SOON, reader.next()).await else {
            panic!("the log was said unread {} times, not {n}", said.len());
        };
        if let Ok(FromClient::Entry { seq, entry, .. }) = serde_json::from_str(&line)
            && entry["kind"] == "service_log_unread"
        {
            said.insert(seq);
        }
    }
}

/// **A shutdown ends a connector that has no answer to `grants`** (Spec
/// 8), at once, whether it waits out a backoff or the ask itself.
///
/// Perturbations: sleep the backoff out without watching the shutdown, and
/// the first connector does not stop; await the hello without watching it,
/// and the second does not.
#[tokio::test]
async fn a_shutdown_ends_a_connector_with_no_grants_answer() {
    let server = FakeServer::start().await;
    let trace = Trace::new();
    let hour = Duration::from_secs(3600);

    let invoker = Faltering::new(&[Grant::Fails]);
    let slow = super::client::Backoff {
        base: hour,
        cap: hour,
    };
    let mut con = Running::start_with(prompt_config(&server, &trace), invoker, slow);
    con.wait("the backoff", |s| s.next_delay.is_some()).await;
    con.stop().await;

    let invoker = Faltering::new(&[Grant::Hangs]);
    let mut cfg = prompt_config(&server, &trace);
    cfg.grants_bound = hour;
    let mut con = Running::start(cfg, invoker.clone());
    con.wait("the ask", |s| s.attempts == 1).await;
    let asked = async {
        while invoker.asked() == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(SOON, asked).await.expect("the ask");
    con.stop().await;
}
