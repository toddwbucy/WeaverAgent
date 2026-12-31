//! `fork` and `end-fork` over a root, a territory and a published save point
//! of a scratch directory, against a worker that keeps what it was sent
//! (`weaver-admin-Spec` section 4.3).

use super::*;
use crate::TEST_PUBLICATION;
use crate::replay::tests::{MODEL, playing_on, state_stream, stream};
use crate::tests::{
    TEST_UNLOAD_BOUNDS, accept_within, declaration_electing, left_forced, recording_worker,
    silent_worker, stand_in_holder, write_root,
};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::PermissionsExt;
use weaver_types::replay_stream::{ReplayEnd, StateAt};
use weaver_types::{ReplayInput, TurnKey};

/// An agent whose declaration holds the streams' model and context, with one
/// published save point.
struct Agent {
    config: ServiceConfig,
    _scratch: crate::scratch::Scratch,
    holder: Option<std::process::Child>,
    digest: String,
    side: Option<OwnedFd>,
}

impl Drop for Agent {
    fn drop(&mut self) {
        if let Some(mut holder) = self.holder.take() {
            let _ = holder.kill();
            let _ = holder.wait();
        }
        note_cut(None);
    }
}

fn agent(tag: &str, stands: bool) -> Agent {
    let me = nix::unistd::getuid().as_raw();
    let mine = nix::unistd::getgid().as_raw();
    let base = std::env::temp_dir().join(format!("weaver-admin-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("alpha");
    let territory = write_root(&root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    let declaration = declaration_electing("[]")
        .replace(
            "tunable-values = {}",
            "tunable-values = { context-capacity = 4096.0 }",
        )
        .replace("artifact = \"a\"", &format!("artifact = \"{MODEL}\""));
    std::fs::write(territory.join("agent.toml"), declaration).unwrap();
    let room = territory.join(save_points::ROOM);
    std::fs::create_dir(&room).unwrap();
    let bytes = save_points::tests::save_point("r-0", 5, 1, 1_000_000_000, b"image");
    let digest = save_points::judge(&bytes).unwrap().digest;
    std::fs::write(room.join(format!("{digest}.save-point")), &bytes).unwrap();
    let mut config =
        crate::load_service_config_at(&base, "alpha", me, mine).expect("the root reads");
    let owner = save_points::Owner { uid: me, gid: mine };
    TEST_PUBLICATION.with(|cell| cell.set(Some((me, owner))));
    crate::publish_from_room(&config, &AgentName("alpha".into()), &[]).expect("it publishes");
    std::fs::write(room.join("changes-3"), [b'x'; 70]).unwrap();
    std::fs::write(room.join("changes-2"), [b'x'; 9000]).unwrap();
    config.coordination_root = base.join("run");
    std::fs::create_dir_all(config.run_directory()).unwrap();
    let holder = stands.then(|| stand_in_holder(&config));
    let (side, given) = std::os::unix::net::UnixStream::pair().unwrap();
    sink::TEST_SIDE_SINK.with(|sink| *sink.borrow_mut() = Some(given.into()));
    Agent {
        config,
        _scratch: crate::scratch::Scratch(base),
        holder,
        digest,
        side: Some(side.into()),
    }
}

/// The input that takes the tables from the member that runs.
fn from_the_member() -> Vec<u8> {
    playing_on(&"c".repeat(64), b"", |line| {
        line["go_on"]["state"] = serde_json::json!({"from": "member"});
    })
}

/// What the worker was sent beside the directive.
type Sent = (Payload, Vec<OwnedFd>);

/// **A worker that says it is idle, and then takes one directive** with its
/// descriptors and answers what `says` makes of it.
fn worker(
    config: &ServiceConfig,
    says: impl Fn(&LifecycleDirective) -> Payload + Send + 'static,
) -> std::thread::JoinHandle<Option<Sent>> {
    let listener = silent_worker(config);
    let flags = nix::fcntl::FcntlArg::F_SETFL(nix::fcntl::OFlag::O_NONBLOCK);
    nix::fcntl::fcntl(&listener, flags).unwrap();
    std::thread::spawn(move || {
        loop {
            let raw = accept_within(&listener, Duration::from_secs(3))?;
            // SAFETY: the descriptor the accept just made.
            let peer = unsafe { OwnedFd::from_raw_fd(raw) };
            let mut buffer = vec![0u8; weaver_types::MAX_ENVELOPE_BYTES];
            let mut control = nix::cmsg_space!([std::os::fd::RawFd; 8]);
            let mut slices = [std::io::IoSliceMut::new(&mut buffer)];
            let message = nix::sys::socket::recvmsg::<()>(
                peer.as_raw_fd(),
                &mut slices,
                Some(&mut control),
                nix::sys::socket::MsgFlags::MSG_CMSG_CLOEXEC,
            )
            .ok()?;
            let mut fds = Vec::new();
            for cmsg in message.cmsgs().ok()? {
                if let nix::sys::socket::ControlMessageOwned::ScmRights(raws) = cmsg {
                    // SAFETY: the descriptors the kernel just installed.
                    fds.extend(
                        raws.into_iter()
                            .map(|raw| unsafe { OwnedFd::from_raw_fd(raw) }),
                    );
                }
            }
            let bytes = message.bytes;
            let asked: OrganEnvelope = serde_json::from_slice(&buffer[..bytes]).ok()?;
            let Payload::Directive(directive) = &asked.payload else {
                return None;
            };
            let observed = matches!(directive, LifecycleDirective::Observe);
            let payload = if observed {
                idle(None)
            } else {
                says(directive)
            };
            let _ = Coordination::adopt(peer).send(&OrganEnvelope {
                exchange: asked.exchange,
                position: Position::Close,
                payload,
            });
            if !observed {
                return Some((asked.payload, fds));
            }
        }
    })
}

fn idle(fork: Option<ForkStanding>) -> Payload {
    Payload::Answer(LifecycleAnswer::State {
        plan: None,
        state: weaver_types::AgentState::Idle,
        load: None,
        constituents: Vec::new(),
        replay: None,
        changes: None,
        fork: fork.map(Box::new),
    })
}

/// The answer of a worker that made the fork it was asked for.
fn forking(directive: &LifecycleDirective) -> Payload {
    let LifecycleDirective::Fork { run, replay, .. } = directive else {
        return Payload::Refusal(LifecycleRefusal::OutOfOrder);
    };
    Payload::Answer(LifecycleAnswer::Forking {
        run: run.0.clone(),
        beside: "alpha-1".into(),
        source: replay.source.clone(),
        turns: replay.turns,
    })
}

fn ask_fork(agent: &Agent, sent: &[u8]) -> Result<LifecycleAnswer, LifecycleRefusal> {
    super::fork(&agent.config, &AgentName("alpha".into()), sent, &mut None)
}

/// **What the worker is handed, in both forms**: the side run's name, which
/// says that it plays on; the streams' account, with the state's where it was
/// sent; the save point's lineage with the cut in it; and three descriptors,
/// the side intake, the sealed streams and the save point, in that order.
///
/// Perturbations: send the save point before the streams; leave the cut out of
/// the lineage; name the state's stream where the member makes the tables.
#[test]
fn a_fork_hands_the_worker_what_it_needs_in_both_forms() {
    use std::io::{Read, Seek, Write};
    for lines in [true, false] {
        let agent = agent("fork-both", true);
        let sent = if lines {
            playing_on(&agent.digest, &state_stream(), |_| {})
        } else {
            from_the_member()
        };
        let worker = worker(&agent.config, forking);
        let answer = ask_fork(&agent, &sent).expect("it is answered");
        let (directive, mut fds) = worker.join().unwrap().expect("a directive");
        let Payload::Directive(LifecycleDirective::Fork {
            run,
            replay,
            lineage,
            ..
        }) = directive
        else {
            panic!("a fork");
        };
        assert!(run.0.contains("-alpha-") && run.0.ends_with("-play-on"));
        assert!(
            matches!(answer, LifecycleAnswer::Forking { run: side, turns: 2, .. } if side == run.0)
        );
        let fed = stream(MODEL, 4096);
        assert_eq!(replay.bytes, fed.len() as u64);
        assert_eq!(replay.sha256, crate::loop_folder::hex_digest(&fed));
        let state = replay.go_on.expect("it plays on").state;
        assert_eq!(state.map(|state| state.lines), lines.then_some(3));
        assert_eq!(
            (&lineage.save_point, lineage.run.0.as_str()),
            (&agent.digest, "r-0")
        );
        let cut = lineage.built_from.expect("the cut");
        assert_eq!((cut.run.0.as_str(), cut.through), ("r-1", 2));

        assert_eq!(fds.len(), 3);
        let mut save_point = std::fs::File::from(fds.pop().unwrap());
        let mut read = Vec::new();
        save_point.rewind().unwrap();
        save_point.read_to_end(&mut read).unwrap();
        assert_eq!(save_points::judge(&read).unwrap().digest, agent.digest);
        let mut streams = std::fs::File::from(fds.pop().unwrap());
        assert!(streams.write_all(b"x").is_err(), "it is sealed");
        let mut read = Vec::new();
        streams.rewind().unwrap();
        streams.read_to_end(&mut read).unwrap();
        let mut whole = fed;
        whole.extend(if lines { state_stream() } else { Vec::new() });
        assert_eq!(read, whole);
        let mut side = std::os::unix::net::UnixStream::from(fds.pop().unwrap());
        side.write_all(b"a line").unwrap();
        let mut end =
            std::os::unix::net::UnixStream::from(agent.side.as_ref().unwrap().try_clone().unwrap());
        let mut line = [0u8; 6];
        end.read_exact(&mut line).unwrap();
        assert_eq!(&line, b"a line");
    }
}

/// **Each thing a fork lacks refuses by its own word**, and the worker is never
/// directed. An ask that is a replay's in its fault says so as a fork.
///
/// Perturbations: answer `replay_refused`; dial before the save point is found;
/// take a fork where no run stands.
#[test]
fn a_fork_that_lacks_something_is_refused_before_the_worker_is_directed() {
    let refused = |cause| LifecycleRefusal::ForkRefused {
        cause: ForkInput::Replay(cause),
        recorded: None,
        declared: None,
        needed: None,
        free: None,
    };
    let alone = {
        let stream = stream(MODEL, 4096);
        let line = serde_json::json!({
            "form": "replay",
            "source": {"session": "s-1", "run": "r-1", "through": 2},
            "session": "s-2",
            "go_on": null,
            "elect": {"readout": true, "surprisal": true, "field": 4},
            "frames": 1,
            "bytes": stream.len(),
            "sha256": crate::loop_folder::hex_digest(&stream),
        });
        [format!("{line}\n").into_bytes(), stream].concat()
    };
    let cases = [
        (alone, true, refused(ReplayInput::GoOn)),
        (b"{}\n".to_vec(), true, refused(ReplayInput::Input)),
        (from_the_member(), false, LifecycleRefusal::OutOfOrder),
        (
            playing_on(&"c".repeat(64), &state_stream(), |_| {}),
            true,
            LifecycleRefusal::NoSavePoint,
        ),
    ];
    for (sent, stands, expected) in cases {
        let agent = agent("fork-lacks", stands);
        let worker =
            stands.then(|| recording_worker(&agent.config, vec![idle(None), forking_none()]));
        assert_eq!(ask_fork(&agent, &sent), Err(expected.clone()));
        let directed = worker
            .map(|worker| worker.join().unwrap())
            .unwrap_or_default();
        assert!(
            directed
                .iter()
                .all(|sent| matches!(sent, Payload::Directive(LifecycleDirective::Observe))),
            "{expected:?}: {directed:?}"
        );
    }
}

fn forking_none() -> Payload {
    Payload::Refusal(LifecycleRefusal::OutOfOrder)
}

/// **The declaration is held to the record**, and the refusal carries both
/// sides.
#[test]
fn a_fork_of_another_context_names_both_sides() {
    let agent = agent("fork-context", true);
    let at = agent.config.territory.join("agent.toml");
    let declared = std::fs::read_to_string(&at)
        .unwrap()
        .replace("4096.0", "8192.0");
    std::fs::write(&at, declared).unwrap();
    let worker = recording_worker(&agent.config, vec![idle(None)]);
    assert_eq!(
        ask_fork(&agent, &from_the_member()),
        Err(LifecycleRefusal::ForkRefused {
            cause: ForkInput::Replay(ReplayInput::Context),
            recorded: Some("4096".into()),
            declared: Some("8192".into()),
            needed: None,
            free: None,
        })
    );
    drop(worker);
}

/// **The room is three times the save point and once what lies over it**, held
/// to the free memory and the free swap together. A machine that says neither
/// refuses nothing. The changes file that counts is the newest.
///
/// Perturbations: leave the swap out; count the save point once; take the
/// largest changes file.
#[test]
fn a_clear_lack_of_room_alone_refuses() {
    let free = "MemTotal: 9 kB\nMemAvailable:       2 kB\nSwapTotal: 9 kB\nSwapFree:   1 kB\n";
    assert_eq!(free_of(free), Some(3072));
    assert_eq!(judge_room(1000, 72, free), Ok(()));
    assert_eq!(
        judge_room(1000, 73, free),
        Err(LifecycleRefusal::ForkRefused {
            cause: ForkInput::Memory,
            recorded: None,
            declared: None,
            needed: Some(3073),
            free: Some(3072),
        })
    );
    assert_eq!(judge_room(u64::MAX, 1, "MemTotal: 9 kB\n"), Ok(()));
    let agent = agent("fork-room", false);
    let territory = agent.config.territory_fd().unwrap();
    assert_eq!(save_points::newest_changes_bytes(territory), Ok(70));
}

/// **`end-fork` relays the worker's answer**, and any other is out of form.
#[test]
fn an_end_relays_what_the_worker_says() {
    let ended = LifecycleAnswer::ForkEnded {
        run: "alpha-2-play-on".into(),
        outcome: ReplayEnd::Certified,
        lost: 0,
    };
    let aborted = LifecycleAnswer::TurnAborted {
        turn: TurnKey("t-1".into()),
    };
    for (says, expected) in [
        (Payload::Answer(ended.clone()), Ok(ended)),
        (
            Payload::Refusal(LifecycleRefusal::ActivityNotAtRest),
            Err(LifecycleRefusal::ActivityNotAtRest),
        ),
        (Payload::Answer(aborted), Err(LifecycleRefusal::Malformed)),
    ] {
        let agent = agent("fork-end", true);
        let worker = worker(&agent.config, move |_| says.clone());
        assert_eq!(end(&agent.config), expected);
        let (directive, fds) = worker.join().unwrap().expect("a directive");
        assert_eq!(directive, Payload::Directive(LifecycleDirective::EndFork));
        assert!(fds.is_empty());
    }
}

/// **`show` passes the fork on, and `admin.log` holds no text of it.**
#[test]
fn show_passes_a_fork_on_and_the_log_holds_no_text_of_it() {
    let agent = agent("fork-show", true);
    let standing: ForkStanding = serde_json::from_value(serde_json::json!({
        "run": "alpha-2-play-on",
        "source": {"session": "s-1", "run": "r-1", "through": 2},
        "turns": 2,
        "done": 2,
        "outcome": {"kind": "diverged", "divergence": {"turn": "2", "position": 1,
            "recorded_text": "secret", "recomputed_text": "words"}},
    }))
    .unwrap();
    // A leave waits longer where one stands. Perturbation: add nothing.
    assert_eq!(cut_bound(None), Duration::ZERO);
    assert_eq!(
        cut_bound(Some(&standing)).as_millis(),
        u128::from(weaver_types::SIDE_DRAIN_BOUND_MS)
    );
    let worker = recording_worker(&agent.config, vec![idle(Some(standing.clone()))]);
    let answered = crate::show(&agent.config).unwrap();
    let _ = worker.join();
    let LifecycleAnswer::State { fork, .. } = &answered else {
        panic!("{answered:?}");
    };
    assert_eq!(fork.as_deref(), Some(&standing));
    let logged = crate::logged_answer(&answered);
    assert!(logged.contains(r#""outcome":"diverged""#), "{logged}");
    assert!(
        !logged.contains("secret") && !logged.contains("words"),
        "{logged}"
    );
}

/// **An unload that cut a fork says so beside whatever it answers**, a refusal
/// too, and one that cut none has no such member. While a fork stands the
/// leave's wait grows by the time of the side run's last lines.
///
/// Perturbations: drop the member of the worker's `Left`; add it to the answer
/// alone; wait as for a run without a fork.
#[test]
fn an_unload_that_cut_a_fork_says_so() {
    let cut = ForkCut {
        run: "alpha-2-play-on".into(),
        lost: 3,
    };
    let member = r#","fork_cut":{"run":"alpha-2-play-on","lost":3}}"#;
    for stood in [true, false] {
        let mut agent = agent("fork-cut", true);
        let mut left = left_forced();
        if let Payload::Answer(LifecycleAnswer::Left { fork_cut, .. }) = &mut left {
            *fork_cut = stood.then(|| cut.clone());
        }
        let worker = recording_worker(&agent.config, vec![idle(None), left]);
        // The worker's exit frees the run lock.
        let holder = agent.holder.take().unwrap();
        let reaped = std::thread::spawn(move || {
            let sent = worker.join().unwrap();
            let mut holder = holder;
            let _ = holder.kill();
            let _ = holder.wait();
            sent
        });
        let answered = crate::unload_within(&agent.config, TEST_UNLOAD_BOUNDS, true);
        reaped.join().unwrap();
        let answer = answered.expect("it unloads");
        let shown = crate::render_shown(&answer, &cut_member());
        assert_eq!(shown.ends_with(member), stood, "{shown}");
        let refusal = crate::surface::render_refusal(&LifecycleRefusal::BoundaryUnverified);
        let refused = with_cut(refusal);
        assert_eq!(refused.ends_with(member), stood, "{refused}");
        assert!(serde_json::from_str::<serde_json::Value>(&refused).is_ok());
    }
    assert_eq!(cut_bound(None), Duration::ZERO);
}

/// The two forms of the ask, read: a load refuses the member's and a fork takes
/// both.
#[test]
fn only_a_fork_takes_its_tables_from_the_member() {
    let sent = from_the_member();
    assert!(matches!(
        replay::read(&sent[..]).err(),
        Some(LifecycleRefusal::ReplayRefused {
            cause: ReplayInput::GoOn,
            ..
        })
    ));
    let read = replay::read_fork(&sent[..]).expect("it judges");
    assert_eq!(read.state_bytes(), None);
    assert!(StateAt::Member.lines().is_none());
}
