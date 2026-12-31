//! Test-only: each part's death says how it ended (`weaver-coordinator-Spec`
//! section 2.2), and a kill of the worker's own says nothing.

use super::*;
use crate::ending::tests::ended as child;
use crate::ending::{Kills, PLANTED};
use std::os::fd::AsFd;

/// The count's words, and the kernel's line looked for by the part's number.
fn is_memory(said: &serde_json::Value, numbered: bool) -> bool {
    let line = "oom_kill in /proc/vmstat of this machine: 1 at the load, 2 now. \
                The kernel's line: journalctl -k --grep 'Killed process";
    said.as_str()
        .and_then(|said| said.strip_prefix(line)?.strip_suffix('\''))
        .is_some_and(|pid| match pid.trim().parse::<u32>() {
            Ok(_) => numbered,
            Err(_) => pid.is_empty() && !numbered,
        })
}

/// The kernel's count, risen since the load, for this test's thread.
fn memory_ran_short(name: &str) -> crate::scratch::Scratch {
    let folder = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-short-{name}-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&folder.0);
    std::fs::create_dir_all(&folder.0).unwrap();
    let count = folder.0.join("vmstat");
    std::fs::write(&count, "oom_kill 1\n").unwrap();
    let kills = Kills::from(None, &count).expect("the count reads");
    std::fs::write(&count, "oom_kill 2\n").unwrap();
    PLANTED.with(|planted| *planted.borrow_mut() = Some(kills));
    folder
}

/// **The far end closed, and seen closed**: a child that another test forks at
/// this moment holds a copy of it until its exec.
fn close(far: impl Sized, near: std::os::fd::BorrowedFd<'_>) {
    drop(far);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !hung_up(near) {
        assert!(std::time::Instant::now() < until, "the end never closed");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// A gate whose process was killed, its end closed.
fn killed_gate() -> GateChannel {
    let (channel, far) = OrganChannel::pair().expect("pair");
    close(far, channel.as_fd());
    GateChannel {
        channel,
        pid: child("kill -9 $$"),
        last_word: crate::spawn::LastWord::quiet(),
        granted: crate::tools::GrantedTools::of(true, None),
    }
}

/// The run's SPU as one whose process was killed.
fn kill_spu(run: &mut Run) {
    end_spu(run, "kill -9 $$");
}

/// The run's SPU as one whose process ended by `script`.
fn end_spu(run: &mut Run, script: &str) {
    let (lifecycle, far) = OrganChannel::pair().expect("pair");
    close(far, lifecycle.as_fd());
    let (decode, far) = DecodeChannel::pair().expect("decode pair");
    close(far, decode.as_fd());
    let spu = run.spu.as_mut().expect("the arm");
    (spu.lifecycle, spu.decode, spu.pid) = (lifecycle, decode, child(script));
}

/// Every fault's account on the record.
fn accounts(run: &mut Run, sink: &crate::scratch::Scratch) -> Vec<serde_json::Value> {
    run.recorder.drain().expect("the record drains");
    crate::scratch::read_sink(&sink.0)
        .expect("the sink reads back")
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("an event"))
        .filter(|event| event["kind"] == "fault")
        .map(|event| event["payload"]["account"].clone())
        .collect()
}

fn says_both(account: &serde_json::Value, organ: &str) {
    assert_eq!(account["organ"], organ, "{account}");
    assert_eq!(account["signal"], "SIGKILL", "{account}");
    assert!(is_memory(&account["memory"], true), "{account}");
}

/// **At rest**, the gate's and the SPU's. Perturbation: leave the look out of
/// the account, and both are silent.
#[test]
fn a_death_at_rest_says_how_it_ended() {
    let _short = memory_ran_short("rest");
    let (mut run, _spare, sink) = entered_run(None);
    run.gate = Some(killed_gate());
    kill_spu(&mut run);
    let (mut harness, _dir) = harness_entered(run);
    harness.organ_died(OrganDeath::Gate).expect("serves on");
    harness.organ_died(OrganDeath::Spu).expect("serves on");
    let ChannelState::Entered(run) = &mut harness.state else {
        panic!("the run stands");
    };
    let said = accounts(run, &sink);
    assert_eq!(said.len(), 2, "{said:?}");
    says_both(&said[0], "gate");
    says_both(&said[1], "spu");
}

/// **In a turn and in the release**, and in an unwind under the organ's name.
/// Perturbations: leave the look out of any one of them; name in the unwind
/// those alone that a signal ended.
#[test]
fn a_death_in_a_turn_a_release_and_an_unwind_says_how_it_ended() {
    let _short = memory_ran_short("turn");
    let (mut run, _spare, sink) = entered_run(Some("t-1"));
    run.gate = Some(killed_gate());
    kill_spu(&mut run);
    close_turn_on_death(&mut run, crate::tools_cgroup::Context::Leave).expect("the record holds");
    let said = accounts(&mut run, &sink);
    assert_eq!(said.len(), 2, "{said:?}");
    for account in &said {
        says_both(account, account["organ"].as_str().expect("a name"));
    }

    let (mut run, _spare, sink) = entered_run(None);
    kill_spu(&mut run);
    release_spu(&mut run, true, None);
    let said = accounts(&mut run, &sink);
    assert_eq!(said.len(), 1, "{said:?}");
    says_both(&said[0], "spu");

    for by_signal in [true, false] {
        let (mut run, _spare, sink) = entered_run(None);
        if by_signal {
            kill_spu(&mut run);
        } else {
            end_spu(&mut run, "exit 3");
        }
        let (mut harness, _dir) = harness_entered(run);
        harness.unwind_if_entered(
            weaver_types::FaultCase::OrganDeathObserved,
            &ChannelFault::Closed,
        );
        drop(harness);
        let record = crate::scratch::read_sink(&sink.0).expect("the sink reads back");
        let unwound = record
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("an event"))
            .find(|event| event["payload"]["account"]["service-ended"].is_string())
            .expect("the unwind's fault");
        let ended = &unwound["payload"]["account"]["ended"]["spu"];
        if by_signal {
            assert_eq!(ended["signal"], "SIGKILL", "{ended}");
            assert!(is_memory(&ended["memory"], true), "{ended}");
        } else {
            assert_eq!(ended["exit_status"], 3, "{ended}");
        }
    }
}

/// **The gate's in a leave and at the lower**, which share one account.
#[test]
fn a_gate_lost_in_a_leave_says_how_it_ended() {
    let _short = memory_ran_short("leave");
    let (mut run, _spare, sink) = entered_run(None);
    author_gate_death(
        &mut run,
        child("kill -9 $$"),
        None,
        "its channel was lost during the leave",
        None,
    );
    says_both(&accounts(&mut run, &sink)[0], "gate");
}

/// **A kill of the worker's own never reads as a lack of memory**, though the
/// machine ran short since the load: a classifier that hangs is killed at its
/// bound, and an SPU that answers no release is killed at the leave's. One that
/// was killed before is told. Perturbation: ask after the kill, and the first
/// account names the worker's own signal and the memory.
#[test]
fn a_kill_of_the_workers_own_is_no_lack_of_memory() {
    let _short = memory_ran_short("own");
    for (script, own) in [("exec sleep 60", true), ("kill -9 $$", false)] {
        let (mut run, _spare, sink) = entered_run(None);
        let (channel, far) = crate::channel::ClassifyChannel::pair().expect("a pair");
        let far = if own {
            Some(far)
        } else {
            close(far, channel.as_fd());
            None
        };
        let arm = ClassifyArm {
            channel,
            pid: child(script),
            last_word: crate::spawn::LastWord::quiet(),
        };
        let bound = std::time::Duration::from_millis(100);
        assert!(!classifier_stands(&mut run, arm, None, bound));
        drop(far);
        let said = accounts(&mut run, &sink);
        if own {
            assert_eq!(
                said,
                [serde_json::json!({"organ": "classify", "death": "not ready in its time"})]
            );
        } else {
            says_both(&said[0], "classify");
        }
    }

    let (mut run, _spare, sink) = entered_run(None);
    let (lifecycle, _held) = OrganChannel::pair().expect("pair");
    let spu = run.spu.as_mut().expect("the arm");
    (spu.lifecycle, spu.pid) = (lifecycle, child("exec sleep 60"));
    let pid = spu.pid;
    let soon = std::time::Instant::now() + std::time::Duration::from_millis(200);
    let _ = leave_after(&mut run, None, true, None, None, Some(soon));
    assert!(
        nix::sys::signal::kill(pid, None).is_err(),
        "the leave killed it"
    );
    let record = crate::scratch::read_sink(&sink.0).expect("the sink reads back");
    assert!(!record.contains("memory"), "{record}");
    assert!(!record.contains("SIGKILL"), "{record}");
}

/// **The state member's lost seam says the memory and no signal**, being no
/// child of the worker, and one lost to a late answer says neither. A classify
/// leg is told the same way. Perturbation: say it whatever the member's end
/// is, and the late one reads as a kill.
#[test]
fn a_lost_seam_says_the_memory_only_where_the_member_is_gone() {
    let _short = memory_ran_short("seam");
    for gone in [true, false] {
        let (mut run, _spare, sink) = entered_run(None);
        let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
        near.set_nonblocking(true).expect("nonblocking");
        run.state = Some(crate::state::StateSeam::new(near));
        if gone {
            drop(far);
            let seam = run.state.as_ref().expect("the seam");
            while !seam.hung_up() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        } else {
            use std::io::Write;
            (&far).write_all(b"no answer\n").expect("sends");
            std::mem::forget(far);
        }
        assert!(run.state.as_mut().expect("seam").ask_recall(None).is_none());
        report_state_lost(&mut run, |_| true);
        let mut said = accounts(&mut run, &sink);
        let memory = said[0].as_object_mut().unwrap().remove("memory");
        assert_eq!(memory.is_some_and(|said| is_memory(&said, false)), gone);
        let wanted = serde_json::json!({"organ": "state", "lost": "seam", "first_missing": null});
        assert_eq!(said, [wanted], "gone: {gone}");
    }

    let (channel, far) = crate::channel::ClassifyChannel::pair().expect("a pair");
    channel.process.set(Some(child("kill -9 $$")));
    let silent = crate::engine::lost_leg(&channel);
    assert_eq!(
        silent,
        serde_json::json!({"organ": "coordinator", "leg": "classify"})
    );
    close(far, channel.as_fd());
    let lost = crate::engine::lost_leg(&channel);
    assert_eq!(lost["signal"], "SIGKILL");
    assert!(is_memory(&lost["memory"], true), "{lost}");
}
