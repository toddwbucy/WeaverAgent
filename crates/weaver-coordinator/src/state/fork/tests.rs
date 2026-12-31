use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;

use nix::sys::socket::{ControlMessageOwned, MsgFlags, recvmsg};

use super::*;

fn seam() -> (StateSeam, UnixStream) {
    let (ours, theirs) = UnixStream::pair().unwrap();
    let mut seam = StateSeam::new(ours);
    seam.restored_answer_bound_ms = 5_000;
    (seam, theirs)
}

/// One read of the member's end, with the descriptor that came with it.
fn first(theirs: &UnixStream) -> (String, Option<OwnedFd>) {
    let mut bytes = vec![0u8; 65536];
    let mut space = nix::cmsg_space!([std::os::fd::RawFd; 1]);
    let mut slices = [std::io::IoSliceMut::new(&mut bytes)];
    let came = recvmsg::<()>(
        theirs.as_raw_fd(),
        &mut slices,
        Some(&mut space),
        MsgFlags::MSG_CMSG_CLOEXEC,
    )
    .unwrap();
    let mut brought = None;
    for message in came.cmsgs().unwrap() {
        if let ControlMessageOwned::ScmRights(fds) = message {
            assert_eq!(fds.len(), 1);
            // SAFETY: the kernel gave this process the descriptor just now.
            brought = Some(unsafe { OwnedFd::from_raw_fd(fds[0]) });
        }
    }
    let count = came.bytes;
    (String::from_utf8(bytes[..count].to_vec()).unwrap(), brought)
}

fn answer(mut theirs: &UnixStream, body: serde_json::Value) {
    writeln!(theirs, "{}", serde_json::json!({ "answer": body })).unwrap();
}

/// **The `fork` ask is the contract's line**, the save point's descriptor
/// crosses with it in both forms, and the announced lines follow it, more of
/// them than the channel holds at once.
///
/// Perturbations: send no descriptor; send the count beside `member`; answer
/// before the last line is sent.
#[test]
fn the_fork_ask_crosses_as_the_contract_spells_it() {
    let digest = "a".repeat(64);
    let file = std::fs::File::open("/dev/null").unwrap();
    let forked = serde_json::json!({
        "fork": {"forked": {"run": "r-1", "sequence": 118, "changes": 96}},
    });
    let stands = ForkAnswer::Forked(weaver_trace::LandedChanges {
        run: "r-1".into(),
        count: 96,
        sequence: 118,
    });
    let ask = |lines| ForkAsk {
        run: "r-2-play-on",
        session: "s-a1",
        cut: ("r-1", 12),
        save_point: Some((digest.as_str(), file.as_fd())),
        lines,
    };

    let (mut seam, theirs) = self::seam();
    let member = std::thread::spawn({
        let forked = forked.clone();
        move || {
            let came = first(&theirs);
            answer(&theirs, forked);
            came
        }
    });
    assert_eq!(seam.ask_fork(&ask(None)), Some(stands.clone()));
    let (line, brought) = member.join().unwrap();
    assert!(brought.is_some(), "the save point's descriptor");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&line).unwrap(),
        serde_json::json!({
            "ask": "fork", "run": "r-2-play-on", "session": "s-a1",
            "cut": {"run": "r-1", "turn": 12}, "save-point": digest, "from": "member",
        })
    );

    let one = format!("{{\"line\":\"{}\"}}\n", "x".repeat(1000));
    let lines = HandedLines {
        text: one.repeat(2000),
        count: 2000,
    };
    let (mut seam, theirs) = self::seam();
    let member = std::thread::spawn(move || {
        let (mut text, brought) = first(&theirs);
        let mut reader = BufReader::new(theirs.try_clone().unwrap());
        while text.matches('\n').count() < 2001 {
            assert!(reader.read_line(&mut text).unwrap() > 0);
        }
        answer(&theirs, forked);
        (text, brought)
    });
    assert_eq!(seam.ask_fork(&ask(Some(&lines))), Some(stands));
    let (text, brought) = member.join().unwrap();
    assert!(brought.is_some());
    let (opening, rest) = text.split_once('\n').unwrap();
    let opening: serde_json::Value = serde_json::from_str(opening).unwrap();
    assert_eq!(opening["from"], "lines");
    assert_eq!(opening["count"], 2000);
    assert_eq!(rest, lines.text);
    assert!(!seam.dead());
}

/// **A refusal is an answer, and a miss retires the seam**: another run's
/// `ended`, a line that is no answer to the ask, or silence.
///
/// Perturbations: take any `ended`; retire on a refusal; leave a missed ask's
/// seam alive.
#[test]
fn a_missed_answer_of_a_fork_retires_the_seam() {
    let ask = || ForkAsk {
        run: "r-2",
        session: "s",
        cut: ("r-1", 1),
        save_point: None,
        lines: None,
    };
    let (mut seam, theirs) = self::seam();
    answer(&theirs, serde_json::json!({"fork": {"refused": "cut"}}));
    assert_eq!(
        seam.ask_fork(&ask()),
        Some(ForkAnswer::Refused("cut".into()))
    );
    assert!(!seam.dead());
    answer(&theirs, serde_json::json!({"end_fork": {"ended": "r-2"}}));
    assert!(seam.ask_end_fork("r-2"));
    assert!(!seam.dead());
    answer(&theirs, serde_json::json!({"end_fork": {"ended": "r-3"}}));
    assert!(!seam.ask_end_fork("r-2"));
    assert!(seam.dead());

    for wrong in [
        serde_json::json!({"end_fork": {"ended": "r-2"}}),
        serde_json::json!({"fork": {"forked": {"run": "r-1", "sequence": 1}}}),
        serde_json::json!({"fork": {}}),
    ] {
        let (mut seam, theirs) = self::seam();
        answer(&theirs, wrong.clone());
        assert_eq!(seam.ask_fork(&ask()), None, "{wrong}");
        assert!(seam.dead());
    }
    let (mut seam, _silent) = self::seam();
    seam.restored_answer_bound_ms = 50;
    assert_eq!(seam.ask_fork(&ask()), None);
    assert!(seam.dead());
}
