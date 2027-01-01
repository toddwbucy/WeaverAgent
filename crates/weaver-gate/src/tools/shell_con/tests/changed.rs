//! The `files` line: what a call of shell-con's changed, read before the
//! answer and handed on unread (contract sections 3 and 5).

use super::*;

/// A `files` line of the call's, holding `note`.
fn files_of(id: &str, note: &str) -> String {
    format!("{{\"files\":{{\"id\":\"{id}\", \"note\":\"{note}\"}}}}")
}

fn result_line() -> String {
    format!("{{\"result\":{{\"id\":\"{ID}\"}}}}")
}

/// One call against a shell-con that sends exactly `lines`, a newline after
/// each.
fn call_of(bench: &Bench, lines: &[String]) -> ExecutionAnswer {
    let _seen = stand_in_as_sent(bench.listen(), false, Some(lines.join("\n")));
    bench
        .call_with(&execution(RUN_PYTHON_TOOL, code("1"), 1000), |_| {})
        .expect("answered")
}

/// **The object is handed on as its own text, before the answer**: a message
/// of the open execution at `continue`, then the close. Perturbations: drop
/// the line at the gate; send it after the close; write the object again, and
/// its space is gone.
#[test]
fn the_files_line_goes_before_the_answer_as_its_own_text() {
    let bench = Bench::both();
    let line = files_of(ID, "a\\tb");
    let answer = call_of(&bench, &[line.clone(), result_line()]);
    assert!(!bench.killed());
    let object = line["{\"files\":".len()..line.len() - 1].to_string();
    let (gate, harness) = super::super::super::tests::pair();
    super::super::super::send_answer(
        &gate,
        &exchange(),
        answer,
        &std::collections::BTreeSet::new(),
    )
    .expect("sent");
    let first = harness.recv().expect("the list");
    assert_eq!(first.exchange, exchange());
    assert_eq!(first.position, Position::Continue);
    assert_eq!(first.payload, Payload::ToolFiles(object));
    let second = harness.recv().expect("the answer");
    assert_eq!(second.position, Position::Close);
    assert!(matches!(second.payload, Payload::ToolAnswer(_)));
}

/// **A `result` and a `killed` owe the line, no other answer has one, and one
/// call has one** (contract section 3). A line of another id, a repeated key,
/// or no answer after it is out of shape too. Perturbations: take the answer
/// with none; hand on a refusal's; keep the last of two; skip the id.
#[test]
fn a_files_line_out_of_its_place_is_the_loss() {
    let refused = format!("{{\"refused\":{{\"id\":\"{ID}\",\"word\":\"busy\"}}}}");
    let errored = format!("{{\"errored\":{{\"id\":\"{ID}\",\"word\":\"start_failed\"}}}}");
    let killed = format!("{{\"killed\":{{\"id\":\"{ID}\",\"by\":\"clock\"}}}}");
    let good = files_of(ID, "x");
    let repeated = format!("{{\"files\":{{\"id\":\"{ID}\",\"id\":\"{ID}\"}}}}");
    for (case, lines) in [
        ("a result without it", vec![result_line()]),
        ("a killed without it", vec![killed]),
        ("before a refusal", vec![good.clone(), refused]),
        ("before an error", vec![good.clone(), errored]),
        ("twice", vec![good.clone(), good.clone(), result_line()]),
        (
            "another id",
            vec![files_of("00000000000000ff", "x"), result_line()],
        ),
        ("no id", vec!["{\"files\":{}}".to_string(), result_line()]),
        ("a key twice", vec![repeated, result_line()]),
        ("no answer after it", vec![good.clone()]),
    ] {
        let bench = Bench::both();
        let answer = call_of(&bench, &lines);
        assert_lost(&bench, &answer.outcome, case);
        assert!(answer.files.is_none(), "{case}: a loss carries no list");
    }
}

/// **The line has its own bound, 60,000 bytes as the message carries it**,
/// whatever `tool-answer-bytes` is, and one byte more is the loss. Its line
/// past the answer bound is read all the same. Perturbations: read it to the
/// answer bound; judge it against the answer's room; judge its raw bytes.
#[test]
fn a_files_line_has_its_own_bound() {
    let room = FILES_LINE_BOUND as usize - 2;
    // A quote in the note costs four bytes of the message.
    let empty = fit::rendered(&format!("{{\"id\":\"{ID}\", \"note\":\"\"}}"));
    let left = room - empty;
    let note = format!("{}{}", "\\\"".repeat(left / 4), "n".repeat(left % 4));
    for over in [0usize, 1] {
        let mut bench = Bench::both();
        bench.grant.answer_bytes = 1_024;
        let note = format!("{note}{}", "n".repeat(over));
        let line = files_of(ID, &note);
        assert!(line.len() as u64 > answer_bound(1_024));
        let answer = call_of(&bench, &[line, result_line()]);
        if over == 0 {
            let files = answer.files.clone().expect("the list is carried");
            assert_eq!(fit::rendered(&files), room);
            assert!(!bench.killed());
            let (gate, harness) = super::super::super::tests::pair();
            super::super::super::send_answer(
                &gate,
                &exchange(),
                answer,
                &std::collections::BTreeSet::new(),
            )
            .expect("the greatest line sends");
            assert!(matches!(
                harness.recv().expect("the list").payload,
                Payload::ToolFiles(_)
            ));
        } else {
            assert_lost(&bench, &answer.outcome, "a files line past its bound");
        }
    }
    // The answer after it is held to the answer bound as before.
    let bench = Bench::both();
    let long = format!("{}{}", result_line(), " ".repeat(20_000));
    let answer = call_of(&bench, &[files_of(ID, "x"), long]);
    assert_lost(&bench, &answer.outcome, "an answer past the answer bound");
    // One with no line before it too, though it was read as if it might be
    // one.
    let bench = Bench::both();
    let refused = format!(
        "{{\"refused\":{{\"id\":\"{ID}\",\"word\":\"busy\"}}}}{}",
        " ".repeat(20_000)
    );
    let answer = call_of(&bench, &[refused]);
    assert_lost(
        &bench,
        &answer.outcome,
        "a first line past the answer bound",
    );
}

/// **A call is answered within its clock and 40 seconds**: the gate waits 29
/// past the clock, a loss's kill takes at most 10, and a second is left to
/// answer it. A save and a lay wait 20, comparing nothing. Perturbations: leave a call's deadline at the
/// containment bound; give a save the call's wait.
#[test]
fn the_waits_past_the_clock() {
    assert_eq!((ANSWER_WAIT.as_secs(), CALL_BOUND.as_secs()), (29, 40));
    // A second is left between the kill's end and the deadline, in which the
    // loss is answered and not cut off (#878).
    assert!(CALL_BOUND >= ANSWER_WAIT + LOSS_BOUND + Duration::from_secs(1));
    let bench = Bench::both();
    let grant = grant(&bench.socket, &[RUN_PYTHON_TOOL]);
    let dial = Dial::of(&grant, &bench.cgroup);
    assert_eq!(
        (dial.answer_wait.as_secs(), dial.files_wait.as_secs()),
        (29, 20)
    );
    let before = Instant::now();
    let answer = call_of(&bench, &[files_of(ID, "x"), result_line()]);
    let deadline = answer.containment_deadline.expect("a deadline");
    assert!(deadline >= before + Duration::from_millis(1000) + CALL_BOUND);
    assert!(deadline <= Instant::now() + Duration::from_millis(1000) + CALL_BOUND);
}
