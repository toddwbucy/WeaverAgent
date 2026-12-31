use super::*;
use nix::sys::socket::{AddressFamily, MsgFlags, SockFlag, SockType, recv, send, socketpair};
use serde_json::{Value, json};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;

fn document(task: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({"format":"state-plan-update/1","expected":null,
        "operation":{"authorize":{"task":task,"categories":[],"groups":[],
            "review":{"setup_id":"review","sha256":"2".repeat(64)}}}}))
    .unwrap()
}

#[test]
fn root_plan_cause_is_checked_even_with_effective_root() {
    for (root, cause) in [(false, 0), (false, 1000), (true, 1000)] {
        assert_eq!(
            authorize(root, Ok(Cause { uid: cause })),
            Err(LifecycleRefusal::Unauthorized)
        );
    }
    assert_eq!(authorize(true, Ok(Cause { uid: 0 })), Ok(Cause { uid: 0 }));
    assert_eq!(
        authorize(true, Err(LifecycleRefusal::Malformed)),
        Err(LifecycleRefusal::Malformed)
    );
}

#[test]
fn root_plan_retains_exact_utf8_and_hashes_the_same_bytes() {
    let mut bytes = b" \n".to_vec();
    bytes.extend(document("OPEN the file."));
    bytes.extend(b" \n");
    let prepared = prepare_bytes(bytes.clone(), Cause { uid: 0 }).unwrap();
    let Payload::Directive(LifecycleDirective::PlanUpdate {
        document,
        document_sha256,
        cause,
    }) = &prepared.request.payload
    else {
        panic!()
    };
    assert_eq!(document.as_bytes(), bytes);
    assert_eq!(
        document_sha256.as_str(),
        format!("{:x}", Sha256::digest(&bytes))
    );
    assert_eq!(cause.uid, 0);
    assert_eq!(
        decode_strict::<OrganEnvelope>(std::str::from_utf8(&prepared.wire).unwrap()).unwrap(),
        prepared.request
    );
}

#[test]
fn root_plan_bounds_complete_escaped_envelope_and_sends_no_prefix() {
    let bytes = document("");
    // An empty task is invalid, so compute the exact fit from one byte of content.
    let base = prepare_bytes(document("x"), Cause { uid: 0 }).unwrap();
    let task = "x".repeat(MAX_ENVELOPE_BYTES - base.wire.len() + 1);
    let exact = prepare_bytes(document(&task), Cause { uid: 0 }).unwrap();
    assert_eq!(exact.wire.len(), MAX_ENVELOPE_BYTES);
    assert!(matches!(
        prepare_bytes(document(&(task + "x")), Cause { uid: 0 }),
        Err(LifecycleRefusal::PlanUpdateRefused {
            case: PlanUpdateCase::MalformedPlan,
            ..
        })
    ));
    let escaped = document(&"\"".repeat(20_000));
    assert!(escaped.len() < MAX_ENVELOPE_BYTES);
    assert!(prepare_bytes(escaped, Cause { uid: 0 }).is_err());
    assert!(prepare_bytes(bytes, Cause { uid: 0 }).is_err());
}

#[test]
fn root_plan_rejects_syntax_duplicates_unknown_fields_and_bad_utf8() {
    for bytes in [
        b"{".to_vec(),
        vec![0xff],
        b"[\"state-plan-update/1\",null,{}]".to_vec(),
        String::from_utf8(document("OPEN the file."))
            .unwrap()
            .replace("\"expected\":null", "\"expected\":null,\"expected\":null")
            .into_bytes(),
        String::from_utf8(document("OPEN the file."))
            .unwrap()
            .replacen('{', "{\"extra\":0,", 1)
            .into_bytes(),
    ] {
        assert!(matches!(
            prepare_bytes(bytes, Cause { uid: 0 }),
            Err(LifecycleRefusal::PlanUpdateRefused {
                case: PlanUpdateCase::MalformedPlan,
                read_code: None,
                ..
            })
        ));
    }
}

#[test]
#[ignore = "requires actual root-owned fixed-file custody; run the compiled test as root"]
fn root_plan_fixed_file_checks_opened_descriptor() {
    assert!(nix::unistd::geteuid().is_root());
    let temp = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "root-plan-file-{}",
        crate::random::random_hex(12).unwrap()
    )));
    std::fs::create_dir(&temp).unwrap();
    let root = File::open(temp.as_ref()).unwrap();
    let path = temp.as_ref().join("plan-update.json");
    assert_eq!(
        prepare(root.as_fd(), Cause { uid: 0 }).err(),
        Some(unsafe_file())
    );
    std::fs::write(&path, document("OPEN the file.")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert!(prepare(root.as_fd(), Cause { uid: 0 }).is_ok());
    for mode in [0o620, 0o602, 0o666] {
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(
            prepare(root.as_fd(), Cause { uid: 0 }).err(),
            Some(unsafe_file())
        );
    }
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    nix::unistd::chown(&path, Some(nix::unistd::Uid::from_raw(65534)), None).unwrap();
    assert_eq!(
        prepare(root.as_fd(), Cause { uid: 0 }).err(),
        Some(unsafe_file())
    );
    nix::unistd::chown(&path, Some(nix::unistd::Uid::from_raw(0)), None).unwrap();
    let original = temp.as_ref().join("original");
    std::fs::rename(&path, &original).unwrap();
    std::os::unix::fs::symlink(&original, &path).unwrap();
    assert_eq!(
        prepare(root.as_fd(), Cause { uid: 0 }).err(),
        Some(unsafe_file())
    );
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert_eq!(
        prepare(root.as_fd(), Cause { uid: 0 }).err(),
        Some(unsafe_file())
    );
    std::fs::remove_dir(&path).unwrap();
    nix::unistd::mkfifo(&path, nix::sys::stat::Mode::S_IRUSR).unwrap();
    assert_eq!(
        prepare(root.as_fd(), Cause { uid: 0 }).err(),
        Some(unsafe_file())
    );
    std::fs::remove_file(&path).unwrap();
    std::fs::write(&path, vec![b' '; MAX_ENVELOPE_BYTES + 1]).unwrap();
    assert!(matches!(
        prepare(root.as_fd(), Cause { uid: 0 }),
        Err(LifecycleRefusal::PlanUpdateRefused {
            case: PlanUpdateCase::MalformedPlan,
            ..
        })
    ));
}

fn observation(exchange: &ExchangeId, state: &str, wait: u64) -> Value {
    let enter: Value = serde_json::from_slice(include_bytes!(
        "../../weaver-types/tests/fixtures/state-enter.json"
    ))
    .unwrap();
    let p = &enter["payload"]["body"]["payload"];
    let b = &p["binding"];
    let mut v = json!({"exchange":exchange,"position":"close","payload":{"kind":"answer","body":{"kind":"state","state":state,"load":{
        "session":p["session"],"run":p["run"],"declaration":p["declaration"],"artifact":"/synthetic/decoder.gguf",
        "residual_readout":false,"surprisal":false,"state":{"serving":{"state_management":b["state_management"],"start":b["start"],
        "ste100_scheme":b["ste100_scheme"],"ste100_binary_sha256":"e".repeat(64)}},
        "state_store":{"engine":"sqlite"},"state_member":true,"composer":{"binary":"worker"}
    }}}});
    v["payload"]["body"]["load"]["state"]["serving"]["state_management"]["ste100"]["decision_wait"]
        ["elapsed_ns"] = json!(wait.to_string());
    v
}

fn receive(peer: &std::os::fd::OwnedFd) -> OrganEnvelope {
    let mut bytes = vec![0; MAX_ENVELOPE_BYTES];
    let count = recv(peer.as_raw_fd(), &mut bytes, MsgFlags::empty()).unwrap();
    assert!(count > 0);
    decode_strict(std::str::from_utf8(&bytes[..count]).unwrap()).unwrap()
}
fn transmit(peer: &std::os::fd::OwnedFd, value: &Value) {
    let bytes = serde_json::to_vec(value).unwrap();
    assert_eq!(
        send(peer.as_raw_fd(), &bytes, MsgFlags::MSG_NOSIGNAL).unwrap(),
        bytes.len()
    );
}

#[test]
fn root_plan_exchange_preserves_receipts_refusals_and_lost_answer_without_replay() {
    for case in [
        "updated",
        "stale",
        "read-refused",
        "eof",
        "timeout",
        "foreign-exchange",
        "wrong-position",
        "wrong-seed",
        "wrong-run",
        "turn-attributed",
        "active",
        "no-classifier",
    ] {
        let (end, peer) = socketpair(
            AddressFamily::Unix,
            SockType::SeqPacket,
            None,
            SockFlag::SOCK_CLOEXEC,
        )
        .unwrap();
        let (update, update_peer) = socketpair(
            AddressFamily::Unix,
            SockType::SeqPacket,
            None,
            SockFlag::SOCK_CLOEXEC,
        )
        .unwrap();
        let worker = std::thread::spawn(move || {
            let observed = receive(&peer);
            assert_eq!(
                observed.payload,
                Payload::Directive(LifecycleDirective::Observe)
            );
            let mut facts = observation(
                &observed.exchange,
                if case == "active" { "active" } else { "idle" },
                if case == "timeout" {
                    10_000_000
                } else {
                    2_000_000_000
                },
            );
            if case == "no-classifier" {
                let serving = &mut facts["payload"]["body"]["load"]["state"]["serving"];
                serving["state_management"]
                    .as_object_mut()
                    .unwrap()
                    .remove("ste100");
                serving
                    .as_object_mut()
                    .unwrap()
                    .remove("ste100_binary_sha256");
            }
            transmit(&peer, &facts);
            // The actual worker ends Observe's connection before the next
            // management operation. Reusing it cannot deliver the update.
            drop(peer);
            if matches!(case, "active" | "no-classifier") {
                return;
            }
            let peer = update_peer;
            let request = receive(&peer);
            assert_eq!(request.exchange.ordinal, 1);
            assert!(matches!(
                request.payload,
                Payload::Directive(LifecycleDirective::PlanUpdate { .. })
            ));
            if case == "eof" {
                return;
            }
            if case == "timeout" {
                let mut bytes = [0; 1];
                assert_eq!(
                    recv(peer.as_raw_fd(), &mut bytes, MsgFlags::empty()).unwrap(),
                    0
                );
                return;
            }
            let load = &facts["payload"]["body"]["load"];
            let mut answer = json!({"exchange":request.exchange,"position":"close","payload":{"kind":"answer","body":{"kind":"plan_updated",
                "plan":{"plan_id":{"seed_id":load["state"]["serving"]["start"]["seed_id"],"local_id":"1"},"revision":"1"},
                "source":{"block_id":{"run":load["run"],"sequence":"28","block":"0"},"turn":null}}}});
            if matches!(case, "stale" | "read-refused") {
                answer["payload"] = json!({"kind":"refusal","body":{"kind":"plan_update_refused","case":if case=="stale" {"stale_plan"} else {"read_refused"},
                    "detail":"exact worker detail","rejected_blocks":[],"read_code":if case=="stale" {Value::Null} else {json!("result_unavailable")}}});
            }
            if case == "foreign-exchange" {
                answer["exchange"]["ordinal"] = json!(99)
            }
            if case == "wrong-position" {
                answer["position"] = json!("open")
            }
            if case == "wrong-seed" {
                answer["payload"]["body"]["plan"]["plan_id"]["seed_id"] = json!("foreign")
            }
            if case == "wrong-run" {
                answer["payload"]["body"]["source"]["block_id"]["run"] = json!("foreign-run")
            }
            if case == "turn-attributed" {
                answer["payload"]["body"]["source"]["turn"] = json!("foreign-turn")
            }
            if matches!(case, "wrong-seed" | "wrong-run" | "turn-attributed") {
                let decoded: OrganEnvelope = decode_strict(&answer.to_string())
                    .expect("identity fixture must reach the owner's check, not fail its codec");
                assert!(matches!(
                    decoded.payload,
                    Payload::Answer(LifecycleAnswer::PlanUpdated { .. })
                ));
            }
            transmit(&peer, &answer);
            let mut bytes = [0; 1];
            assert_eq!(
                recv(peer.as_raw_fd(), &mut bytes, MsgFlags::empty()).unwrap(),
                0
            );
        });
        let mut channels = [end, update].into_iter();
        let mut dials = 0;
        let result = exchange(
            prepare_bytes(document("OPEN the file."), Cause { uid: 0 }).unwrap(),
            || {
                dials += 1;
                Ok(Coordination::adopt(
                    channels.next().expect("no third dial or replay"),
                ))
            },
        );
        assert_eq!(
            dials,
            if matches!(case, "active" | "no-classifier") {
                1
            } else {
                2
            }
        );
        match (case, result) {
            ("updated", Ok(LifecycleAnswer::PlanUpdated { .. })) => (),
            (
                "stale",
                Err(LifecycleRefusal::PlanUpdateRefused {
                    case: PlanUpdateCase::StalePlan,
                    detail,
                    read_code: None,
                    ..
                }),
            ) if detail == "exact worker detail" => (),
            (
                "read-refused",
                Err(LifecycleRefusal::PlanUpdateRefused {
                    case: PlanUpdateCase::ReadRefused,
                    detail,
                    read_code: Some(weaver_types::state_flow::ReadRefusalCode::ResultUnavailable),
                    ..
                }),
            ) if detail == "exact worker detail" => (),
            ("eof" | "timeout", Err(LifecycleRefusal::Unanswered)) => (),
            (
                "foreign-exchange" | "wrong-position" | "wrong-seed" | "wrong-run"
                | "turn-attributed",
                Err(LifecycleRefusal::Malformed),
            ) => (),
            ("active", Err(LifecycleRefusal::ActivityNotAtRest)) => (),
            ("no-classifier", Err(LifecycleRefusal::OutOfOrder)) => (),
            other => panic!("{other:?}"),
        }
        worker.join().unwrap();
    }
}

#[test]
fn root_plan_send_and_read_share_the_original_deadline() {
    let (end, peer) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .unwrap();
    let channel = Coordination::adopt(end);
    let expired = Instant::now();
    assert_eq!(
        channel.send_plan_until(b"unused", expired),
        Err(ChannelFault::Unanswered)
    );
    let mut bytes = [0; 1];
    assert_eq!(
        recv(peer.as_raw_fd(), &mut bytes, MsgFlags::MSG_DONTWAIT),
        Err(nix::errno::Errno::EAGAIN)
    );
    assert_eq!(
        channel.recv_plan_until(expired),
        Err(ChannelFault::Unanswered)
    );
}

/// Launched by the harness's actual root/worker/SQLite circuit. Only account
/// lookup and fixture paths differ: authorization, locks, fixed-file reading,
/// UID/pidfd/run-lock authentication and both protocol connections are real.
#[test]
fn root_plan_actual_admin_process() {
    let Some(root) = std::env::var_os("WEAVER_ROOT_PLAN_CIRCUIT") else {
        return;
    };
    assert!(nix::unistd::geteuid().is_root());
    let root = std::path::PathBuf::from(root);
    let config = ServiceConfig {
        agent: "plan-fixture".into(),
        coordination_root: root.join("coord"),
        worker: root.join("unused-worker"),
        spu: root.join("unused-spu"),
        gate: root.join("unused-gate"),
        headroom_bytes: None,
        library_path: None,
        shell_binary: None,
        shell_con_binary: None,
        python_interpreter: None,
        load_bound: Duration::from_secs(10),
        models_root: Ok(None),
        required: None,
        driver_folder: "/nonexistent/driver".into(),
        bus: "/nonexistent/bus".into(),
        territory: root.clone(),
        territory_fd: None,
        save_points: None,
        territory_unjudged: false,
        operator: 0,
        access_gid: 0,
        root: root.join("admin"),
    };
    let dial = || crate::channel::dial(&root.join("admin.sock"), 0, &config.run_directory());
    let request =
        crate::surface::parse_foundation_arguments(["plan-update".into(), config.agent.clone()])
            .unwrap();
    let answer = crate::dispatch_with_plan(&config, request, |config, agent| {
        update_with(config, agent, dial)
    })
    .unwrap();
    let lines = std::fs::read_to_string(config.admin_log()).unwrap();
    assert_eq!(lines.lines().count(), 1, "one dispatch log, no replay");
    let line: Value = serde_json::from_str(lines.trim()).unwrap();
    assert_eq!(line["verb"], "plan-update");
    assert_eq!(line["command"], "weaver-admin plan-update plan-fixture");
    assert_eq!(line["uid"], 0);
    assert_eq!(
        serde_json::from_str::<LifecycleAnswer>(line["outcome"].as_str().unwrap()).unwrap(),
        answer
    );
    let mut channel = dial().unwrap();
    let observed = crate::serving_observe::ask(&mut channel).unwrap();
    let ObservationAnswer::State {
        plan: Some(summary),
        ..
    } = &observed
    else {
        panic!("committed Observe required: {observed:?}");
    };
    assert_eq!(
        answer,
        LifecycleAnswer::PlanUpdated {
            plan: summary.plan.clone(),
            source: summary.last_source.clone()
        }
    );
    let document = std::fs::read(config.root.join("plan-update.json")).unwrap();
    assert_eq!(
        summary.document_sha256.as_str(),
        format!("{:x}", Sha256::digest(document))
    );
    std::fs::write(
        root.join("admin-plan-answer.json"),
        serde_json::to_vec(&answer).unwrap(),
    )
    .unwrap();
}

#[test]
fn root_plan_command_admission_child() {
    let Ok(args) = std::env::var("WEAVER_ROOT_PLAN_COMMAND_ARGS") else {
        return;
    };
    let args: Vec<String> = serde_json::from_str(&args).unwrap();
    let result = crate::run_foundation_arguments(args);
    crate::finish_command(result)
}

#[test]
#[ignore = "actual root command admission with nonroot sudo cause"]
fn root_plan_command_refuses_before_config_and_never_waits_for_stdin() {
    assert!(nix::unistd::geteuid().is_root());
    let root = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "root-plan-command-{}",
        crate::random::random_hex(12).unwrap()
    )));
    for (cause, args, expected) in [
        (
            "73",
            vec!["plan-update", "alpha"],
            LifecycleRefusal::Unauthorized,
        ),
        (
            "+0",
            vec!["plan-update", "alpha"],
            LifecycleRefusal::Malformed,
        ),
        (
            "0",
            vec!["plan-update", "alpha", "--stdin"],
            LifecycleRefusal::Malformed,
        ),
    ] {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "serving_plan::tests::root_plan_command_admission_child",
                "--nocapture",
            ])
            .env(
                "WEAVER_ROOT_PLAN_COMMAND_ARGS",
                serde_json::to_string(&args).unwrap(),
            )
            .env("SUDO_UID", cause)
            .env("WEAVER_ADMIN_CONFIG", root.as_ref())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        // Retain an empty, open stdin pipe. Any stdin read would block instead
        // of completing this fixed command's authorization/shape refusal.
        let input = child.stdin.take().unwrap();
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            if child.try_wait().unwrap().is_some() {
                break;
            }
            if Instant::now() >= end {
                child.kill().unwrap();
                let _ = child.wait();
                panic!("plan command waited for stdin or ignored its admission refusal");
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let output = child.wait_with_output().unwrap();
        drop(input);
        assert_eq!(output.status.code(), Some(crate::surface::EXIT_REFUSED));
        let stdout = String::from_utf8(output.stdout).unwrap();
        let records: Vec<_> = stdout
            .lines()
            .filter(|line| line.starts_with('{'))
            .collect();
        assert_eq!(
            records.len(),
            1,
            "one command answer beside test-runner output"
        );
        assert_eq!(
            serde_json::from_str::<LifecycleRefusal>(records[0]).unwrap(),
            expected
        );
        assert!(!root.as_ref().exists());
    }
}

struct PlanPeerChild(std::process::Child);
impl Drop for PlanPeerChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Re-exec keeps the listener's kernel credentials distinct from the observed
/// worker. A socketpair created before a fork would retain the parent's PID.
#[test]
fn root_plan_foreign_worker_child() {
    let Some(path) = std::env::var_os("WEAVER_PLAN_FOREIGN_PEER") else {
        return;
    };
    use nix::sys::socket::{Backlog, UnixAddr, accept4, bind, listen, socket};
    let path = std::path::PathBuf::from(path);
    let listener = socket(
        AddressFamily::Unix,
        SockType::SeqPacket,
        SockFlag::SOCK_CLOEXEC,
        None,
    )
    .unwrap();
    bind(listener.as_raw_fd(), &UnixAddr::new(&path).unwrap()).unwrap();
    listen(&listener, Backlog::new(1).unwrap()).unwrap();
    std::fs::write(path.with_extension("ready"), std::process::id().to_string()).unwrap();
    // SAFETY: accept4 returns a new descriptor owned only by this child.
    let peer = unsafe {
        <std::os::fd::OwnedFd as std::os::fd::FromRawFd>::from_raw_fd(
            accept4(listener.as_raw_fd(), SockFlag::SOCK_CLOEXEC).unwrap(),
        )
    };
    let mut poll = nix::libc::pollfd {
        fd: peer.as_raw_fd(),
        events: nix::libc::POLLIN,
        revents: 0,
    };
    // SAFETY: the descriptor and stack pollfd remain live through this bounded wait.
    assert!(unsafe { nix::libc::poll(&mut poll, 1, 5000) } > 0);
    let mut bytes = [0; MAX_ENVELOPE_BYTES];
    assert_eq!(
        recv(peer.as_raw_fd(), &mut bytes, MsgFlags::MSG_DONTWAIT).unwrap(),
        0,
        "a different worker must receive no plan-update bytes"
    );
}

#[test]
fn root_plan_second_dial_must_match_the_observed_worker_process() {
    use nix::sys::socket::{UnixAddr, connect, socket};
    let root = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "plan-foreign-{}",
        crate::random::random_hex(12).unwrap()
    )));
    std::fs::create_dir(root.as_ref()).unwrap();
    let path = root.as_ref().join("peer.sock");
    let mut child = PlanPeerChild(
        std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "serving_plan::tests::root_plan_foreign_worker_child",
                "--nocapture",
            ])
            .env("WEAVER_PLAN_FOREIGN_PEER", &path)
            .spawn()
            .unwrap(),
    );
    let until = Instant::now() + Duration::from_secs(5);
    while !path.with_extension("ready").exists() {
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "foreign listener exited before bind"
        );
        assert!(Instant::now() < until, "foreign listener did not bind");
        std::thread::sleep(Duration::from_millis(2));
    }
    let (observed, peer) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .unwrap();
    let worker = std::thread::spawn(move || {
        let request = receive(&peer);
        transmit(
            &peer,
            &observation(&request.exchange, "idle", 1_000_000_000),
        );
    });
    let update = socket(
        AddressFamily::Unix,
        SockType::SeqPacket,
        SockFlag::SOCK_CLOEXEC,
        None,
    )
    .unwrap();
    connect(update.as_raw_fd(), &UnixAddr::new(&path).unwrap()).unwrap();
    let mut channels = [observed, update].into_iter();
    let result = exchange(
        prepare_bytes(document("OPEN the file."), Cause { uid: 0 }).unwrap(),
        || {
            Ok(Coordination::adopt(
                channels.next().expect("only Observe and update dials"),
            ))
        },
    );
    worker.join().unwrap();
    assert_eq!(result, Err(LifecycleRefusal::BoundaryUnverified));
    assert!(channels.next().is_none());
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        assert!(Instant::now() < until, "foreign listener was not closed");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn root_plan_backpressured_send_does_not_renew_the_receive_deadline() {
    let (observed, peer) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .unwrap();
    let (update, update_peer) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .unwrap();
    let filler = [b'x'; 4096];
    let mut queued = Vec::new();
    for bytes in [&filler[..], &filler[..1]] {
        loop {
            match send(
                update.as_raw_fd(),
                bytes,
                MsgFlags::MSG_DONTWAIT | MsgFlags::MSG_NOSIGNAL,
            ) {
                Ok(n) => {
                    assert_eq!(n, bytes.len());
                    queued.push(n);
                }
                Err(nix::errno::Errno::EAGAIN) => break,
                other => panic!("fill plan socket: {other:?}"),
            }
        }
    }
    assert!(!queued.is_empty());
    let (started, sending) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let request = receive(&peer);
        transmit(&peer, &observation(&request.exchange, "idle", 500_000_000));
        // The delay is shorter than the original bound and consumes its send
        // phase. Equality of the observed bounds, not a timing tolerance, pins
        // the read. The peer retains the socket until admin's own expiry.
        sending.recv_timeout(Duration::from_secs(5)).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        let mut bytes = [0; MAX_ENVELOPE_BYTES];
        for count in queued {
            let n = recv(update_peer.as_raw_fd(), &mut bytes, MsgFlags::empty()).unwrap();
            assert_eq!(n, count);
            assert_eq!(&bytes[..n], &filler[..count]);
        }
        assert!(matches!(
            receive(&update_peer).payload,
            Payload::Directive(LifecycleDirective::PlanUpdate { .. })
        ));
        assert_eq!(
            recv(update_peer.as_raw_fd(), &mut bytes, MsgFlags::empty()).unwrap(),
            0
        );
    });
    let mut channels = [observed, update].into_iter();
    let (result, deadlines) = crate::channel::with_plan_deadlines(started, || {
        exchange(
            prepare_bytes(document("OPEN the file."), Cause { uid: 0 }).unwrap(),
            || Ok(Coordination::adopt(channels.next().expect("no replay"))),
        )
    });
    worker.join().unwrap();
    assert_eq!(result, Err(LifecycleRefusal::Unanswered));
    assert_eq!(deadlines.len(), 2, "one send and one receive only");
    assert!(deadlines[0].0 && !deadlines[1].0);
    assert_eq!(
        deadlines[0].1, deadlines[1].1,
        "the receive must inherit the send's exact deadline"
    );
    assert!(
        deadlines[1].2.duration_since(deadlines[0].2) >= Duration::from_millis(25),
        "send must consume a measurable part of the sole budget"
    );
}
