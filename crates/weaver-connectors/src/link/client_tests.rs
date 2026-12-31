//! Act 3: gate-con against a fake gate and the real listener, and the
//! client half against a fake server where the real one cannot be made to
//! misbehave. No agent is reached: the gate is a `UnixListener` in a
//! temporary directory speaking the gate's line shapes.

use super::client::{Backoff, Connect, Connection, Incoming, Link};
use super::entries::Entries;
pub(super) use super::fake_server::FakeServer;
use super::frames::{FromClient, Line, LineReader, Plane, Position, ToClient, WireBytes};
use super::gate_con::{self, GateConConfig};
pub use super::gate_con_rig::*;
use super::tests::SOON;
use crate::adapters::gate::{self, GateError, Request};
use crate::traceview::TraceEvent;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWriteExt};
use tokio::sync::mpsc::error::TrySendError;

/// **The gate's request line bound is 48,894 octets**, the organ
/// envelope's capacity beside the dialer's 16 groups (`weaver-gate-Spec`
/// section 4 at WeaverAgent's `ea274ae2`; `weaver-gate-world-contract`
/// section 5): a request line of exactly that many octets is built, and one
/// octet more is refused before any dial. `{"text":""}` is 11 octets of the
/// line. **The names count**: a line that its names bring past the bound is
/// refused too. Perturbations: put the bound back at 49,041, and the line one
/// past 48,894 is built; measure the text alone, and the named line is built.
#[test]
fn the_gate_request_line_bound_is_48894_octets() {
    let line = |octets: usize, run: Option<&str>| {
        gate::request_line(&Request {
            text: "x".repeat(octets - 11),
            run: run.map(str::to_owned),
            ..Request::default()
        })
    };
    let at = line(48_894, None).expect("a line at the bound is built");
    assert_eq!(at.len(), 48_894);
    // `,"run":"r"` is 10 octets.
    for (refused, octets) in [
        (line(48_895, None), 48_895),
        (line(48_894, Some("r")), 48_904),
    ] {
        match refused {
            Err(GateError::LineTooLong(n)) => assert_eq!(n, octets),
            other => panic!("a line past the bound is refused, got {other:?}"),
        }
    }
}

/// **A server line past the bound ends the connection, without the client
/// buffering it**: the fake server streams bytes with no delimiter for as
/// long as the client takes them, and the client refuses the line having
/// taken little more than the bound.
#[tokio::test]
async fn a_server_line_past_the_bound_ends_the_connection() {
    let server = FakeServer::start().await;
    let link = Link::new(server.link(Plane::Gate)).unwrap();
    let streamed = async {
        let (_reader, mut write) = server.admit(15).await;
        let chunk = vec![b'x'; 64 * 1024];
        let mut total = 0usize;
        while total < 64 * 1024 * 1024 {
            if tokio::time::timeout(Duration::from_secs(5), write.write_all(&chunk))
                .await
                .map(|r| r.is_err())
                .unwrap_or(true)
            {
                break;
            }
            total += chunk.len();
        }
        total
    };
    let client = async {
        let Connect::Admitted(mut conn) = link
            .connect(FromClient::Hello {
                agent: "karl".into(),
                plane: Plane::Gate,
                tail: None,
                ceiling: None,
                door: None,
                no_transfer: None,
                uid: None,
                capabilities: None,
            })
            .await
        else {
            panic!("admitted by the fake server");
        };
        let ended = tokio::time::timeout(Duration::from_secs(20), conn.recv())
            .await
            .expect("the client ends the connection");
        conn.close().await;
        ended
    };
    let (total, ended) = tokio::join!(streamed, client);
    match ended {
        Incoming::Lost(why) => assert!(why.contains("passed the bound"), "{why}"),
        other => panic!("expected the connection lost, got {other:?}"),
    }
    assert!(
        total < 32 * 1024 * 1024,
        "the server streamed {total} bytes before the client stopped taking them"
    );
}

/// **A write the server does not take within the cadence ends the
/// connection.** The fake server answers the hello with a one-second
/// cadence, asks for turns whose closes are large, and never reads again:
/// once the socket's buffers fill, a write stalls past the cadence and
/// gate-con ends the connection for that reason rather than hanging.
#[tokio::test]
async fn a_write_the_server_does_not_take_within_the_cadence_ends_the_connection() {
    let server = FakeServer::start().await;
    let gate = FakeGate::start();
    let cfg = GateConConfig {
        link: server.link(Plane::Gate),
        gate_socket: gate.path.clone(),
        turns_in_flight: 4,
        waiting_bound: gate_con::WAITING_BOUND,
    };
    let slow = Backoff {
        base: Duration::from_secs(30),
        cap: Duration::from_secs(60),
    };
    let mut con = Running::start(cfg, None, slow);
    let (_reader, mut write) = server.admit(1).await;
    for id in 0..48u64 {
        let mut ask = serde_json::to_vec(&ToClient::Turn {
            id,
            text: "big".into(),
            conversation: None,
            person: None,
            run: None,
        })
        .unwrap();
        ask.push(b'\n');
        write.write_all(&ask).await.unwrap();
    }
    write.flush().await.unwrap();
    let reached = tokio::time::timeout(
        Duration::from_secs(20),
        con.status.wait_for(|s| s.last_end.is_some()),
    )
    .await
    .ok()
    .and_then(|r| r.ok().map(|s| s.clone()));
    let Some(status) = reached else {
        panic!("the connection never ended: {:?}", con.status());
    };
    // The writer's own bound ends it: the queue behind it, which the
    // heartbeat and the answers enqueue into under the same cadence, is a
    // second layer that would only fire after the queue filled.
    let why = status.last_end.unwrap();
    assert!(
        why.contains("a write did not complete within the cadence"),
        "{why}"
    );
    assert!(!status.admitted);
    con.stop().await;
}

fn config_text(
    server: &FakeServer,
    dir: &Path,
    plane: Plane,
    gate: Option<&str>,
    extra: &str,
) -> String {
    let link = server.link(plane);
    let key_file = key_file_in(dir, &link);
    let mut table = toml::Table::new();
    table.insert("server".into(), link.server.into());
    table.insert("server_name".into(), link.server_name.into());
    table.insert("agent".into(), link.agent.into());
    table.insert("agent_id".into(), link.agent_id.into());
    table.insert("plane".into(), plane.as_str().into());
    table.insert("server_certificate".into(), link.server_certificate.into());
    table.insert("certificate".into(), link.certificate.into());
    table.insert("key_file".into(), key_file.into());
    if let Some(gate) = gate {
        table.insert("gate_socket".into(), gate.into());
    }
    format!("{}{extra}", toml::to_string(&table).unwrap())
}

/// **A config whose mode passes 0640, not a regular file, a symlink,
/// minted for the admin plane, or missing a member is refused at start**,
/// each naming what was found. (The owner, the group, the folder and the
/// access list are `the_trust_rule_*`'s.)
#[tokio::test]
async fn a_config_that_is_not_trusted_is_refused_at_start() {
    let server = FakeServer::start().await;
    let dir = crate::test_dir::tempdir().unwrap();
    let good = dir.path().join("gate-con.toml");
    write_mode(
        &good,
        &config_text(&server, dir.path(), Plane::Gate, Some("/gate"), ""),
        0o600,
    );
    let cfg = GateConConfig::load(&good).unwrap();
    assert_eq!(cfg.turns_in_flight, gate_con::DEFAULT_TURNS_IN_FLIGHT);
    assert_eq!(cfg.gate_socket, PathBuf::from("/gate"));
    assert!(
        !format!("{cfg:?}").contains("PRIVATE KEY"),
        "the key is never printed"
    );

    let refused = |path: &Path| GateConConfig::load(path).unwrap_err().to_string();
    for mode in [0o660, 0o604, 0o700, 0o641] {
        let path = dir.path().join(format!("mode-{mode:o}.toml"));
        write_mode(
            &path,
            &config_text(&server, dir.path(), Plane::Gate, Some("/gate"), ""),
            mode,
        );
        let why = refused(&path);
        assert!(why.contains(&format!("{mode:04o}")), "{why}");
    }

    let link = dir.path().join("linked.toml");
    std::os::unix::fs::symlink(&good, &link).unwrap();
    assert!(refused(&link).contains("symlink"));

    let directory = dir.path().join("a-directory.toml");
    std::fs::create_dir(&directory).unwrap();
    assert!(refused(&directory).contains("not a regular file"));

    let admin = dir.path().join("admin.toml");
    write_mode(
        &admin,
        &config_text(&server, dir.path(), Plane::Admin, Some("/gate"), ""),
        0o600,
    );
    assert!(refused(&admin).contains("admin plane"));

    let missing = dir.path().join("missing.toml");
    write_mode(
        &missing,
        &config_text(&server, dir.path(), Plane::Gate, None, ""),
        0o600,
    );
    assert!(refused(&missing).contains("gate_socket"));

    let many = dir.path().join("many-in-flight.toml");
    write_mode(
        &many,
        &config_text(
            &server,
            dir.path(),
            Plane::Gate,
            Some("/gate"),
            "turns_in_flight = 65\n",
        ),
        0o600,
    );
    assert!(refused(&many).contains("outside 1 to 64"));

    // A corrupted line names its number and never its bytes: the file
    // carries a key.
    let corrupt = dir.path().join("corrupt.toml");
    write_mode(
        &corrupt,
        &config_text(
            &server,
            dir.path(),
            Plane::Gate,
            Some("/gate"),
            "SECRETMARKERnotakey = = \"MIIEvQIBADANBgkqhkiG9w0BAQEFAASC\n",
        ),
        0o600,
    );
    let why = refused(&corrupt);
    assert!(why.contains("line "), "{why}");
    assert!(
        !why.contains("SECRETMARKER") && !why.contains("MIIEvQ"),
        "{why}"
    );

    // A key pasted into an integer member is named by its member and line,
    // and its value never appears.
    let pasted = dir.path().join("pasted.toml");
    write_mode(
        &pasted,
        &config_text(
            &server,
            dir.path(),
            Plane::Gate,
            Some("/gate"),
            "turns_in_flight = \"MIIEvQIBADANBgkqhkiG9w0BAQEFAASCSECRETMARKER\"\n",
        ),
        0o600,
    );
    let why = refused(&pasted);
    assert!(why.contains("turns_in_flight"), "{why}");
    assert!(why.contains("line "), "{why}");
    assert!(
        !why.contains("SECRETMARKER") && !why.contains("MIIEvQ"),
        "{why}"
    );

    // **An old config, its key inline, is refused with one sentence** (the
    // brief of 2026-11-27, child 6), naming the member and never its value.
    let inline = dir.path().join("inline.toml");
    write_mode(
        &inline,
        &config_text(
            &server,
            dir.path(),
            Plane::Gate,
            Some("/gate"),
            "key = \"SECRETMARKER\"\n",
        ),
        0o600,
    );
    let why = refused(&inline);
    assert!(
        why.contains("the config carries its key inline (key); a connector reads its key from key_file, a file of its own"),
        "{why}"
    );
    assert!(!why.contains("SECRETMARKER"), "{why}");

    // A relative key file, and a key the certificate is not over.
    let text = config_text(&server, dir.path(), Plane::Gate, Some("/gate"), "");
    let mut table: toml::Table = text.parse().unwrap();
    table.insert("key_file".into(), "gate-con.key".into());
    let relative = dir.path().join("relative.toml");
    write_mode(&relative, &toml::to_string(&table).unwrap(), 0o600);
    assert!(refused(&relative).contains("key_file is not an absolute path"));
    let other = server.link(Plane::Gate);
    table.insert("key_file".into(), key_file_in(dir.path(), &other).into());
    let crossed = dir.path().join("crossed.toml");
    write_mode(&crossed, &toml::to_string(&table).unwrap(), 0o600);
    let why = refused(&crossed);
    assert!(
        why.contains("the certificate is not over the key in"),
        "{why}"
    );
    let not_a_key = dir.path().join("not-a-key.key");
    write_mode(&not_a_key, "not a key\n", 0o640);
    table.insert("key_file".into(), not_a_key.display().to_string().into());
    let unkeyed = dir.path().join("unkeyed.toml");
    write_mode(&unkeyed, &toml::to_string(&table).unwrap(), 0o600);
    let why = refused(&unkeyed);
    assert!(
        why.contains("the key is not one PKCS #8 ECDSA P-256 PEM block"),
        "{why}"
    );

    let none = dir.path().join("none-in-flight.toml");
    write_mode(
        &none,
        &config_text(
            &server,
            dir.path(),
            Plane::Gate,
            Some("/gate"),
            "turns_in_flight = 0\n",
        ),
        0o600,
    );
    assert!(refused(&none).contains("turns_in_flight"));
}

/// **gate-con says that its gate takes the names on a line**
/// (`weaver-link-Spec` section 7), and nothing of the admin plane's beside it.
/// Perturbation: state no capability, and a server never sends the names.
#[tokio::test]
async fn gate_con_states_that_a_line_may_carry_names() {
    let server = FakeServer::start().await;
    let gate = FakeGate::start();
    let cfg = GateConConfig {
        link: server.link(Plane::Gate),
        gate_socket: gate.path.clone(),
        turns_in_flight: 4,
        waiting_bound: gate_con::WAITING_BOUND,
    };
    let running = Running::start(cfg, None, FAST);
    let (hello, _reader, _write) = server.admit_hello(1).await;
    let FromClient::Hello {
        plane,
        capabilities,
        ceiling,
        door,
        tail,
        ..
    } = hello
    else {
        panic!("not a hello: {hello:?}");
    };
    assert_eq!(plane, Plane::Gate);
    assert_eq!(capabilities, Some(vec!["line_names".to_owned()]));
    assert!(ceiling.is_none() && door.is_none() && tail.is_none());
    running.stop().await;
}

/// **The names on a turn's frame reach the line at the gate**, and a frame
/// without them makes the bare line (`weaver-link-Spec` section 7). The frames
/// are spelled here as a server writes them. Perturbations: leave a name out
/// of the frame's type or of what gate-con hands on, and its row fails; write
/// a name that was not given as `null`, and the bare line fails.
#[tokio::test]
async fn the_names_on_a_turns_frame_reach_the_gates_line() {
    let server = FakeServer::start().await;
    let gate = FakeGate::start();
    let cfg = GateConConfig {
        link: server.link(Plane::Gate),
        gate_socket: gate.path.clone(),
        turns_in_flight: 1,
        waiting_bound: gate_con::WAITING_BOUND,
    };
    let running = Running::start(cfg, None, FAST);
    let (mut reader, mut write) = server.admit(15).await;
    for (asked, line) in [
        (
            r#"{"svc":"turn","id":1,"text":"a","conversation":"garden","person":"pe-1","run":"r-1"}"#,
            r#"{"text":"a","conversation":"garden","person":"pe-1","run":"r-1"}"#,
        ),
        (
            r#"{"svc":"turn","id":2,"text":"b","run":"r-2"}"#,
            r#"{"text":"b","run":"r-2"}"#,
        ),
        (r#"{"svc":"turn","id":3,"text":"c"}"#, r#"{"text":"c"}"#),
    ] {
        write.write_all(asked.as_bytes()).await.unwrap();
        write.write_all(b"\n").await.unwrap();
        loop {
            match tokio::time::timeout(SOON, reader.next()).await.unwrap() {
                Line::Frame(frame) if frame.contains(r#""svc":"turn""#) => break,
                Line::Frame(_) => {}
                other => panic!("the turn is answered, got {other:?}"),
            }
        }
        let got = gate.seen.lines.lock().unwrap().pop();
        assert_eq!(got.as_deref(), Some(line), "{asked}");
    }
    running.stop().await;
}

/// **A hello's answer naming a cadence past a day is a protocol fault**,
/// not a timer that overflows the heartbeat.
#[tokio::test]
async fn a_hello_answer_naming_an_absurd_cadence_is_a_protocol_fault() {
    let server = FakeServer::start().await;
    let link = Link::new(server.link(Plane::Gate)).unwrap();
    let (_, attempt) = tokio::join!(
        server.admit(super::frames::CADENCE_MAX_SECS + 1),
        link.connect(FromClient::Hello {
            agent: "karl".into(),
            plane: Plane::Gate,
            tail: None,
            ceiling: None,
            door: None,
            no_transfer: None,
            uid: None,
            capabilities: None,
        })
    );
    match attempt {
        Connect::Failed(why) => assert!(why.contains("cadence"), "{why}"),
        Connect::Admitted(_) => panic!("admitted on an absurd cadence"),
        _ => panic!("expected a protocol fault"),
    }
}

/// **A server whose certificate the pinned authority did not sign is
/// retried at the cap**, as a credential refusal is: the server's authority
/// was rotated, and only a re-installed config can cure it.
#[tokio::test]
async fn a_server_of_another_authority_is_retried_at_the_cap() {
    let server = FakeServer::start().await;
    let other = FakeServer::start().await;
    let gate = FakeGate::start();
    // Pinned to the other authority, dialing this server.
    let mut link = other.link(Plane::Gate);
    link.server = server.listener.local_addr().unwrap().to_string();
    let acceptor = tokio_rustls::TlsAcceptor::from(server.tls.clone());
    let FakeServer { listener, .. } = &server;
    let accept = async {
        loop {
            let Ok((tcp, _)) = listener.accept().await else {
                return;
            };
            let _ = acceptor.accept(tcp).await;
        }
    };
    let cfg = GateConConfig {
        link,
        gate_socket: gate.path.clone(),
        turns_in_flight: 4,
        waiting_bound: gate_con::WAITING_BOUND,
    };
    let mut con = Running::start(cfg, None, FAST);
    let watched = async {
        let status = con.wait("a capped retry", |s| s.next_delay.is_some()).await;
        let why = status.last_end.unwrap();
        assert!(why.contains("authority"), "{why}");
        assert!(
            status.next_delay.unwrap() >= FAST.cap,
            "{:?}",
            status.next_delay
        );
        assert_eq!(status.admissions, 0);
    };
    tokio::select! {
        _ = accept => panic!("the accept loop ended"),
        _ = watched => {}
    }
    con.stop().await;
}

/// **A certificate that the server refuses in the handshake is replaced with
/// no restart** (#989): the refusal comes in no frame, so the dial reads as
/// lost, and the config at its path is read again before the next one.
/// Perturbation: re-read after a refusal's frame alone.
#[tokio::test]
async fn a_certificate_refused_in_the_handshake_is_re_read() {
    let server = FakeServer::start().await;
    let good = server.link(Plane::Gate);
    let mut stale = server.link(Plane::Gate);
    let stray =
        super::fake_server::FakeAuthority::new("weaver-web").mint_client("karl", Plane::Gate);
    (stale.certificate, stale.key) = (stray.certificate_pem, stray.key_pem);
    let (stop, shutdown) = tokio::sync::watch::channel(false);
    let (status, _seen) = tokio::sync::watch::channel(super::client::LinkStatus::default());
    let running = tokio::spawn(async move {
        super::client::run(
            Link::new(stale).unwrap(),
            |config: &super::client::LinkConfig| {
                let hello = FromClient::Hello {
                    agent: config.agent.clone(),
                    plane: Plane::Gate,
                    tail: None,
                    ceiling: None,
                    door: None,
                    no_transfer: None,
                    uid: None,
                    capabilities: None,
                };
                async move { Ok(hello) }
            },
            move || Some(good.clone()),
            FAST,
            shutdown,
            &status,
            None,
            |conn| async move {
                conn.close().await;
                super::client::Ended::Shutdown
            },
        )
        .await;
    });
    let acceptor = tokio_rustls::TlsAcceptor::from(server.tls.clone());
    let (tcp, _) = server.listener.accept().await.unwrap();
    assert!(acceptor.accept(tcp).await.is_err(), "the stray is refused");
    let admitted = tokio::time::timeout(SOON, async {
        loop {
            let (tcp, _) = server.listener.accept().await.unwrap();
            if acceptor.accept(tcp).await.is_ok() {
                return;
            }
        }
    });
    admitted
        .await
        .expect("the config at its path was read again");
    stop.send(true).unwrap();
    tokio::time::timeout(SOON, running).await.unwrap().unwrap();
}

/// **A dial that the server refused in a frame reads the config again too,
/// whatever the word** (`weaver-connectors-Spec` section 5, rule 1): after
/// `malformed`, one of the words that ask for no re-install, the next dial
/// says the config that stands at the path by then. Perturbation: read again
/// after a lost dial alone.
#[tokio::test]
async fn a_dial_refused_in_a_frame_is_re_read() {
    let server = FakeServer::start().await;
    let held = server.link(Plane::Gate);
    let mut fresh = held.clone();
    fresh.agent = "karl-again".to_owned();
    let (stop, shutdown) = tokio::sync::watch::channel(false);
    let (status, _seen) = tokio::sync::watch::channel(super::client::LinkStatus::default());
    let running = tokio::spawn(async move {
        super::client::run(
            Link::new(held).unwrap(),
            |config: &super::client::LinkConfig| {
                let hello = FromClient::Hello {
                    agent: config.agent.clone(),
                    plane: Plane::Gate,
                    tail: None,
                    ceiling: None,
                    door: None,
                    no_transfer: None,
                    uid: None,
                    capabilities: None,
                };
                async move { Ok(hello) }
            },
            move || Some(fresh.clone()),
            FAST,
            shutdown,
            &status,
            None,
            |conn| async move {
                conn.close().await;
                super::client::Ended::Shutdown
            },
        )
        .await;
    });
    let acceptor = tokio_rustls::TlsAcceptor::from(server.tls.clone());
    let (tcp, _) = server.listener.accept().await.unwrap();
    let (read, mut write) = tokio::io::split(acceptor.accept(tcp).await.unwrap());
    let mut reader = LineReader::new(read);
    assert!(matches!(reader.next().await, Line::Frame(_)), "the hello");
    let mut refusal = serde_json::to_vec(&ToClient::Refusal {
        reason: super::frames::Refusal::Malformed,
    })
    .unwrap();
    refusal.push(b'\n');
    write.write_all(&refusal).await.unwrap();
    write.flush().await.unwrap();
    let (hello, _reader, _write) = tokio::time::timeout(SOON, server.admit_hello(15))
        .await
        .expect("a second dial");
    assert!(
        matches!(&hello, FromClient::Hello { agent, .. } if agent == "karl-again"),
        "{hello:?}"
    );
    stop.send(true).unwrap();
    tokio::time::timeout(SOON, running).await.unwrap().unwrap();
}

/// **A stop finishes within the grace even when the server stopped taking
/// bytes.** The fake server answers the hello with a fifteen-second cadence,
/// asks for turns with large closes and never reads again, so gate-con's
/// sends and its writer back up. A shutdown then returns within the grace,
/// not a cadence after it: the relay's sends watch shutdown, and the
/// writer's drain gets only what remains of the grace.
#[tokio::test]
async fn a_stop_finishes_within_the_grace_when_the_server_stopped_reading() {
    let server = FakeServer::start().await;
    let gate = FakeGate::start();
    let cfg = GateConConfig {
        link: server.link(Plane::Gate),
        gate_socket: gate.path.clone(),
        turns_in_flight: 4,
        waiting_bound: gate_con::WAITING_BOUND,
    };
    let slow = Backoff {
        base: Duration::from_secs(30),
        cap: Duration::from_secs(60),
    };
    let con = Running::start(cfg, None, slow);
    let (_reader, mut write) = server.admit(15).await;
    for id in 0..48u64 {
        let mut ask = serde_json::to_vec(&ToClient::Turn {
            id,
            text: "big".into(),
            conversation: None,
            person: None,
            run: None,
        })
        .unwrap();
        ask.push(b'\n');
        write.write_all(&ask).await.unwrap();
    }
    write.flush().await.unwrap();
    // Long enough for the socket's buffers to fill and the sends to back up.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let started = tokio::time::Instant::now();
    let _ = con.stop.send(true);
    tokio::time::timeout(Duration::from_secs(30), con.task)
        .await
        .expect("gate-con stops")
        .unwrap()
        .unwrap();
    let took = started.elapsed();
    assert!(
        took < gate_con::SHUTDOWN_GRACE + Duration::from_secs(2),
        "the stop took {took:?}, past the {:?} grace",
        gate_con::SHUTDOWN_GRACE
    );
}

/// **A connector dials from its `local_address`** (Spec 8): with the member
/// naming `127.0.0.2`, a second loopback address that needs no second card,
/// the server sees the connection from it; with none, from the routes'
/// `127.0.0.1`.
///
/// Perturbation: drop the bind in `client::dial_from`, and the server sees
/// `127.0.0.1` (measured 2026-11-25).
#[tokio::test]
async fn a_connector_dials_from_its_local_address() {
    let server = FakeServer::start().await;
    for (local, seen) in [(None, "127.0.0.1"), (Some("127.0.0.2"), "127.0.0.2")] {
        let mut config = server.link(Plane::Gate);
        config.local_address = local.map(|l: &str| l.parse().unwrap());
        let link = Link::new(config).unwrap();
        let dialing = tokio::spawn(async move {
            link.connect(FromClient::Hello {
                agent: "karl".into(),
                plane: Plane::Gate,
                tail: None,
                ceiling: None,
                door: None,
                no_transfer: None,
                uid: None,
                capabilities: None,
            })
            .await
        });
        let (stream, peer) = tokio::time::timeout(SOON, server.listener.accept())
            .await
            .expect("the connector dials")
            .unwrap();
        assert_eq!(peer.ip().to_string(), seen, "{local:?}");
        drop(stream);
        let _ = tokio::time::timeout(SOON, dialing).await;
    }
}

/// The bytes of a large frame here: more than the path to a peer that does
/// not read can hold, so the writer is still on it.
const LARGE: usize = 3 * 1024 * 1024;

fn part(n: u64) -> FromClient {
    FromClient::Feed {
        instance: "a1".into(),
        n,
        part: 0,
        parts: 1,
        conn: 1,
        bytes: WireBytes("A".repeat(LARGE)),
    }
}

fn event(seq: u64) -> FromClient {
    FromClient::Event {
        position: Position {
            generation: "g".into(),
            offset: seq,
            digest: String::new(),
        },
        replayed: true,
        event: TraceEvent {
            seq,
            mark: None,
            run: None,
            turn: None,
            kind: None,
            raw: "A".repeat(LARGE).into(),
            replayed: false,
        },
    }
}

fn small(id: u64) -> FromClient {
    FromClient::Turn {
        id,
        close: None,
        error: None,
    }
}

/// A connection to a peer that reads only when the test does. Its cadence
/// is far past [`SOON`], so whatever ends within `SOON` did not end on it.
async fn quiet_peer() -> (Connection, LineReader<impl AsyncRead + Unpin>, impl Sized) {
    peer_with(60).await
}

async fn peer_with(cadence: u64) -> (Connection, LineReader<impl AsyncRead + Unpin>, impl Sized) {
    let server = FakeServer::start().await;
    let link = Link::new(server.link(Plane::Admin)).unwrap();
    let hello = FromClient::Hello {
        agent: "karl".into(),
        plane: Plane::Admin,
        tail: None,
        ceiling: None,
        door: None,
        no_transfer: None,
        uid: None,
        capabilities: None,
    };
    let ((reader, write), attempt) = tokio::join!(
        server.admit_with(cadence, Some(64 * 1024)),
        link.connect(hello)
    );
    let Connect::Admitted(conn) = attempt else {
        panic!("admitted by the fake server");
    };
    (conn, reader, write)
}

/// The next `count` frames the peer reads, each by its name.
async fn taken(reader: &mut LineReader<impl AsyncRead + Unpin>, count: usize) -> Vec<String> {
    let read = async {
        let mut names = Vec::new();
        while names.len() < count {
            let Line::Frame(line) = reader.next().await else {
                panic!("the connection ended after {names:?}");
            };
            names.push(match serde_json::from_str::<FromClient>(&line).unwrap() {
                FromClient::Feed { n, .. } => format!("feed {n}"),
                FromClient::Event { event, .. } => format!("event {}", event.seq),
                FromClient::Turn { id, .. } => format!("turn {id}"),
                FromClient::Entry { .. } => "entry".to_owned(),
                FromClient::FeedInstance { .. } => "instance".to_owned(),
                other => panic!("an unlooked-for frame: {other:?}"),
            });
        }
        names
    };
    tokio::time::timeout(SOON, read)
        .await
        .expect("the frames arrive")
}

/// **A small frame waits behind one large frame and not behind every large
/// frame asked before it** (Spec 5, rule 10): the peer reads nothing while
/// large sends of both kinds are asked, each polled once, and then a small
/// one. What the peer then finds ahead of the small one is the first large
/// frame alone. The raw path keeps the same rule.
///
/// Perturbation: queue a large frame without the permit, and every one of
/// them is ahead of the small one.
#[tokio::test]
async fn a_small_frame_waits_behind_one_large_frame() {
    let (conn, mut reader, _write) = quiet_peer().await;
    let beside = conn.sender().unwrap();
    conn.send(part(0)).await.unwrap();
    let mut waiting = Vec::new();
    for frame in [event(1), part(2), event(3)] {
        let mut send = Box::pin(conn.send(frame));
        let _ = futures::poll!(send.as_mut());
        waiting.push(send);
    }
    let mut raw = Box::pin(beside.send(part(4)));
    let _ = futures::poll!(raw.as_mut());
    let refused = beside.try_send(part(5));
    conn.send(small(9)).await.unwrap();

    assert_eq!(taken(&mut reader, 2).await, ["feed 0", "turn 9"]);
    assert!(
        matches!(refused, Err(TrySendError::Full(_))),
        "a large frame was taken beside another"
    );
    let (sent, raw, rest) = tokio::join!(
        futures::future::join_all(waiting),
        raw,
        taken(&mut reader, 4)
    );
    assert!(sent.iter().all(Result::is_ok), "{sent:?}");
    assert!(raw.is_ok());
    assert_eq!(rest, ["event 1", "feed 2", "event 3", "feed 4"]);
    // A close waits for every holder of the write path.
    drop(beside);
    conn.close().await;
}

/// **Frames sent one after another arrive in that order**, large and small:
/// there is one queue, and no frame overtakes the one before it.
///
/// Perturbation: queue a large frame from a task of its own and answer at
/// once, and a small one passes it.
#[tokio::test]
async fn large_and_small_frames_arrive_in_the_order_sent() {
    let (conn, mut reader, _write) = quiet_peer().await;
    let sends = async {
        for frame in [part(1), small(2), event(3), small(4)] {
            conn.send(frame).await.unwrap();
        }
    };
    let ((), names) = tokio::join!(sends, taken(&mut reader, 4));
    assert_eq!(names, ["feed 1", "turn 2", "event 3", "turn 4"]);
    conn.close().await;
}

/// **A large send that waits for the permit ends with the writer**: with the
/// writer's reason where the peer goes, and at once where the writer is
/// aborted by a close. Neither waits out the cadence, and the permit is
/// closed.
///
/// Perturbation: leave the permit open at the writer's end, and the
/// assertion that it is closed fails. The send itself still ends, since the
/// writer's end gives the permit back and drops the queue.
#[tokio::test]
async fn a_large_send_waiting_for_the_permit_ends_with_the_writer() {
    let (conn, reader, write) = quiet_peer().await;
    let beside = conn.sender().unwrap();
    conn.send(part(0)).await.unwrap();
    let mut waiting = Box::pin(conn.send(part(1)));
    assert!(futures::poll!(waiting.as_mut()).is_pending());
    drop((reader, write));
    let why = tokio::time::timeout(SOON, waiting)
        .await
        .expect("the waiting send ends when the peer goes")
        .unwrap_err();
    assert!(why.contains("writing to the server"), "{why}");
    assert!(beside.permit_closed());
    conn.close().await;

    let (conn, _reader, _write) = quiet_peer().await;
    let beside = conn.sender().unwrap();
    conn.send(part(0)).await.unwrap();
    let mut waiting = Box::pin(beside.send(part(1)));
    assert!(futures::poll!(waiting.as_mut()).is_pending());
    conn.close_within(Duration::ZERO).await;
    let sent = tokio::time::timeout(SOON, waiting)
        .await
        .expect("the waiting send ends when the writer is aborted");
    assert!(sent.is_err());
    assert!(beside.permit_closed());
}

/// **A large send waits past the cadence for its turn while the writer goes
/// on**: two writes stand before it, each inside the cadence and the two
/// together past it, and the connection lives.
///
/// Perturbation: hold the wait for the permit to the cadence.
#[tokio::test]
async fn a_large_sends_turn_may_come_after_the_cadence() {
    const CADENCE: u64 = 4;
    let (conn, mut reader, _write) = peer_with(CADENCE).await;
    // A long frame of a kind that takes no permit.
    let long = FromClient::FeedInstance {
        instance: "A".repeat(LARGE),
        beside: None,
    };
    conn.send(long).await.unwrap();
    conn.send(part(2)).await.unwrap();
    let asked = tokio::time::Instant::now();
    let slow = async {
        let mut names = Vec::new();
        for _ in 0..2 {
            tokio::time::sleep(Duration::from_secs(CADENCE) * 3 / 5).await;
            names.append(&mut taken(&mut reader, 1).await);
        }
        (names, reader)
    };
    let send = async {
        let sent = conn.send(part(3)).await;
        (sent, asked.elapsed())
    };
    let ((sent, waited), (names, _reader)) = tokio::join!(send, slow);
    sent.expect("the writer went on writing");
    assert!(waited > Duration::from_secs(CADENCE), "{waited:?}");
    assert_eq!(names, ["instance", "feed 2"]);
}

/// **Small frames are queued while a large one waits**: the gate plane's
/// answers, a task's beside the connection, and the entries' pump. They all
/// pass the large frame that is still waiting.
///
/// Perturbation: take the permit for every kind, and the small sends do not
/// return.
#[tokio::test]
async fn small_frames_are_queued_while_a_large_one_waits() {
    let (mut conn, mut reader, _write) = quiet_peer().await;
    let entries = Entries::new("admin-con");
    conn.carry(entries.clone());
    let beside = conn.sender().unwrap();
    conn.send(part(0)).await.unwrap();
    let mut waiting = Box::pin(conn.send(part(1)));
    assert!(futures::poll!(waiting.as_mut()).is_pending());
    tokio::time::timeout(SOON, async {
        conn.send(small(2)).await.unwrap();
        beside.send(small(3)).await.unwrap();
    })
    .await
    .expect("small frames are queued beside a waiting large one");
    entries.failure("a_test", "an entry met while a large frame waits");
    assert_eq!(
        taken(&mut reader, 4).await,
        ["feed 0", "turn 2", "turn 3", "entry"]
    );
    let (sent, rest) = tokio::join!(waiting, taken(&mut reader, 1));
    sent.unwrap();
    assert_eq!(rest, ["feed 1"]);
    drop(beside);
    conn.close().await;
}
