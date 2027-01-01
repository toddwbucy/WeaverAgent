//! **The agent's files at a save point** (`weaver-coordinator-Spec` section
//! 6): the coordinator loop against a stand-in gate and a stand-in member.

use super::tests::{entered_run, test_listener};
use super::*;
use crate::tools::tests::GrantedFor as _;
use std::io::{BufRead, BufReader, Write};
use std::sync::{Arc, Mutex};
use weaver_types::{FilesOutcome, FilesWord, SavePointLeg};

/// The list the run stands on, and the one a save answers.
const LOADED: &str = "5555555555555555555555555555555555555555555555555555555555555555";
const SAVED: &str = "6666666666666666666666666666666666666666666666666666666666666666";

/// The gate's last line where it lost shell-con, and the same as an account
/// carries it.
const LOST_LINE: &str = r#"{"fault":"shell_con_lost"}"#;

/// What the stand-in gate does at one `FilesSave`.
#[derive(Clone, Copy)]
enum Reply {
    Saved,
    Failed(FilesWord),
    /// `shell_con_lost`, and the gate exits.
    Lost,
    /// The gate exits with no answer and no last word.
    Dies,
    /// A dialer's frame first, then saved.
    FrameThenSaved,
    /// The gate refuses its lower, so it is closed before any save.
    RefusesLower,
    /// Saved, by a gate that answers a call's interrupt this much later.
    SlowCallThenSaved(std::time::Duration),
}

/// Every mark the stand-ins made, in arrival order.
type Order = Arc<Mutex<Vec<String>>>;

struct Fixture {
    harness: Coordinator,
    order: Order,
    sink: crate::scratch::Scratch,
    /// The folder of the coordination socket, removed with the fixture.
    _coordination: crate::scratch::Scratch,
}

/// A run at rest with a member seam, a resident SPU and a gate that answers
/// each save as `replies` says.
fn fixture(replies: &[Reply]) -> Fixture {
    let (mut run, _near, sink) = entered_run(None);
    let order: Order = Default::default();
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
    let member = order.clone();
    std::thread::spawn(move || {
        let mut answers = far.try_clone().expect("clone");
        for line in BufReader::new(far).lines() {
            let Ok(line) = line else { break };
            let value: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
            let answer = if let Some(asked) = value["ask"]["snapshot"].as_object() {
                member
                    .lock()
                    .unwrap()
                    .push(format!("<snapshot {}>", asked["files"]));
                format!(
                    r#"{{"answer":{{"snapshot":{{"ask":{},"save-point":"ab.save-point","run":"r-0","sequence":5,"turn":1,"digest":"ab","files":{}}}}}}}"#,
                    asked["ask"], asked["files"]
                )
            } else if let Some(acked) = value["acknowledge"]["snapshot"].as_object() {
                format!(
                    r#"{{"answer":{{"finished":{{"ask":{},"save-point":"ab.save-point"}}}}}}"#,
                    acked["ask"]
                )
            } else {
                continue;
            };
            if answers
                .write_all(
                    format!("{}\n", crate::replay::tests::numbered(&line, &answer)).as_bytes(),
                )
                .is_err()
            {
                break;
            }
        }
    });
    run.state = Some(crate::state::StateSeam::new(near));
    run.files = Some(LOADED.to_string());
    run.files_granted = true;
    run.files_dirty = true;

    let (lifecycle, spu_far) = OrganChannel::pair().expect("spu pair");
    let spu = run.spu.as_mut().expect("resident");
    spu.lifecycle = lifecycle;
    spu.pid = nix::unistd::Pid::from_raw(i32::MAX);
    let spu_far = spu_far.into_channel();
    std::thread::spawn(move || {
        while let Ok(asked) = spu_far.recv() {
            let _ = spu_far.send(&OrganEnvelope {
                exchange: asked.exchange,
                position: Position::Close,
                payload: weaver_types::Payload::Answer(LifecycleAnswer::Released),
            });
        }
    });

    let (gate_near, gate_far) = OrganChannel::pair().expect("gate pair");
    #[allow(clippy::zombie_processes)]
    let child = std::process::Command::new("true").spawn().expect("a child");
    let last_word = crate::spawn::LastWord::quiet();
    if replies.iter().any(|reply| matches!(reply, Reply::Lost)) {
        last_word.speak(LOST_LINE);
    }
    run.gate = Some(GateChannel {
        channel: gate_near,
        pid: nix::unistd::Pid::from_raw(child.id() as i32),
        last_word,
        granted: crate::tools::GrantedTools::of(true, None),
    });
    let gate = order.clone();
    let lowers = !matches!(replies.first(), Some(Reply::RefusesLower));
    let late = replies.iter().find_map(|reply| match reply {
        Reply::SlowCallThenSaved(late) => Some(*late),
        _ => None,
    });
    let replies = replies.to_vec();
    let mut replies = replies.into_iter();
    std::thread::spawn(move || {
        let channel = gate_far.into_channel();
        while let Ok(envelope) = channel.recv() {
            let close = |payload| {
                let _ = channel.send(&OrganEnvelope {
                    exchange: envelope.exchange.clone(),
                    position: Position::Close,
                    payload,
                });
            };
            let mark = |mark: &str| gate.lock().unwrap().push(mark.to_string());
            // **The list of a call already closed and its late answer**,
            // queued ahead of the gate's answers to the leave: each reader
            // passes them.
            if matches!(envelope.payload, weaver_types::Payload::Directive(_)) {
                let _ = channel.send(&late_list());
                let _ = channel.send(&late_answer());
            }
            match envelope.payload {
                weaver_types::Payload::Directive(LifecycleDirective::Quiesce) => {
                    // A dialer's frame the gate had admitted: the drain
                    // refuses it, and the lower would only record it.
                    if late.is_some() {
                        let _ = channel.send(&dialers_frame());
                    }
                    close(weaver_types::Payload::Answer(LifecycleAnswer::GateQuiesced))
                }
                weaver_types::Payload::Directive(LifecycleDirective::Lower) if !lowers => {
                    close(weaver_types::Payload::Refusal(LifecycleRefusal::OutOfOrder))
                }
                weaver_types::Payload::Directive(LifecycleDirective::Lower) => {
                    mark("<lower>");
                    close(weaver_types::Payload::Answer(LifecycleAnswer::GateStopped));
                }
                weaver_types::Payload::Frame(_)
                    if envelope.exchange == dialers_frame().exchange =>
                {
                    mark("<refused>")
                }
                weaver_types::Payload::Tool(_) => mark("<call>"),
                weaver_types::Payload::ToolInterrupt { by } => {
                    mark("<interrupt>");
                    std::thread::sleep(late.unwrap_or_default());
                    close(weaver_types::Payload::ToolAnswer(
                        weaver_types::ToolOutcome::Killed { partial: None, by },
                    ));
                }
                weaver_types::Payload::FilesSave => {
                    mark("<files save>");
                    let reply = replies.next().expect("a save the test expects");
                    if matches!(reply, Reply::FrameThenSaved) {
                        let _ = channel.send(&dialers_frame());
                    }
                    let failed = |word| {
                        weaver_types::Payload::FilesSaved(FilesOutcome::Failed {
                            word,
                            detail: "why".into(),
                        })
                    };
                    match reply {
                        Reply::Dies | Reply::RefusesLower => break,
                        Reply::Saved | Reply::FrameThenSaved | Reply::SlowCallThenSaved(_) => {
                            close(weaver_types::Payload::FilesSaved(FilesOutcome::Saved {
                                list: SAVED.into(),
                                files: 1,
                                bytes: 1,
                                skipped: 0,
                            }));
                        }
                        Reply::Failed(word) => close(failed(word)),
                        Reply::Lost => {
                            close(failed(FilesWord::ShellConLost));
                            break;
                        }
                    }
                }
                _ => {}
            }
        }
    });
    let (listener, coordination) = test_listener();
    let harness = Coordinator {
        coordination: listener,
        organs: OrganBinaries {
            loop_launch: None,
            classify: None,
            spu: "/nonexistent/weaver-spu".into(),
            gate: "/nonexistent/weaver-gate".into(),
        },
        parameters: OrganParameters::default(),
        state: ChannelState::Entered(Box::new(run)),
        composer: None,
    };
    Fixture {
        harness,
        order,
        sink,
        _coordination: coordination,
    }
}

impl Fixture {
    fn run(&mut self) -> &mut Run {
        match &mut self.harness.state {
            ChannelState::Entered(run) => run,
            _ => panic!("the run does not stand"),
        }
    }

    fn entered(&self) -> bool {
        matches!(self.harness.state, ChannelState::Entered(_))
    }

    /// One directive: what the dispatch returned as a fault, and the answer.
    fn direct(&mut self, directive: LifecycleDirective) -> (bool, weaver_types::Payload) {
        let (connection, peer) = OrganChannel::pair().expect("verb pair");
        let peer = peer.into_channel();
        let ended = self
            .harness
            .dispatch_on(&connection, test_exchange_of(), directive, None, None)
            .is_err();
        (ended, peer.recv().expect("the verb is answered").payload)
    }

    fn save_point(&mut self) -> weaver_types::Payload {
        self.direct(LifecycleDirective::SavePoint {
            cause: weaver_types::Cause { uid: 1000 },
        })
        .1
    }

    fn leave(&mut self, forced: bool) -> weaver_types::Payload {
        self.direct(LifecycleDirective::Leave {
            cause: weaver_types::Cause { uid: 1000 },
            forced,
            rollback: false,
        })
        .1
    }

    fn marks(&self) -> Vec<String> {
        self.order.lock().unwrap().clone()
    }

    fn events(&mut self) -> Vec<serde_json::Value> {
        // A standing run's writer may still hold what was authored.
        if let ChannelState::Entered(run) = &mut self.harness.state {
            run.recorder.drain().expect("the writer drains");
        }
        std::fs::read_to_string(&*self.sink)
            .expect("the sink reads")
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line parses"))
            .collect()
    }

    fn event(&mut self, kind: &str) -> Option<serde_json::Value> {
        self.events()
            .into_iter()
            .find(|event| event["kind"] == kind)
    }
}

fn test_exchange_of() -> ExchangeId {
    ExchangeId {
        opener: Opener::Admin,
        ordinal: 1,
    }
}

fn refused(word: FilesWord) -> weaver_types::Payload {
    weaver_types::Payload::Refusal(LifecycleRefusal::SavePointNotTaken {
        missed: SavePointLeg::Files { word },
    })
}

fn snapshot_of(list: &str) -> String {
    format!("<snapshot \"{list}\">")
}

/// **The files, then the member, then the event** (`weaver-shell-con-Spec`
/// section 12.2), the member asked with the new list; and a second save point
/// with no call between asks no save. Perturbations: ask the member first;
/// leave `files_dirty` set after a save.
#[test]
fn a_save_point_saves_the_files_then_asks_the_member() {
    let mut fixture = fixture(&[Reply::Saved]);
    for _ in 0..2 {
        let weaver_types::Payload::Answer(LifecycleAnswer::SavePointTaken { report }) =
            fixture.save_point()
        else {
            panic!("a save point expected");
        };
        assert_eq!(report.files.as_deref(), Some(SAVED));
    }
    assert_eq!(
        fixture.marks(),
        [
            "<files save>".to_string(),
            snapshot_of(SAVED),
            snapshot_of(SAVED)
        ]
    );
    let event = fixture.event("save_point").expect("on the record");
    assert_eq!(event["payload"]["files"], SAVED);
}

/// **No save is asked where no call ran**, nor of an agent with no shell-con
/// tool, whose list is carried on by one save point after another.
/// Perturbations: ask on every save point; ask an ungranted run; drop the list
/// once it is named.
#[test]
fn no_save_is_asked_where_no_call_ran_or_none_is_granted() {
    for (granted, dirty) in [(true, false), (false, false), (false, true)] {
        let mut fixture = fixture(&[]);
        fixture.run().files_granted = granted;
        fixture.run().files_dirty = dirty;
        for _ in 0..2 {
            let answer = fixture.save_point();
            assert!(
                matches!(
                    answer,
                    weaver_types::Payload::Answer(LifecycleAnswer::SavePointTaken { .. })
                ),
                "{answer:?}"
            );
        }
        let twice = [snapshot_of(LOADED), snapshot_of(LOADED)];
        assert_eq!(fixture.marks(), twice, "{granted} {dirty}");
    }
}

/// **A save that fails at rest refuses by the files leg**, the member unasked
/// and the run standing. Perturbation: ask the member whatever the save said.
#[test]
fn a_failed_save_at_rest_asks_the_member_nothing() {
    for word in [
        FilesWord::StoreFull,
        FilesWord::StoreFailed,
        FilesWord::TimeOut,
    ] {
        let mut fixture = fixture(&[Reply::Failed(word), Reply::Saved]);
        assert_eq!(fixture.save_point(), refused(word));
        assert_eq!(fixture.marks(), ["<files save>"]);
        assert!(fixture.entered());
        // The files are still to be saved.
        assert!(matches!(
            fixture.save_point(),
            weaver_types::Payload::Answer(LifecycleAnswer::SavePointTaken { .. })
        ));
    }
}

/// **A graceful leave stops at a failed save, and the next one saves**, the
/// lowered gate standing meanwhile; the save follows the lower. Perturbations:
/// close the gate at its lower, and the second leave has no one to ask; ask
/// before the lower.
#[test]
fn a_graceful_leave_stops_at_a_failed_save_and_tries_again() {
    let mut fixture = fixture(&[Reply::Failed(FilesWord::TimeOut), Reply::Saved]);
    assert_eq!(fixture.leave(false), refused(FilesWord::TimeOut));
    assert!(fixture.entered());
    assert!(fixture.run().lowered_gate.is_some());
    let left = fixture.leave(false);
    let weaver_types::Payload::Answer(LifecycleAnswer::Left {
        save_point: Some(report),
        forced: false,
        ..
    }) = left
    else {
        panic!("a graceful Left with its save point expected, got {left:?}");
    };
    assert_eq!(report.files.as_deref(), Some(SAVED));
    assert_eq!(
        fixture.marks(),
        [
            "<lower>".to_string(),
            "<files save>".into(),
            "<files save>".into(),
            snapshot_of(SAVED)
        ]
    );
}

/// **A forced leave goes on past a failed save and takes no save point of
/// either**, the record saying so.
#[test]
fn a_forced_leave_past_a_failed_save_takes_neither() {
    let mut fixture = fixture(&[Reply::Failed(FilesWord::StoreFailed)]);
    let left = fixture.leave(true);
    assert!(
        matches!(
            left,
            weaver_types::Payload::Answer(LifecycleAnswer::Left {
                save_point: None,
                forced: true,
                ..
            })
        ),
        "{left:?}"
    );
    assert_eq!(fixture.marks(), ["<lower>", "<files save>"]);
    let refusal = fixture.event("refusal").expect("the miss is recorded");
    assert_eq!(refusal["payload"]["asked"]["ask"], "leave", "{refusal}");
    assert!(refusal.to_string().contains("store_failed"), "{refusal}");
}

/// **A save that meets a lost shell-con refuses, and the gate's exit ends
/// service** with the gate's last word on the record. Perturbations: serve on
/// after the gate's death; drop the flag the last word sets.
#[test]
fn a_shell_con_lost_at_a_save_point_ends_service() {
    let mut fixture = fixture(&[Reply::Lost]);
    assert_eq!(fixture.save_point(), refused(FilesWord::ShellConLost));
    assert_eq!(
        fixture.harness.serve_gate_wake(&mut None),
        Err(ChannelFault::Closed)
    );
    let fault = fixture.event("fault").expect("the death is recorded");
    assert!(fault.to_string().contains(r#"shell_con_lost"#), "{fault}");
    assert!(!fixture.marks().iter().any(|m| m.starts_with("<snapshot")));
}

/// **A leave whose save meets the loss turns forced** and takes no save point,
/// the gate's death recorded with its last word. Perturbation: leave it
/// graceful, and it stops in S9 with nothing left to save.
#[test]
fn a_shell_con_lost_at_a_leaves_save_turns_it_forced() {
    let mut fixture = fixture(&[Reply::Lost]);
    let left = fixture.leave(false);
    assert!(
        matches!(
            left,
            weaver_types::Payload::Answer(LifecycleAnswer::Left {
                save_point: None,
                forced: true,
                ..
            })
        ),
        "{left:?}"
    );
    let fault = fixture.event("fault").expect("the death is recorded");
    assert!(fault.to_string().contains("shell_con_lost"), "{fault}");
    assert!(fault.to_string().contains("lost at the save"), "{fault}");
    assert!(fixture.event("save_point").is_none());
}

/// **Files that no gate reaches any more turn the leave forced**, as a lost
/// shell-con does: a gate that did not lower is closed, and a second try
/// would find none either. Perturbation: refuse and leave the run standing,
/// and the unload stops at each try.
#[test]
fn a_leave_with_no_gate_to_save_the_files_turns_forced() {
    let mut fixture = fixture(&[Reply::RefusesLower]);
    let left = fixture.leave(false);
    assert!(
        !matches!(
            left,
            weaver_types::Payload::Refusal(LifecycleRefusal::SavePointNotTaken { .. })
        ),
        "{left:?}"
    );
    assert!(!fixture.entered(), "the run is left");
    assert!(fixture.event("save_point").is_none());
    // The record says that it was forced and which leg was missed.
    let unload = fixture.event("unload").expect("the unload is recorded");
    assert_eq!(unload["payload"]["forced"], true, "{unload}");
    assert!(
        fixture
            .events()
            .iter()
            .any(|event| event["kind"] == "refusal"
                && event.to_string().contains("shell_con_lost")),
        "{:?}",
        fixture.events()
    );
}

/// **A loss met from a stopped leave ends service at the verb**, the lowered
/// gate being watched by nothing.
#[test]
fn a_shell_con_lost_from_a_stopped_leave_ends_service() {
    let mut fixture = fixture(&[Reply::Failed(FilesWord::StoreFull), Reply::Lost]);
    assert_eq!(fixture.leave(false), refused(FilesWord::StoreFull));
    let (ended, answer) = fixture.direct(LifecycleDirective::SavePoint {
        cause: weaver_types::Cause { uid: 1000 },
    });
    assert_eq!(answer, refused(FilesWord::ShellConLost));
    assert!(ended, "service ends");
}

/// **A kept gate that dies at its save takes the files with it**, whatever its
/// last word: service ends at the verb. Perturbation: end it on the word
/// alone.
#[test]
fn a_kept_gate_that_dies_at_its_save_ends_service() {
    let mut fixture = fixture(&[Reply::Failed(FilesWord::StoreFull), Reply::Dies]);
    assert_eq!(fixture.leave(false), refused(FilesWord::StoreFull));
    let (ended, answer) = fixture.direct(LifecycleDirective::SavePoint {
        cause: weaver_types::Cause { uid: 1000 },
    });
    assert_eq!(answer, refused(FilesWord::ShellConLost));
    assert!(ended, "service ends");
}

/// **A dialer's frame sent while the files are saved waits on the shelf.**
#[test]
fn a_frame_sent_during_a_save_waits_on_the_shelf() {
    let mut fixture = fixture(&[Reply::FrameThenSaved]);
    fixture.save_point();
    assert_eq!(fixture.run().held_frames.len(), 1);
}

/// **A frame that a full shelf lets go is on the record**, as at a call.
/// Perturbation: drop it in silence, and there is no fault.
#[test]
fn a_frame_past_the_shelf_at_a_save_is_recorded() {
    let mut fixture = fixture(&[Reply::FrameThenSaved]);
    for _ in 0..crate::engine::MAX_HELD_FRAMES {
        fixture.run().held_frames.push_back(late_list());
    }
    fixture.save_point();
    assert_eq!(
        fixture.run().held_frames.len(),
        crate::engine::MAX_HELD_FRAMES
    );
    let fault = fixture.event("fault").expect("the drop is recorded");
    assert!(fault.to_string().contains("held-frames-bound"), "{fault}");
}

/// **A gate's death at rest ends service where its last word says shell-con is
/// lost**, and as before where it says nothing. No cgroup handle stands here,
/// so only the word can end it.
#[test]
fn a_gates_last_word_ends_service_only_for_a_lost_shell_con() {
    for (line, ends) in [(Some(LOST_LINE), true), (Some("{}"), false), (None, false)] {
        let mut fixture = fixture(&[]);
        if let Some(line) = line {
            fixture.run().gate.as_ref().unwrap().last_word.speak(line);
        }
        assert_eq!(
            fixture.harness.organ_died(OrganDeath::Gate).is_err(),
            ends,
            "{line:?}"
        );
    }
}

/// **A turn that lost such a gate names the word and ends service**; another
/// death's account is as it was, with no last word. **A leave's wind-down goes
/// on forced**, though the leave being carried out is not the run's to show.
/// Perturbations: put every gate's last word on the account; ask the run
/// alone whether a leave stands; force for a dead SPU alone.
#[test]
fn a_turn_that_lost_the_gate_to_the_loss_ends_service() {
    use crate::tools_cgroup::Context;
    for (line, context, lost, ends) in [
        (LOST_LINE, Context::Serving, true, true),
        (LOST_LINE, Context::Leave, true, false),
        (r#"{"gate_death":"x"}"#, Context::Serving, false, false),
    ] {
        let mut fixture = fixture(&[]);
        let run = fixture.run();
        let (gate_near, gate_far) = OrganChannel::pair().expect("gate pair");
        drop(gate_far);
        let gate = run.gate.as_mut().unwrap();
        gate.channel = gate_near;
        gate.last_word.speak(line);
        let closed = close_turn_on_death(run, context);
        assert_eq!(closed.is_err(), ends, "{line} {context:?}");
        assert!(run.spu.is_some());
        assert_eq!(wind_down_cannot_run(run), lost, "{line} {context:?}");
        let fault = fixture.event("fault").expect("the death is recorded");
        assert_eq!(fault.to_string().contains("last_word"), lost, "{fault}");
    }
}

/// A frame that asks the SPU for one call, and an unload sent while the gate
/// holds that call. Serves the frame and carries out the leave it held, unless
/// `held`, and answers what the unload was told.
fn an_unload_meets_a_call(
    fixture: &mut Fixture,
    slow: std::time::Duration,
    forced: bool,
    held: bool,
) -> Option<weaver_types::Payload> {
    let decode_peer = slow_after_a_call(fixture.run(), slow);
    let (echo, _echo_dir) = super::tests::echo_arm();
    let run = fixture.run();
    run.loop_arm = Some(echo);
    run.held_frames.push_back(OrganEnvelope {
        exchange: ExchangeId {
            opener: Opener::Gate,
            ordinal: 1,
        },
        position: Position::Open,
        payload: weaver_types::Payload::Frame(weaver_types::TurnFrame::carry(
            b"{\"text\":\"run something\"}",
        )),
    });
    let (verb_end, admin_end) = OrganChannel::pair().expect("admin pair");
    let admin = admin_end.into_channel();
    let teller = admin.try_clone().expect("admin's end");
    let order = fixture.order.clone();
    let unload = std::thread::spawn(move || {
        wait_for(&order, "<call>");
        teller
            .send(&OrganEnvelope {
                exchange: test_exchange_of(),
                position: Position::Open,
                payload: weaver_types::Payload::Directive(LifecycleDirective::Leave {
                    cause: weaver_types::Cause { uid: 1000 },
                    forced,
                    rollback: false,
                }),
            })
            .expect("the leave sends");
    });
    let served = fixture.harness.serve_shelf(&mut Some(verb_end));
    assert!(served.is_ok(), "{served:?}");
    unload.join().expect("the unload's thread");
    if held {
        return None;
    }
    let ended = fixture.harness.carry_out_held_leave();
    assert!(ended.is_ok(), "{ended:?}");
    let answer = admin.recv().expect("the leave is answered").payload;
    fixture.harness.state = ChannelState::Left;
    decode_peer.join().expect("the decode peer");
    Some(answer)
}

fn wait_for(order: &Order, mark: &str) {
    while !order.lock().unwrap().iter().any(|made| made == mark) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// **A plain unload that meets a call keeps the files and its save point,
/// however long the work after the call lasts** (`weaver-coordinator-Spec`
/// section 6): the call is interrupted, then the closing turn's generation, or
/// the gate's own end of the call, takes longer than the lower's bound. The
/// gate still has its whole bound to lower in and is kept for the save, and a
/// call's answer that comes late does not end the drain before the gate has
/// answered it. The 11 seconds are the time that must not count. Perturbation: anchor a plain
/// leave at its interrupt, and the gate is closed unread, the leave turns
/// forced and no save point is taken.
#[test]
fn a_plain_unload_saves_the_files_however_long_the_work_after_a_call() {
    let long = std::time::Duration::from_millis(weaver_types::LOWER_BOUND_MS + 1_000);
    let none = std::time::Duration::ZERO;
    let case = |reply, slow, refused: &[&str]| {
        let mut fixture = fixture(&[reply]);
        let began = std::time::Instant::now();
        let left = an_unload_meets_a_call(&mut fixture, slow, false, false);
        assert!(began.elapsed() >= long, "the work after the call was long");
        let Some(weaver_types::Payload::Answer(LifecycleAnswer::Left {
            forced, save_point, ..
        })) = left
        else {
            panic!("{left:?}");
        };
        let mut marks = vec!["<call>", "<interrupt>"];
        marks.extend(refused);
        marks.extend(["<lower>", "<files save>"]);
        let saved = snapshot_of(SAVED);
        marks.push(&saved);
        assert_eq!(fixture.marks(), marks);
        assert!(!forced, "the leave stayed graceful");
        assert_eq!(
            save_point.and_then(|report| report.files).as_deref(),
            Some(SAVED)
        );
    };
    std::thread::scope(|scope| {
        scope.spawn(|| case(Reply::Saved, long, &[]));
        scope.spawn(|| case(Reply::SlowCallThenSaved(long), none, &["<refused>"]));
    });
}

/// **Only a force's interrupt starts the lower's bound and the leave's shared
/// deadline** (`weaver-admin-Spec` section 6.1): a sole force's from its own
/// interrupt, a plain leave's that a declared bound turned forced from the
/// interrupt at that moment and never from the first, and a plain leave's from
/// none. A join takes the second one's path, and only root can dial one.
/// Perturbations: anchor every leave at its first interrupt; anchor none.
#[test]
fn only_a_forces_interrupt_anchors_the_leave() {
    let none = std::time::Duration::ZERO;
    let mut plain = fixture(&[Reply::Saved]);
    an_unload_meets_a_call(&mut plain, none, false, true);
    assert_eq!(plain.run().leave_anchor, None);

    let mut sole = fixture(&[Reply::Saved]);
    an_unload_meets_a_call(&mut sole, none, true, true);
    assert!(sole.run().leave_anchor.is_some());

    let late = std::time::Duration::from_millis(2_000);
    let mut turned = fixture(&[Reply::SlowCallThenSaved(late)]);
    turned.run().drain_bound = Some(1);
    let began = std::time::Instant::now();
    an_unload_meets_a_call(&mut turned, none, false, true);
    let anchor = turned.run().leave_anchor.expect("the force's interrupt");
    assert!(
        anchor >= began + std::time::Duration::from_secs(1),
        "the interrupt at the bound, not the first"
    );
}

/// An SPU that asks one call at its first append and answers each later one
/// with a text, the first of them `slow` after it was asked.
fn slow_after_a_call(run: &mut Run, slow: std::time::Duration) -> std::thread::JoinHandle<()> {
    use nix::sys::socket::{
        AddressFamily, MsgFlags, SockFlag, SockType, recv as sock_recv, send as sock_send,
        socketpair,
    };
    use std::os::fd::AsRawFd;
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    run.spu.as_mut().expect("the arm stands").decode = crate::channel::decode_from_owned(near);
    std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let mut asked = 0;
        while let Ok(n) = sock_recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()) {
            if n == 0 {
                return;
            }
            asked += 1;
            if asked == 2 {
                std::thread::sleep(slow);
            }
            let (content, emission) = if asked == 1 {
                let call = weaver_traits::ToolCall {
                    name: "sh".into(),
                    arguments: r#"{"command":"sleep 5"}"#.into(),
                };
                (
                    vec![weaver_traits::ContentBlock::ToolCall(call)],
                    "calling".to_string(),
                )
            } else {
                let text = "where the work stands".to_string();
                (
                    vec![weaver_traits::ContentBlock::Text { text: text.clone() }],
                    text,
                )
            };
            let raw =
                |text: &str| serde_json::value::RawValue::from_string(text.to_string()).unwrap();
            let answer = weaver_types::TokenAnswer::Generated(weaver_types::Generation {
                invalid_utf8: Vec::new(),
                unrecovered: vec![],
                content,
                emission,
                finish: weaver_types::Finish::Completed,
                resident: 64,
                capacity: 4096,
                request: raw(r#"{"rendered":"r"}"#),
                measurement: raw("{}"),
                scale: None,
                difference: None,
            });
            let _ = sock_send(
                far.as_raw_fd(),
                &serde_json::to_vec(&answer).unwrap(),
                MsgFlags::empty(),
            );
        }
    })
}

/// **The leave's deadline is the floor's bound for the agent**: 120 seconds
/// longer with shell-con granted.
#[test]
fn the_leaves_shared_deadline_grows_with_the_grant() {
    let anchor = std::time::Instant::now();
    for (files, seconds) in [(false, 150), (true, 270)] {
        assert_eq!(
            shared_deadline(anchor, files),
            Some(anchor + std::time::Duration::from_secs(seconds))
        );
    }
}

/// A dialer's frame of the gate's own.
fn dialers_frame() -> OrganEnvelope {
    OrganEnvelope {
        exchange: ExchangeId {
            opener: Opener::Gate,
            ordinal: 9,
        },
        position: Position::Open,
        payload: weaver_types::Payload::Frame(weaver_types::TurnFrame::carry(b"{}")),
    }
}

/// The answer of a call that is no longer open.
fn late_answer() -> OrganEnvelope {
    OrganEnvelope {
        position: Position::Close,
        payload: weaver_types::Payload::ToolAnswer(weaver_types::ToolOutcome::Killed {
            partial: None,
            by: weaver_types::KillCause::Unload,
        }),
        ..late_list()
    }
}

/// The `files` line's message of a call that is no longer open.
fn late_list() -> OrganEnvelope {
    OrganEnvelope {
        exchange: ExchangeId {
            opener: Opener::Coordinator,
            ordinal: 77,
        },
        position: Position::Continue,
        payload: weaver_types::Payload::ToolFiles("{}".into()),
    }
}

/// **A list that arrives past its call is read past**, at rest and through the
/// leave's drain and lower (`weaver-coordinator-gate-contract` section 2).
/// Perturbations: take it for a frame nothing else opens at rest; take it for
/// a malformed answer at the lower.
#[test]
fn a_list_past_its_call_is_read_past() {
    let mut fixture = fixture(&[Reply::Saved]);
    let (gate_near, gate_far) = OrganChannel::pair().expect("gate pair");
    let gate = fixture.run().gate.as_mut().unwrap();
    let kept = std::mem::replace(&mut gate.channel, gate_near);
    let gate_far = gate_far.into_channel();
    gate_far.send(&late_list()).expect("sent");
    assert!(fixture.harness.serve_gate_wake(&mut None).is_ok());
    fixture.run().gate.as_mut().unwrap().channel = kept;
    let left = fixture.leave(false);
    assert!(
        matches!(
            left,
            weaver_types::Payload::Answer(LifecycleAnswer::Left { forced: false, .. })
        ),
        "{left:?}"
    );
}
