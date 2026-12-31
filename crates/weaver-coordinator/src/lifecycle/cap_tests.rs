//! Test-only: the laid loop's decode cap (`weaver-coordinator-loop-contract`
//! section 2.2) over the real runner and board, from the enter that carries the
//! cap to the line the dialer reads and the turn's close.

use super::seated::{Entered, Seating, enter_over};
use super::stop::{cases, of, pid, run, say};
use super::*;

const ASKS_AGAIN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/loop-wires-asks-again.py"
);

fn entered(max_decodes: Option<u8>) -> Entered {
    enter_over(Seating {
        wires: Some(std::path::Path::new(ASKS_AGAIN)),
        max_decodes,
        ..Seating::default()
    })
}

/// **A loop that asks past its cap is told so, and its turn says why it
/// ended**: with its own text or its last decode the dialer reads that, and
/// with neither the line names the cap and the close reads `capped`. Exactly
/// the cap's decodes run, the last of them answered, and each turn has its cap
/// whole. Where the enter names no cap, it is 8.
///
/// Perturbations: read the cap from anywhere but the enter's loop, and the
/// counts fail; count across turns, and the second turn's fail.
#[test]
fn a_capped_loop_ends_its_turn_in_its_words_or_the_harness_does() {
    for (named, cap) in [(Some(1), 1usize), (Some(3), 3), (None, 8)] {
        let mut entered = entered(named);
        let words = say(&mut entered, 1, "in words");
        assert_eq!(words["kind"], "answered", "{words}");
        assert_eq!(words["text"], format!("stopped after {cap}"));
        let last = say(&mut entered, 2, "the last");
        assert_eq!(last["kind"], "answered", "{last}");
        let silent = say(&mut entered, 3, "no words");
        assert_eq!(silent["kind"], "stopped", "{silent}");
        let plural = if cap == 1 { "" } else { "s" };
        assert_eq!(
            silent["reason"],
            format!("the agent's loop reached its limit of {cap} decode{plural} in one turn")
        );
        let events = entered.events();
        assert!(cases(&events).is_empty(), "a capped turn is no fault");
        assert_eq!(of(&events, "message.assistant").len(), 3 * cap);
        let closes = of(&events, "turn.closed");
        assert_eq!(closes[1]["payload"]["reply"]["decode"], cap);
        assert_eq!(
            closes[2]["payload"],
            serde_json::json!({
                "close": "stopped",
                "reason": "capped",
                "exchange": {"opener": "gate", "ordinal": 3},
            })
        );
        let capped: Vec<_> = of(&events, "loop.ask")
            .into_iter()
            .filter(|e| e["payload"]["value"] == serde_json::json!({"capped": cap}))
            .collect();
        assert_eq!(capped.len(), 3, "one refused ask a turn, on the record");
    }
}

/// **A loop that never stops asking is ended by the bound of asks**, which its
/// own board meets first and refuses the pass by: its decodes are held to the
/// cap, the dialer reads the cap, and the loop stands for the next turn. **A
/// fresh copy is held to the same cap.** Perturbations: close the refusal as
/// the loop's, and the line fails; start the fresh copy on another cap, and
/// the second turn's count fails.
#[test]
fn a_loop_that_never_stops_asking_runs_its_cap_and_its_fresh_copy_too() {
    let mut entered = entered(Some(2));
    let old = pid(&mut entered);
    let answer = say(&mut entered, 1, "for good");
    assert_eq!(answer["kind"], "stopped", "{answer}");
    assert_eq!(
        answer["reason"],
        "the agent's loop reached its limit of 2 decodes in one turn"
    );
    let events = entered.events();
    assert!(cases(&events).is_empty(), "the relay met no break");
    assert_eq!(of(&events, "loop.ask").len(), 64);
    assert_eq!(of(&events, "message.assistant").len(), 2);
    assert_eq!(pid(&mut entered), old, "the loop stands");
    let arm = run(&mut entered).loop_arm.take().expect("a loop stands");
    arm.kill();
    assert_eq!(say(&mut entered, 2, "in words")["text"], "stopped after 2");
    assert_ne!(pid(&mut entered), old, "a fresh copy served it");
    assert_eq!(of(&entered.events(), "message.assistant").len(), 4);
}

/// **The cap is the composed loop's own**, found by its file and digest among
/// the enter's, and 8 where none is listed.
#[test]
fn the_cap_is_the_composed_loops_own() {
    let laid = |file: &str, sha256: &str, max_decodes| weaver_types::laid_loop::LaidLoop {
        name: "n".into(),
        file: file.into(),
        sha256: sha256.into(),
        max_decodes,
    };
    let wires = weaver_types::WiresElection {
        file: "/a.py".into(),
        sha256: "aa".into(),
    };
    let loops = [
        laid("/a.py", "bb", 5),
        laid("/b.py", "aa", 6),
        laid("/a.py", "aa", 7),
    ];
    assert_eq!(decode_cap(&loops, &wires), 7);
    assert_eq!(decode_cap(&loops[..2], &wires), 8);
}
