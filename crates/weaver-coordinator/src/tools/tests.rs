use super::*;

/// **The tools of a run whose shell's grant stands or not**, for a test that
/// reads nothing of the shell's grant but its presence.
pub(crate) trait GrantedFor {
    /// In turns of the most tool time a declaration may name, so each tool's
    /// own clock stands.
    fn of(shell: bool, shell_con: Option<&weaver_types::ShellConGrant>) -> GrantedTools {
        Self::in_turns_of(shell, shell_con, weaver_types::TURN_TOOL_SECONDS.2)
    }

    /// In turns of `seconds` of tool time.
    fn in_turns_of(
        shell: bool,
        shell_con: Option<&weaver_types::ShellConGrant>,
        seconds: u64,
    ) -> GrantedTools;
}

impl GrantedFor for GrantedTools {
    fn in_turns_of(
        shell: bool,
        shell_con: Option<&weaver_types::ShellConGrant>,
        seconds: u64,
    ) -> GrantedTools {
        let grant = shell.then(|| weaver_types::ShellGrant {
            binary: "/nonexistent/busybox".into(),
            commands: "/nonexistent/commands".into(),
            answer_bytes: weaver_types::TOOL_ANSWER_BYTES.0,
        });
        GrantedTools::granted_by(grant.as_ref(), shell_con, seconds)
    }
}

/// **A call is sent on the lesser of its own clock and the turn's remainder**
/// (`weaver-coordinator-Spec` section 6), whole milliseconds rounded down, and on
/// none with less than a second left, at both ends of the range a declaration
/// has. The refusal names the turn's seconds and is under the least answer
/// bound.
///
/// Perturbations: take the greater, and the first rows fail; round up, and
/// the row a microsecond into the turn reads 180000; refuse at a second, and
/// the rows at exactly one fail.
#[test]
fn a_call_is_sent_on_the_lesser_clock() {
    use std::time::Duration;
    let within = within_the_turn;
    for (turn, own, spent, sent) in [
        (180, 240_000, Duration::ZERO, (180_000, ClockOf::Turn)),
        (180, 30_000, Duration::ZERO, (30_000, ClockOf::Call)),
        (180, 180_000, Duration::ZERO, (180_000, ClockOf::Call)),
        (
            180,
            240_000,
            Duration::from_micros(1),
            (179_999, ClockOf::Turn),
        ),
        (
            180,
            30_000,
            Duration::from_secs(150),
            (30_000, ClockOf::Call),
        ),
        (
            180,
            30_000,
            Duration::from_millis(150_001),
            (29_999, ClockOf::Turn),
        ),
        (
            180,
            30_000,
            Duration::from_secs(179),
            (1_000, ClockOf::Turn),
        ),
        (1, 1_000, Duration::ZERO, (1_000, ClockOf::Call)),
        (3_600, 3_600_000, Duration::ZERO, (3_600_000, ClockOf::Call)),
    ] {
        assert_eq!(within(turn, own, spent), Ok(sent), "{turn} {own} {spent:?}");
    }
    for (turn, spent) in [
        (180, Duration::from_micros(179_000_001)),
        (180, Duration::from_secs(180)),
        (180, Duration::from_secs(211)),
        (1, Duration::from_millis(1)),
        (3_600, Duration::from_secs(3_600)),
    ] {
        let refused = within(turn, 30_000, spent).expect_err("no time is left");
        assert!(refused.contains(&format!("may take {turn} seconds together")));
        assert!(refused.contains("nothing ran"), "{refused}");
        assert!(refused.len() < 512, "{refused}");
    }
}

/// **The refusal for the turn's time keeps to the least answer bound**
/// (`weaver-coordinator-Spec` section 6, the operator's approval of 2026-12-25),
/// counted as the JSON string the model is given it in, the lead words
/// included, at both ends of `turn-tool-seconds`'s range: no gate cuts it, so
/// its words must fit.
///
/// Perturbation: write the refusal in more words than the number holds, and
/// both rows fail.
#[test]
fn the_refusal_for_the_turns_time_keeps_to_the_least_answer_bound() {
    let (_, low, high) = weaver_types::TURN_TOOL_SECONDS;
    for seconds in [low, high] {
        let reason = within_the_turn(seconds, 30_000, std::time::Duration::from_secs(seconds))
            .expect_err("the turn's time is used up");
        let content = outcome_content(&ToolOutcome::Refused { reason }, ClockOf::Call);
        assert!(
            content.contains(&format!("may take {seconds} seconds")),
            "{content}"
        );
        let counted = serde_json::to_string(&content).expect("a string").len();
        assert!(
            counted <= usize::try_from(weaver_types::TOOL_ANSWER_BYTES.1).unwrap(),
            "{counted}: {content}"
        );
    }
}

/// **A kill for memory tells the model what happened and what to do about
/// it**, with the partial output and without, on either clock: the clock is no
/// part of it.
///
/// Perturbation: word `memory` as the clock is worded, and the model reads
/// that time ran out.
#[test]
fn a_kill_for_memory_says_memory_and_to_use_less() {
    let lead = "the command ran out of memory and was killed; use less memory";
    let by = weaver_types::KillCause::Memory;
    for clock in [ClockOf::Call, ClockOf::Turn] {
        let partial = Some("out".to_string());
        assert_eq!(
            outcome_content(&ToolOutcome::Killed { partial, by }, clock),
            format!("{lead}. Partial output before the kill:\nout")
        );
        assert_eq!(
            outcome_content(&ToolOutcome::Killed { partial: None, by }, clock),
            format!("{lead}, with no output before the kill")
        );
    }
}

/// **The words set before an outcome's text take at most the floor's
/// `TOOL_ANSWER_LEAD`**, spelled as the answer is counted
/// (`weaver-coordinator-Spec` section 6): for every outcome and cause that
/// carries the gate's text, whether or not the gate sends that pair, and the
/// longest takes all of them. A result gains none.
///
/// Perturbation: lengthen any of the words, and a row passes the number;
/// raise the number alone, and no row reaches it.
#[test]
fn the_words_before_an_answer_take_what_the_gate_leaves_them() {
    let text = "the gate's text";
    let words = |outcome: &ToolOutcome, clock| {
        let content = outcome_content(outcome, clock);
        let before = content.strip_suffix(text).expect("the text ends it");
        serde_json::to_string(before).expect("a string").len() - 2
    };
    // The longer of the two a clock's kill is worded in, every other outcome
    // reading alike under both.
    let lead =
        |outcome: &ToolOutcome| words(outcome, ClockOf::Call).max(words(outcome, ClockOf::Turn));
    let mut leads = vec![
        lead(&ToolOutcome::Refused {
            reason: text.into(),
        }),
        lead(&ToolOutcome::Errored {
            detail: text.into(),
        }),
    ];
    for by in [
        weaver_types::KillCause::Clock,
        weaver_types::KillCause::Cancel,
        weaver_types::KillCause::Unload,
        weaver_types::KillCause::FlowFailure,
        weaver_types::KillCause::Fault,
        weaver_types::KillCause::Memory,
    ] {
        leads.push(lead(&ToolOutcome::Killed {
            partial: Some(text.into()),
            by,
        }));
        // With no partial there is no gate's text: the whole is this crate's.
        for clock in [ClockOf::Call, ClockOf::Turn] {
            let alone = outcome_content(&ToolOutcome::Killed { partial: None, by }, clock);
            let spelled = serde_json::to_string(&alone).expect("a string").len();
            assert!(
                spelled <= usize::try_from(weaver_types::TOOL_ANSWER_BYTES.1).unwrap(),
                "{alone}"
            );
        }
    }
    assert_eq!(
        leads.iter().max(),
        Some(&weaver_types::TOOL_ANSWER_LEAD),
        "{leads:?}"
    );
    assert_eq!(
        lead(&ToolOutcome::Result {
            content: text.into()
        }),
        0
    );
}
