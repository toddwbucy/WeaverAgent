//! Act 3: gate-con against a fake gate and the real listener, and the
//! client half against a fake server where the real one cannot be made to
//! misbehave. No agent is reached: the gate is a `UnixListener` in a
//! temporary directory speaking the gate's line shapes.

use super::client::{Backoff, Connect, Incoming, Link};
pub(super) use super::fake_server::FakeServer;
use super::frames::{FromClient, Line, LineReader, Plane, ToClient};
use super::gate_con::{self, GateConConfig};
pub use super::gate_con_rig::*;
use super::tests::SOON;
use crate::adapters::gate::{self, GateError};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

/// **The gate's request line bound is 48,894 octets**, the organ
/// envelope's capacity beside the dialer's 16 groups (`weaver-gate-Spec`
/// section 4 at WeaverAgent's `ea274ae2`; `weaver-gate-world-contract`
/// section 5): a request line of exactly that many octets is built, and one
/// octet more is refused before any dial. `{"text":""}` is 11 octets of the
/// line. Perturbation: put the bound back at 49,041, and the line one past
/// 48,894 is built.
#[test]
fn the_gate_request_line_bound_is_48894_octets() {
    let at = gate::request_line(&"x".repeat(48_894 - 11)).expect("a line at the bound is built");
    assert_eq!(at.len(), 48_894);
    match gate::request_line(&"x".repeat(48_895 - 11)) {
        Err(GateError::LineTooLong(n)) => assert_eq!(n, 48_895),
        other => panic!("a line one octet past the bound is refused, got {other:?}"),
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
