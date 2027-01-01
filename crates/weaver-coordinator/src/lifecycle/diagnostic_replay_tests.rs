use super::*;
use nix::sys::socket::{MsgFlags, recv, send};
use std::os::fd::AsRawFd;

fn exchange(ordinal: u64) -> ExchangeId {
    ExchangeId {
        opener: Opener::Admin,
        ordinal,
    }
}

fn full(fd: BorrowedFd<'_>) -> usize {
    let packet = [b'x'; 16_384];
    let mut count = 0;
    loop {
        match send(
            fd.as_raw_fd(),
            &packet,
            MsgFlags::MSG_DONTWAIT | MsgFlags::MSG_NOSIGNAL,
        ) {
            Ok(n) => {
                assert_eq!(n, packet.len());
                count += 1;
            }
            Err(nix::errno::Errno::EAGAIN) => return count,
            other => panic!("fill the actual transport: {other:?}"),
        }
    }
}

fn fixture(name: &str, f: impl FnOnce(&mut Setup<'_>, &OrganChannel)) {
    let root = crate::scratch::dir(format!("diagnostic-replay-{name}-{}", std::process::id()));
    let listener = crate::channel::bind_coordination(&root.join("admin.sock")).unwrap();
    let (near, far) = OrganChannel::pair().unwrap();
    let far = far.into_channel();
    let mut owner = Setup::new(&listener, &near, exchange(1)).unwrap();
    owner.ready = true;
    owner.enter_selected = true;
    owner.enter_done = true;
    owner.phase = Phase::Replay;
    owner.replay = Some(Control::new(None));
    f(&mut owner, &far);
}

/// A management peer beside the requester that never reads: its socket is full
/// and one answer it is owed still waits. Answers its number, its far end and
/// how many packets fill it.
fn bystander(owner: &mut Setup<'_>, owed: ExchangeId) -> (usize, OrganChannel, usize) {
    let (near, far) = OrganChannel::pair().unwrap();
    let filled = full(near.as_fd());
    owner.peers.push(Peer {
        channel: Some(near),
        replies: VecDeque::new(),
        first_request_deadline: None,
    });
    let peer = owner.peers.len() - 1;
    owner
        .queue(
            peer,
            OrganEnvelope {
                exchange: owed,
                position: Position::Close,
                payload: weaver_types::Payload::Refusal(LifecycleRefusal::OutOfOrder),
            },
            false,
        )
        .unwrap();
    (peer, far.into_channel(), filled)
}

#[test]
fn diagnostic_replay_stop_abandons_unsent_request_under_actual_send_pressure() {
    fixture("unsent", |owner, far| {
        let (decode, spu) = DecodeChannel::pair().unwrap();
        let spu = spu.into_channel();
        let count = full(decode.as_fd());
        assert!(count > 0);
        owner.replay.as_mut().unwrap().turn = Some(TurnKey("t".into()));
        far.send(&OrganEnvelope {
            exchange: exchange(2),
            position: Position::Open,
            payload: weaver_types::Payload::Directive(LifecycleDirective::Stop {
                cause: weaver_types::Cause { uid: 41 },
            }),
        })
        .unwrap();
        let began = Instant::now();
        assert!(
            !owner
                .replay_wait(
                    &decode,
                    decode.as_fd(),
                    PollFlags::POLLOUT,
                    Some(began + Duration::from_secs(1)),
                    Abandon::Unsent
                )
                .unwrap()
        );
        assert!(began.elapsed() < Duration::from_millis(500));
        let control = owner.replay.as_ref().unwrap();
        assert!(control.cancel_deadline.is_some());
        assert!(!control.active && !control.cancel_sent);
        assert_eq!(control.stop.as_ref().unwrap().exchange, exchange(2));
        let mut bytes = [0; 16_384];
        for _ in 0..count {
            assert_eq!(
                recv(spu.as_fd().as_raw_fd(), &mut bytes, MsgFlags::MSG_DONTWAIT).unwrap(),
                bytes.len()
            );
            assert!(bytes.iter().all(|&b| b == b'x'));
        }
        assert_eq!(
            recv(spu.as_fd().as_raw_fd(), &mut bytes, MsgFlags::MSG_DONTWAIT),
            Err(nix::errno::Errno::EAGAIN),
            "no request or invented Cancel"
        );
    });
}

#[test]
fn diagnostic_replay_graceful_drain_and_join_keep_their_original_intervals() {
    fixture("join", |owner, _| {
        owner.replay.as_mut().unwrap().turn = Some(TurnKey("t".into()));
        owner
            .replay_directive(
                0,
                exchange(2),
                LifecycleDirective::Leave {
                    cause: weaver_types::Cause { uid: 41 },
                    forced: false,
                    rollback: false,
                },
            )
            .unwrap();
        let control = owner.replay.as_ref().unwrap();
        assert!(control.interrupted);
        assert!(control.cancel_deadline.is_none() && control.drain_deadline.is_none());
        assert!(owner.leaving.as_ref().unwrap().deadline.is_none());
        owner
            .replay_directive(
                0,
                exchange(3),
                LifecycleDirective::JoinLeave {
                    cause: weaver_types::Cause { uid: 42 },
                },
            )
            .unwrap();
        let deadline = owner.replay.as_ref().unwrap().cancel_deadline.unwrap();
        owner
            .replay_directive(
                0,
                exchange(4),
                LifecycleDirective::JoinLeave {
                    cause: weaver_types::Cause { uid: 43 },
                },
            )
            .unwrap();
        assert_eq!(
            owner.replay.as_ref().unwrap().cancel_deadline,
            Some(deadline)
        );
        let leave = owner.leaving.as_ref().unwrap();
        assert!(leave.forced);
        assert_eq!(leave.exchange, exchange(2));
        assert_eq!(leave.cause, weaver_types::Cause { uid: 41 });
        assert_eq!(leave.joins.len(), 2);
    });
}

#[test]
fn diagnostic_replay_settled_decode_still_wakes_a_blocked_record_wait() {
    fixture("duplicate", |owner, _| {
        let (decode, spu) = DecodeChannel::pair().unwrap();
        let spu = spu.into_channel();
        let (sink, _reader) = OrganChannel::pair().unwrap();
        assert!(full(sink.as_fd()) > 0);
        let control = owner.replay.as_mut().unwrap();
        control.turn = Some(TurnKey("t".into()));
        control.decode_settled = true;
        control.cancel_sent = true;
        let bytes = serde_json::to_vec(&TokenAnswer::AtRest).unwrap();
        assert!(crate::channel::managed::try_send(spu.as_fd(), &bytes).unwrap());
        let began = Instant::now();
        assert!(matches!(
            owner.replay_wait(
                &decode,
                sink.as_fd(),
                PollFlags::POLLOUT,
                Some(began + Duration::from_secs(1)),
                Abandon::Never
            ),
            Err(ChannelFault::Undecodable)
        ));
        assert!(began.elapsed() < Duration::from_millis(500));
    });
}

#[test]
fn diagnostic_replay_idle_report_keeps_the_original_preload_deadline() {
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    fixture("report-bound", |owner, _| {
        let (decode, spu) = DecodeChannel::pair().unwrap();
        let (mut sink, _reader) = UnixStream::pair().unwrap();
        sink.set_nonblocking(true).unwrap();
        loop {
            match sink.write(&[b'x'; 16_384]) {
                Ok(n) => assert!(n > 0),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                other => panic!("fill the real record sink: {other:?}"),
            }
        }
        let mut recorder = crate::record::Record::from(
            weaver_diagnostic::Recorder::receive(
                sink.into(),
                weaver_diagnostic::RunRef("r".into()),
                weaver_diagnostic::SessionRef("s".into()),
            )
            .unwrap(),
        );
        let author = Author::new(&SessionId("s".into()), &weaver_types::RunId("r".into()));
        let (member, _peer) = UnixStream::pair().unwrap();
        let mut state = crate::state::StateSeam::new(member);
        let control = owner.replay.as_mut().unwrap();
        control.opened = true;
        // An independent outer cap makes a missing parked-ask cap fail rather
        // than leave this instrument blocked forever.
        control.failure_deadline = Some(Instant::now() + Duration::from_secs(1));
        let report = TokenAnswer::Fault(crate::authorship::harness_report(
            weaver_types::FaultCase::ResidencyDegraded,
            "{\"pending\":true}",
        ));
        let spu = spu.into_channel();
        assert!(
            crate::channel::managed::try_send(spu.as_fd(), &serde_json::to_vec(&report).unwrap())
                .unwrap()
        );
        let mut ports = ReplayPorts {
            named: None,
            stream: None,
            management: owner,
            decode: &decode,
            author: &author,
            recorder: &mut recorder,
            state: Some(&mut state),
            failed: false,
        };
        let began = Instant::now();
        assert!(ports.replay(60).is_none());
        assert!(began.elapsed() >= Duration::from_millis(50));
        assert!(began.elapsed() < Duration::from_millis(800));
        assert!(ports.failed && ports.recorder.failed());
        assert!(ports.management.replay.as_ref().unwrap().turn.is_none());
    });
}

#[test]
fn diagnostic_replay_completed_left_survives_unread_bystander_deadline() {
    fixture("left", |owner, _| {
        assert!(full(owner.peers[0].channel.as_ref().unwrap().as_fd()) > 0);
        let deadline = Instant::now() + Duration::from_millis(50);
        owner.leaving = Some(Leaving {
            peer: 0,
            exchange: exchange(2),
            cause: weaver_types::Cause { uid: 41 },
            forced: true,
            rollback: false,
            deadline: Some(deadline),
            joinable: false,
            joins: Vec::new(),
        });
        owner.phase = Phase::Cleanup;
        owner.queue_left().unwrap();
        owner.deliver_left().unwrap();
        assert!(Instant::now() >= deadline);
        assert_eq!(
            owner.left,
            Some(LifecycleAnswer::Left {
                save_point: None,
                forced: true,
                no_state: true,
            })
        );
        assert_eq!(owner.leaving.as_ref().unwrap().deadline, Some(deadline));
        assert!(owner.peers[0].channel.is_none());
    });
}

/// **A bystander that never reads does not keep `Left` from the peer that
/// asked** (#412): the requester has it long before the leave's deadline, and
/// the deadline's passing for the bystander alone undoes nothing.
///
/// Perturbation: deliver the peers' answers one after another, the last peer
/// first, and `Left` comes only at the deadline.
#[test]
fn diagnostic_replay_left_reaches_its_requester_past_an_unread_bystander() {
    fixture("left-beside", |owner, far| {
        let (beside, _unread, _) = bystander(owner, exchange(9));
        let began = Instant::now();
        let deadline = began + Duration::from_millis(1500);
        owner.leaving = Some(Leaving {
            peer: 0,
            exchange: exchange(2),
            cause: weaver_types::Cause { uid: 41 },
            forced: false,
            rollback: false,
            deadline: Some(deadline),
            joinable: false,
            joins: Vec::new(),
        });
        owner.phase = Phase::Cleanup;
        owner.queue_left().unwrap();
        let left = std::thread::scope(|scope| {
            let requester = scope.spawn(|| {
                let mut fds = [PollFd::new(far.as_fd(), PollFlags::POLLIN)];
                let came = poll(&mut fds, 1000_u16).unwrap() == 1;
                came.then(|| (Instant::now(), far.recv().unwrap()))
            });
            owner.deliver_left().expect("a completed leave stays one");
            requester.join().unwrap()
        });
        let left = left.expect("Left comes before the deadline");
        assert!(
            left.0 < began + Duration::from_millis(700),
            "{:?}",
            left.0 - began
        );
        assert_eq!(left.1.exchange, exchange(2));
        assert_eq!(
            left.1.payload,
            weaver_types::Payload::Answer(owner.left.clone().unwrap())
        );
        assert!(Instant::now() >= deadline);
        assert!(
            owner.peers[beside].channel.is_none(),
            "let go at the deadline"
        );
    });
}

#[test]
fn diagnostic_replay_retains_the_exact_interrupted_terminal_until_recorded_close() {
    use std::os::unix::net::UnixStream;
    fixture("terminal-custody", |owner, far| {
        let turn = TurnKey("original-turn".into());
        owner.replay.as_mut().unwrap().turn = Some(turn.clone());
        let (decode, spu) = DecodeChannel::pair().unwrap();
        let spu = spu.into_channel();
        let (sink, _reader) = UnixStream::pair().unwrap();
        let mut recorder = crate::record::Record::from(
            weaver_diagnostic::Recorder::receive(
                sink.into(),
                weaver_diagnostic::RunRef("r".into()),
                weaver_diagnostic::SessionRef("s".into()),
            )
            .unwrap(),
        );
        let author = Author::new(&SessionId("s".into()), &weaver_types::RunId("r".into()));
        let (done, wait_done) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let expected_turn = turn.clone();
            let peer = scope.spawn(move || {
                let take = || {
                    let mut fds = [PollFd::new(spu.as_fd(), PollFlags::POLLIN)];
                    poll(&mut fds, 2000_u16).unwrap();
                    assert!(fds[0].revents().unwrap().contains(PollFlags::POLLIN));
                    let mut bytes = vec![0; 4096];
                    let n =
                        recv(spu.as_fd().as_raw_fd(), &mut bytes, MsgFlags::MSG_DONTWAIT).unwrap();
                    serde_json::from_slice::<TokenDirective>(&bytes[..n]).unwrap()
                };
                // The recorded input identifiers cross as they were given,
                // one no vocabulary holds among them.
                // Perturbation: send an empty list from `refeed_inner`, or
                // the path in its place.
                let TokenDirective::ReFeed {
                    rendered,
                    input_tokens,
                    path,
                    ..
                } = take()
                else {
                    panic!("the drive sends the re-feed")
                };
                assert_eq!(rendered, "rendered");
                assert_eq!(input_tokens, vec![7, u32::MAX]);
                assert_eq!(path, vec![3, 4, 5]);
                far.send(&OrganEnvelope {
                    exchange: exchange(2),
                    position: Position::Open,
                    payload: weaver_types::Payload::Directive(LifecycleDirective::Stop {
                        cause: weaver_types::Cause { uid: 41 },
                    }),
                })
                .unwrap();
                assert_eq!(
                    take(),
                    TokenDirective::Cancel {
                        turn: expected_turn.clone()
                    }
                );
                for answer in [
                    TokenAnswer::RefeedInterrupted {
                        turn: expected_turn.clone(),
                        consumed: 1,
                        resident: 7,
                        capacity: 64,
                    },
                    TokenAnswer::AtRest,
                ] {
                    assert!(
                        crate::channel::managed::try_send(
                            spu.as_fd(),
                            &serde_json::to_vec(&answer).unwrap()
                        )
                        .unwrap()
                    );
                }
                wait_done.recv_timeout(Duration::from_secs(2)).unwrap();
            });
            let mut ports = ReplayPorts {
                named: None,
                stream: None,
                management: owner,
                decode: &decode,
                author: &author,
                recorder: &mut recorder,
                state: None,
                failed: false,
            };
            assert!(
                ports
                    .refeed(
                        &turn,
                        "rendered".into(),
                        vec![7, u32::MAX],
                        vec![3, 4, 5],
                        crate::engine::test_carried().sampling,
                    )
                    .unwrap()
                    .is_none()
            );
            assert!(ports.management.replay.as_ref().unwrap().stop.is_some());
            ports
                .close(
                    &turn,
                    TurnClose::Clean {
                        reply: None,
                        reply_text: None,
                    },
                )
                .unwrap();
            assert!(ports.management.replay.as_ref().unwrap().turn.is_none());
            done.send(()).unwrap();
            peer.join().unwrap();
        });
    });
}

fn take_directive(spu: &OrganChannel) -> TokenDirective {
    let mut fds = [PollFd::new(spu.as_fd(), PollFlags::POLLIN)];
    poll(&mut fds, 2000_u16).unwrap();
    assert!(fds[0].revents().unwrap().contains(PollFlags::POLLIN));
    let mut bytes = vec![0; 4096];
    let n = recv(spu.as_fd().as_raw_fd(), &mut bytes, MsgFlags::MSG_DONTWAIT).unwrap();
    serde_json::from_slice::<TokenDirective>(&bytes[..n]).unwrap()
}

fn spu_sends(spu: &OrganChannel, frame: Vec<u8>) {
    assert!(crate::channel::managed::try_send(spu.as_fd(), &frame).unwrap());
}

fn stop(far: &OrganChannel, ordinal: u64) {
    far.send(&OrganEnvelope {
        exchange: exchange(ordinal),
        position: Position::Open,
        payload: weaver_types::Payload::Directive(LifecycleDirective::Stop {
            cause: weaver_types::Cause { uid: 41 },
        }),
    })
    .unwrap();
}

fn recorder(sink: std::os::unix::net::UnixStream) -> crate::record::Record {
    crate::record::Record::from(
        weaver_diagnostic::Recorder::receive(
            sink.into(),
            weaver_diagnostic::RunRef("r".into()),
            weaver_diagnostic::SessionRef("s".into()),
        )
        .unwrap(),
    )
}

fn delivered(owner: &mut Setup<'_>, far: &OrganChannel) -> OrganEnvelope {
    owner.checkpoint().unwrap();
    let mut fds = [PollFd::new(far.as_fd(), PollFlags::POLLIN)];
    poll(&mut fds, 2000_u16).unwrap();
    assert!(fds[0].revents().unwrap().contains(PollFlags::POLLIN));
    far.recv().unwrap()
}

/// One generation of a stream the enter handed, as the judge reads it.
fn streamed() -> Vec<crate::state::Recalled> {
    let event = |kind: &str, sequence: &str, pairs: &[(&str, &str)]| crate::state::Recalled {
        kind: kind.into(),
        run: "r-source".into(),
        turn: Some("t-1".into()),
        sequence: sequence.into(),
        pairs: pairs
            .iter()
            .map(|(key, raw)| (key.to_string(), raw.to_string()))
            .collect(),
    };
    vec![
        event(
            "model.request",
            "4",
            &[
                ("rendered", r#""hi""#),
                ("template", r#""tmpl""#),
                (
                    "sampling",
                    r#"{"temperature":0.7,"top_k":40,"top_p":0.95,"repetition_penalty":1.1,"repetition_window":64,"seed":37,"generation_seed":5}"#,
                ),
            ],
        ),
        event(
            "model.measurement",
            "6",
            &[
                ("input_tokens", "[1,2]"),
                ("output_tokens", "[3]"),
                ("model", r#""art""#),
                ("weights_hash", r#""h""#),
            ],
        ),
    ]
}

/// **A stream the enter handed is replayed with no member asked**
/// (`weaver-admin-operator-contract` section 8.21): no `recall` is recorded,
/// `replay.identity` names the source and the stream's digest, and what `show`
/// answers follows the record: the turn fed whole and how the replay ended.
///
/// **A bystander that never reads holds none of it up** (#412): the answer it
/// is owed waits across Ready and the whole replay, and is delivered once it
/// reads.
///
/// Perturbations: ask the member for the stream, and no event comes; name the
/// seat's session as the source's, or count the turn before its comparison;
/// wait for every peer's answers before a frame of the engine's is taken, and
/// the replay does not end.
#[test]
fn diagnostic_replay_of_a_handed_stream_names_its_source_and_answers_show() {
    use std::io::Read as _;
    use std::os::unix::net::UnixStream;
    use weaver_types::replay_stream::{EnterReplay, ReplayEnd, ReplaySource, ReplayStanding};
    // What the engine draws, the turns `show` then counts, and its outcome.
    for (drawn, done, certified) in [("[3]", 1, true), ("[4]", 0, false)] {
        fixture(&format!("handed-{done}"), |owner, _| {
            let source = ReplaySource {
                session: "s-source".into(),
                run: "r-source".into(),
                through: 1,
            };
            let named = EnterReplay {
                source: source.clone(),
                turns: 1,
                bytes: 9,
                sha256: "ab".repeat(32),
                go_on: None,
            };
            owner.standing = Some(ReplayStanding::begun("s", &named));
            let (beside, unread, filled) = bystander(owner, exchange(9));
            let (decode, spu) = DecodeChannel::pair().unwrap();
            let spu = spu.into_channel();
            let (sink, mut reader) = UnixStream::pair().unwrap();
            let mut recorder = recorder(sink);
            let author = Author::new(&SessionId("s".into()), &weaver_types::RunId("r".into()));
            let engine = std::thread::spawn(move || {
                assert!(matches!(
                    take_directive(&spu),
                    TokenDirective::ReFeed { .. }
                ));
                spu_sends(
                    &spu,
                    format!(
                        r#"{{"kind":"re_fed","body":{{"emission":"hi","finish":"completed","content":[{{"type":"text","text":"hi"}}],"request":{{"rendered":"hi","template":"tmpl","sampling":{{"temperature":0.7,"top_k":40,"top_p":0.95,"repetition_penalty":1.1,"repetition_window":64,"seed":37,"generation_seed":5}}}},"measurement":{{"input_tokens":[1,2],"output_tokens":{drawn},"model":"art","weights_hash":"h"}},"resident":6,"capacity":64,"scale":null}}}}"#
                    )
                    .into_bytes(),
                );
                spu
            });
            let mut ports = ReplayPorts {
                named: Some(named),
                stream: Some(streamed()),
                management: owner,
                decode: &decode,
                author: &author,
                recorder: &mut recorder,
                state: None,
                failed: false,
            };
            crate::replay::drive(&mut ports, false, "art", None).expect("the walk ends");
            drop(ports);
            drop(engine.join().unwrap());
            drop(recorder);
            let mut record = String::new();
            reader.read_to_string(&mut record).unwrap();
            let lines: Vec<serde_json::Value> = record
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            assert!(
                lines.iter().all(|line| line["kind"] != "recall"),
                "{record}"
            );
            let identity = lines
                .iter()
                .find(|line| line["kind"] == "replay.identity")
                .expect("the identity stands");
            assert_eq!(
                identity["payload"],
                serde_json::json!({
                    "replayed_session": "s-source", "replayed_run": "r-source",
                    "through": 1, "fed_sha256": "ab".repeat(32),
                    "model": "art", "weights_hash": "h", "template": "tmpl",
                })
            );
            let standing = owner.standing.clone().expect("a replay stands");
            assert_eq!((standing.source, standing.done), (source, done));
            let recorded = &lines.last().unwrap()["payload"]["outcome"];
            assert_eq!(
                &serde_json::to_value(&standing.outcome).unwrap(),
                recorded,
                "show answers what the record holds"
            );
            assert_eq!(standing.outcome == Some(ReplayEnd::Certified), certified);
            assert_eq!(owner.peers[beside].replies.len(), 1, "still owed");
            let mut bytes = [0; 16_384];
            for _ in 0..filled {
                recv(
                    unread.as_fd().as_raw_fd(),
                    &mut bytes,
                    MsgFlags::MSG_DONTWAIT,
                )
                .unwrap();
            }
            assert_eq!(delivered(owner, &unread).exchange, exchange(9));
        });
    }
}

/// A ReFeed refusal that crosses an already-sent Cancel is the ReFeed's owed
/// terminal: it is recorded, the Cancel's AtRest is drained, and the Stop is
/// settled rather than the run ending as a protocol failure.
#[test]
fn diagnostic_replay_refusal_crossing_a_sent_cancel_settles_the_stop() {
    use std::os::unix::net::UnixStream;
    fixture("refusal-race", |owner, far| {
        let turn = TurnKey("original-turn".into());
        owner.replay.as_mut().unwrap().turn = Some(turn.clone());
        let (decode, spu) = DecodeChannel::pair().unwrap();
        let spu = spu.into_channel();
        let (sink, _reader) = UnixStream::pair().unwrap();
        let mut recorder = recorder(sink);
        let author = Author::new(&SessionId("s".into()), &weaver_types::RunId("r".into()));
        let overflow = weaver_types::TokenRefusal::Overflow {
            resident: 60,
            requested: 9,
            capacity: 64,
        };
        std::thread::scope(|scope| {
            let expected = turn.clone();
            let refusal = overflow.clone();
            let peer = scope.spawn(move || {
                assert!(matches!(
                    take_directive(&spu),
                    TokenDirective::ReFeed { .. }
                ));
                stop(far, 2);
                assert_eq!(
                    take_directive(&spu),
                    TokenDirective::Cancel { turn: expected }
                );
                // The real SPU refuses before its cancel poll, then answers the
                // Cancel at rest: the refusal is already written when it hears it.
                spu_sends(&spu, serde_json::to_vec(&refusal).unwrap());
                spu_sends(&spu, serde_json::to_vec(&TokenAnswer::AtRest).unwrap());
                spu
            });
            let mut ports = ReplayPorts {
                named: None,
                stream: None,
                management: owner,
                decode: &decode,
                author: &author,
                recorder: &mut recorder,
                state: None,
                failed: false,
            };
            let refused = ports.refeed(
                &turn,
                "rendered".into(),
                vec![7, u32::MAX],
                vec![3, 4, 5],
                crate::engine::test_carried().sampling,
            );
            let spu = peer.join().unwrap();
            match refused {
                Err(TurnError::Refused {
                    turn: named,
                    refusal,
                }) => {
                    assert_eq!(named, turn);
                    assert_eq!(refusal, overflow);
                }
                other => panic!("the refusal is the ReFeed's terminal, got {other:?}"),
            }
            assert!(!ports.failed);
            let control = ports.management.replay.as_ref().unwrap();
            assert!(control.decode_settled && !control.decode_busy && !control.active);
            assert!(control.stop.is_some());
            let mut bytes = [0; 64];
            assert_eq!(
                recv(spu.as_fd().as_raw_fd(), &mut bytes, MsgFlags::MSG_DONTWAIT),
                Err(nix::errno::Errno::EAGAIN),
                "the harness sent nothing after the Cancel"
            );
            assert_eq!(
                recv(
                    decode.as_fd().as_raw_fd(),
                    &mut bytes,
                    MsgFlags::MSG_DONTWAIT
                ),
                Err(nix::errno::Errno::EAGAIN),
                "the Cancel's AtRest was drained"
            );
            ports
                .close(
                    &turn,
                    TurnClose::Stopped {
                        reason: StopReason::Refused,
                        cause: None,
                    },
                )
                .unwrap();
            let answer = delivered(ports.management, far);
            assert_eq!(answer.exchange, exchange(2));
            assert_eq!(
                answer.payload,
                weaver_types::Payload::Answer(LifecycleAnswer::TurnAborted { turn })
            );
        });
    });
}

/// An SPU Fault on a ReFeed with no Cancel sent ends the pass, not the run:
/// the caller closes the bracket stopped and the run stands for Leave, and the
/// bound taken for the fault's record does not outlive it.
#[test]
fn diagnostic_replay_uninterrupted_fault_stands_for_leave() {
    use std::os::unix::net::UnixStream;
    fixture("fault", |owner, _| {
        let turn = TurnKey("original-turn".into());
        owner.replay.as_mut().unwrap().turn = Some(turn.clone());
        let (decode, spu) = DecodeChannel::pair().unwrap();
        let spu = spu.into_channel();
        let (sink, _reader) = UnixStream::pair().unwrap();
        let mut recorder = recorder(sink);
        let author = Author::new(&SessionId("s".into()), &weaver_types::RunId("r".into()));
        let report = crate::authorship::harness_report(
            weaver_types::FaultCase::DeviceFaultDuringGeneration,
            "{\"refeed\":true}",
        );
        std::thread::scope(|scope| {
            let sent = report.clone();
            let peer = scope.spawn(move || {
                assert!(matches!(
                    take_directive(&spu),
                    TokenDirective::ReFeed { .. }
                ));
                spu_sends(&spu, serde_json::to_vec(&TokenAnswer::Fault(sent)).unwrap());
            });
            let mut ports = ReplayPorts {
                named: None,
                stream: None,
                management: owner,
                decode: &decode,
                author: &author,
                recorder: &mut recorder,
                state: None,
                failed: false,
            };
            let faulted = ports.refeed(
                &turn,
                "rendered".into(),
                vec![7, u32::MAX],
                vec![3, 4, 5],
                crate::engine::test_carried().sampling,
            );
            peer.join().unwrap();
            match faulted {
                Err(TurnError::Faulted {
                    turn: named,
                    report: carried,
                }) => {
                    assert_eq!(named, turn);
                    assert_eq!(carried, report);
                }
                other => panic!("an uninterrupted fault is Faulted, got {other:?}"),
            }
            assert!(!ports.failed);
            let control = ports.management.replay.as_ref().unwrap();
            assert!(!control.active && !control.decode_busy);
            assert!(
                control.failure_deadline.is_none(),
                "the fault's record bound must not cap the standing run"
            );
            ports
                .close(
                    &turn,
                    TurnClose::Stopped {
                        reason: StopReason::Fault,
                        cause: None,
                    },
                )
                .unwrap();
            assert!(ports.management.replay.as_ref().unwrap().turn.is_none());
        });
    });
}

/// **A fault at a flush or an elision made again ends the pass, not the run**,
/// as one at a ReFeed does (Spec section 6.2): it is recorded, in the turn where
/// one is open, whose bracket then closes stopped by a fault, no `replay.closed`
/// follows, and the bound of its record does not outlive it.
#[test]
fn diagnostic_replay_a_fault_at_a_cut_stands_for_leave() {
    use crate::replay::tests::{
        CUT_FAULTS, flush_event, generation, holdings, resident_spu, turned_flush_event,
    };
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    let elision = format!(
        r#"{{"envelope":{{"kind":"elision","run":"r-1","sequence":"7"}},"pairs":{{"from":{CUT_FAULTS},"to":9,"resident_before":104,"resident_after":102}}}}"#
    );
    for (name, cut, inside) in [
        ("between", flush_event(7, 104, CUT_FAULTS), false),
        (
            "inside",
            turned_flush_event(7, "t-1", 104, CUT_FAULTS),
            true,
        ),
        ("elided", elision, false),
    ] {
        fixture(&format!("cut-fault-{name}"), |owner, _| {
            let (near, far) = nix::sys::socket::socketpair(
                nix::sys::socket::AddressFamily::Unix,
                nix::sys::socket::SockType::SeqPacket,
                None,
                nix::sys::socket::SockFlag::SOCK_CLOEXEC,
            )
            .unwrap();
            let decode = crate::channel::decode_from_owned(near);
            let spu = std::thread::spawn(move || resident_spu(far, 100, &[100]));
            let (member, mut custodian) = UnixStream::pair().unwrap();
            member.set_nonblocking(true).unwrap();
            let mut state = crate::state::StateSeam::new(member);
            let next = if inside { "t-1" } else { "t-2" };
            let turns = [generation("t-1", 4, 6), cut, generation(next, 9, 11)];
            let held = weaver_types::ask_ordinal::with_ordinal(&holdings(&turns), 1);
            custodian.write_all(held.as_bytes()).unwrap();
            let (sink, mut reader) = UnixStream::pair().unwrap();
            let mut recorder = recorder(sink);
            let author = Author::new(&SessionId("s".into()), &weaver_types::RunId("r".into()));
            let mut ports = ReplayPorts {
                named: None,
                stream: None,
                management: owner,
                decode: &decode,
                author: &author,
                recorder: &mut recorder,
                state: Some(&mut state),
                failed: false,
            };
            let driven = crate::replay::drive(&mut ports, false, "art", None);
            assert!(driven.is_ok(), "{name}: the run stands: {driven:?}");
            assert!(!ports.failed);
            let control = ports.management.replay.as_ref().unwrap();
            assert!(control.turn.is_none() && !control.decode_busy);
            assert!(
                control.failure_deadline.is_none(),
                "{name}: the run is not capped"
            );
            drop(decode);
            spu.join().unwrap();

            reader
                .set_read_timeout(Some(Duration::from_millis(100)))
                .unwrap();
            let (mut record, mut bytes) = (Vec::new(), [0; 16_384]);
            while let Ok(n) = reader.read(&mut bytes)
                && n > 0
            {
                record.extend_from_slice(&bytes[..n]);
            }
            let lines: Vec<serde_json::Value> = String::from_utf8(record)
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            let kinds: Vec<_> = lines.iter().map(|l| l["kind"].as_str().unwrap()).collect();
            assert!(!kinds.contains(&"replay.closed"), "{name}: {kinds:?}");
            let fault = kinds.iter().position(|kind| *kind == "fault").expect(name);
            assert_eq!(
                lines[fault]["turn"].is_string(),
                inside,
                "{name}: {lines:?}"
            );
            let closed = lines.iter().rfind(|l| l["kind"] == "turn.closed").unwrap();
            if inside {
                assert_eq!(kinds.last(), Some(&"turn.closed"), "{name}: {kinds:?}");
                assert_eq!(closed["payload"]["reason"], "fault", "{closed}");
            } else {
                assert_eq!(fault, kinds.len() - 1, "{name}: {kinds:?}");
            }
        });
    }
}

/// What the replay on this thread says as it begins each wait.
fn replay_waits() -> std::sync::mpsc::Receiver<ReplayWait> {
    let (tell, told) = std::sync::mpsc::channel();
    REPLAY_WAITS.set(Some(tell));
    told
}

/// Sends a stop once the replay waits for room to write its record, and comes
/// back once that wait has heard it.
fn stop_while_it_writes(waits: &std::sync::mpsc::Receiver<ReplayWait>, far: &OrganChannel) {
    let until = |reached: fn(&ReplayWait) -> bool, what: &str| {
        let end = Instant::now() + Duration::from_secs(20);
        while !reached(
            &waits
                .recv_timeout(end.saturating_duration_since(Instant::now()))
                .expect(what),
        ) {}
    };
    until(|wait| wait.for_room, "the record waits for room");
    stop(far, 2);
    until(|wait| wait.stop_heard, "the stop is heard in that wait");
}

/// A Stop heard while the fault of a ReFeed is still being written sends no
/// Cancel, since the ReFeed has ended, and the fault stands (Spec section 6.2).
///
/// Perturbation: leave the ReFeed active at its fault, and a Cancel is sent.
#[test]
fn diagnostic_replay_stop_during_a_fault_record_sends_no_cancel() {
    use std::io::Read;
    use std::os::unix::net::UnixStream;
    fixture("fault-record-stop", |owner, far| {
        let turn = TurnKey("original-turn".into());
        owner.replay.as_mut().unwrap().turn = Some(turn.clone());
        let (decode, spu) = DecodeChannel::pair().unwrap();
        let spu = spu.into_channel();
        let (sink, mut reader) = UnixStream::pair().unwrap();
        sink.set_nonblocking(true).unwrap();
        full(sink.as_fd());
        let mut recorder = recorder(sink);
        let author = Author::new(&SessionId("s".into()), &weaver_types::RunId("r".into()));
        let report = crate::authorship::harness_report(
            weaver_types::FaultCase::DeviceFaultDuringGeneration,
            "{\"refeed\":true}",
        );
        std::thread::scope(|scope| {
            let sent = report.clone();
            let waits = replay_waits();
            let peer = scope.spawn(move || {
                assert!(matches!(
                    take_directive(&spu),
                    TokenDirective::ReFeed { .. }
                ));
                // A wait for room before the fault was the ReFeed's own.
                while waits.try_recv().is_ok() {}
                spu_sends(&spu, serde_json::to_vec(&TokenAnswer::Fault(sent)).unwrap());
                // The fault's record is blocked on the full sink when the
                // Stop lands; the ended ReFeed must not be cancelled.
                stop_while_it_writes(&waits, far);
                reader
                    .set_read_timeout(Some(Duration::from_millis(300)))
                    .unwrap();
                let mut bytes = [0; 16_384];
                while reader.read(&mut bytes).is_ok_and(|n| n > 0) {}
                (spu, reader)
            });
            let mut ports = ReplayPorts {
                named: None,
                stream: None,
                management: owner,
                decode: &decode,
                author: &author,
                recorder: &mut recorder,
                state: None,
                failed: false,
            };
            let faulted = ports.refeed(
                &turn,
                "rendered".into(),
                vec![7, u32::MAX],
                vec![3, 4, 5],
                crate::engine::test_carried().sampling,
            );
            let (spu, _reader) = peer.join().unwrap();
            assert!(
                matches!(faulted, Err(TurnError::Faulted { .. })),
                "a Stop during the fault's record leaves it Faulted, got {faulted:?}"
            );
            let control = ports.management.replay.as_ref().unwrap();
            assert!(!control.cancel_sent, "no Cancel to an ended ReFeed");
            let mut bytes = [0; 64];
            assert_eq!(
                recv(spu.as_fd().as_raw_fd(), &mut bytes, MsgFlags::MSG_DONTWAIT),
                Err(nix::errno::Errno::EAGAIN),
                "the SPU received a Cancel"
            );
        });
    });
}

/// A Stop heard while a clean turn.closed is still being written answers
/// AtRest after that close and leaves the pass running (Spec section 6.2).
///
/// Perturbation: take a Stop during the close as one within the turn, and the
/// pass is interrupted.
#[test]
fn diagnostic_replay_stop_during_a_clean_close_keeps_the_pass() {
    use std::io::Read;
    use std::os::unix::net::UnixStream;
    fixture("closing-stop", |owner, far| {
        let turn = TurnKey("original-turn".into());
        owner.replay.as_mut().unwrap().turn = Some(turn.clone());
        let (decode, _spu) = DecodeChannel::pair().unwrap();
        let (sink, mut reader) = UnixStream::pair().unwrap();
        sink.set_nonblocking(true).unwrap();
        full(sink.as_fd());
        let mut recorder = recorder(sink);
        let author = Author::new(&SessionId("s".into()), &weaver_types::RunId("r".into()));
        std::thread::scope(|scope| {
            let waits = replay_waits();
            let drain = scope.spawn(move || {
                // The close's opening checkpoint runs before it is closing:
                // the Stop lands once the close waits on the full sink.
                stop_while_it_writes(&waits, far);
                reader
                    .set_read_timeout(Some(Duration::from_millis(300)))
                    .unwrap();
                let mut bytes = [0; 16_384];
                while reader.read(&mut bytes).is_ok_and(|n| n > 0) {}
                // Kept open: the next turn's record lands on the same sink.
                reader
            });
            let mut ports = ReplayPorts {
                named: None,
                stream: None,
                management: owner,
                decode: &decode,
                author: &author,
                recorder: &mut recorder,
                state: None,
                failed: false,
            };
            ports
                .close(
                    &turn,
                    TurnClose::Clean {
                        reply: None,
                        reply_text: None,
                    },
                )
                .unwrap();
            let _reader = drain.join().unwrap();
            let control = ports.management.replay.as_ref().unwrap();
            assert!(control.turn.is_none());
            assert!(
                !control.interrupted,
                "a Stop between turns does not cancel the pass"
            );
            assert!(control.cancel_deadline.is_none());
            assert!(
                control.stop.is_none(),
                "the Stop was answered after the close"
            );
            assert!(ports.checkpoint().unwrap(), "the pass continues");
            let next = TurnKey("next-turn".into());
            assert!(
                crate::replay::ReplaySeat::replay_turn_started(&mut ports, &next).unwrap(),
                "the next turn replays"
            );
            assert_eq!(ports.management.replay.as_ref().unwrap().turn, Some(next));
            let answer = delivered(&mut *ports.management, far);
            assert_eq!(answer.exchange, exchange(2));
            assert_eq!(
                answer.payload,
                weaver_types::Payload::Answer(LifecycleAnswer::AtRest)
            );
        });
    });
}

/// **The replay's output carries the re-fed generation's mark**, per
/// `weaver-trace-Spec` section 3 and `weaver-spu-Spec` section 6 (#493):
/// the diagnostic record's `model.output` is authored at this site, the
/// fourth of the kind's authors, and forwards the SPU's `invalid_utf8`
/// unread.
///
/// Perturbation: author `invalid_utf8: Vec::new()` at the replay's site,
/// and this fails.
#[test]
fn diagnostic_replay_output_carries_the_emission_mark() {
    use std::io::Read;
    use std::os::unix::net::UnixStream;
    fixture("emission-mark", |owner, _far| {
        let turn = TurnKey("original-turn".into());
        owner.replay.as_mut().unwrap().turn = Some(turn.clone());
        let (decode, _spu) = DecodeChannel::pair().unwrap();
        let (sink, mut reader) = UnixStream::pair().unwrap();
        let mut recorder = recorder(sink);
        let author = Author::new(&SessionId("s".into()), &weaver_types::RunId("r".into()));
        let raw = |s: &str| serde_json::value::RawValue::from_string(s.to_string()).unwrap();
        let generation = weaver_types::Generation {
            invalid_utf8: vec![weaver_types::InvalidUtf8 {
                at: 2,
                bytes: "ff".into(),
            }],
            content: vec![weaver_traits::ContentBlock::Text {
                text: "hi\u{fffd}".into(),
            }],
            unrecovered: vec![],
            emission: "hi\u{fffd}".into(),
            finish: weaver_types::Finish::Completed,
            request: raw(r#"{"rendered":"r","template":"t"}"#),
            measurement: raw(
                r#"{"model":"m","weights_hash":"w","input_tokens":[1],"output_tokens":[2]}"#,
            ),
            resident: 5,
            capacity: 64,
            scale: None,
            difference: None,
        };
        let mut ports = ReplayPorts {
            named: None,
            stream: None,
            management: owner,
            decode: &decode,
            author: &author,
            recorder: &mut recorder,
            state: None,
            failed: false,
        };
        ports.generation(&turn, &generation).unwrap();
        // Closing the sink ends the reader's read at the record's end.
        drop(recorder);
        let mut text = String::new();
        reader.read_to_string(&mut text).unwrap();
        let output = text
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .find(|event| event["kind"] == "model.output")
            .expect("the replay authored its output");
        assert_eq!(
            output["payload"]["invalid_utf8"],
            serde_json::json!([{"at": 2, "bytes": "ff"}]),
            "the replay's mark reaches the record: {output}"
        );
    });
}

/// **A stop heard while a cut still waits to be sent closes the turn as
/// stopped by the directive**, though the walk, which got no answer to the
/// cut, asks for a close as refused: the seat's close names what it heard.
///
/// Perturbation: let `close` take the reason it is given, and it says refused.
#[test]
fn diagnostic_replay_a_stop_at_an_unsent_cut_closes_by_the_directive() {
    use std::io::Read;
    use std::os::unix::net::UnixStream;
    fixture("unsent-cut", |owner, far| {
        let turn = TurnKey("t-1".into());
        owner.replay.as_mut().unwrap().turn = Some(turn.clone());
        let (decode, _spu) = DecodeChannel::pair().unwrap();
        assert!(full(decode.as_fd()) > 0);
        let (sink, mut reader) = UnixStream::pair().unwrap();
        let mut recorder = recorder(sink);
        let author = Author::new(&SessionId("s".into()), &weaver_types::RunId("r".into()));
        let mut ports = ReplayPorts {
            named: None,
            stream: None,
            management: owner,
            decode: &decode,
            author: &author,
            recorder: &mut recorder,
            state: None,
            failed: false,
        };
        let cut = std::thread::scope(|scope| {
            // Past the look before the send, so the wait for room hears it.
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(50));
                stop(far, 2);
            });
            ReplaySeat::flush(&mut ports, 30).unwrap()
        });
        assert_eq!(cut, Cut::Ended);
        ports
            .replay_turn_stopped(&turn, StopReason::Refused)
            .unwrap();
        drop(recorder);
        let mut text = String::new();
        reader.read_to_string(&mut text).unwrap();
        let closed: serde_json::Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
        assert_eq!(closed["kind"], "turn.closed", "{closed}");
        assert_eq!(closed["payload"]["reason"], "directive", "{closed}");
    });
}

/// **SCL-4's interim row on the managed replay: its re-fed cuts name no
/// scale**, the recall carrying none for the election act to send, and the
/// events keep the answer's.
///
/// Perturbation: send a number on the managed flush or elide, and the
/// directive read here names it and this fails.
#[test]
fn diagnostic_replay_interim_cuts_send_a_null_scale() {
    use std::os::unix::net::UnixStream;
    fixture("interim-cuts", |owner, _far| {
        let (decode, spu) = DecodeChannel::pair().unwrap();
        let spu = spu.into_channel();
        let (sink, _reader) = UnixStream::pair().unwrap();
        let mut recorder = recorder(sink);
        let author = Author::new(&SessionId("s".into()), &weaver_types::RunId("r".into()));
        for answer in [
            TokenAnswer::Flushed {
                resident_before: 40,
                resident_after: 30,
                scale: None,
            },
            TokenAnswer::Elided {
                resident_before: 30,
                resident_after: 28,
                scale: None,
            },
        ] {
            spu_sends(&spu, serde_json::to_vec(&answer).unwrap());
        }
        let mut ports = ReplayPorts {
            named: None,
            stream: None,
            management: owner,
            decode: &decode,
            author: &author,
            recorder: &mut recorder,
            state: None,
            failed: false,
        };
        assert_eq!(
            ReplaySeat::flush(&mut ports, 30).unwrap(),
            Cut::Made(40, 30)
        );
        assert_eq!(
            ReplaySeat::elide(&mut ports, 2, 4).unwrap(),
            Cut::Made(30, 28)
        );
        assert_eq!(
            take_directive(&spu),
            TokenDirective::Flush {
                keep: 30,
                scale: None
            }
        );
        assert_eq!(
            take_directive(&spu),
            TokenDirective::Elide {
                from: 2,
                to: 4,
                scale: None
            }
        );
    });
}
