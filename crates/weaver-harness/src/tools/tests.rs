use super::*;

/// **The tools of a run whose shell's grant stands or not**, for a test that
/// reads nothing of the shell's grant but its presence.
pub(crate) trait GrantedFor {
    fn of(shell: bool, runner: Option<&weaver_types::RunnerGrant>) -> GrantedTools;
}

impl GrantedFor for GrantedTools {
    fn of(shell: bool, runner: Option<&weaver_types::RunnerGrant>) -> GrantedTools {
        let grant = shell.then(|| weaver_types::ShellGrant {
            binary: "/nonexistent/busybox".into(),
            commands: "/nonexistent/commands".into(),
            answer_bytes: weaver_types::TOOL_ANSWER_BYTES.0,
        });
        GrantedTools::granted_by(grant.as_ref(), runner)
    }
}

/// **The words set before an outcome's text take at most the floor's
/// `TOOL_ANSWER_LEAD`**, spelled as the answer is counted
/// (`weaver-harness-Spec` section 6): for every outcome and cause that
/// carries the gate's text, whether or not the gate sends that pair, and the
/// longest takes all of them. A result gains none.
///
/// Perturbation: lengthen any of the words, and a row passes the number;
/// raise the number alone, and no row reaches it.
#[test]
fn the_words_before_an_answer_take_what_the_gate_leaves_them() {
    let text = "the gate's text";
    let lead = |outcome: &ToolOutcome| {
        let content = outcome_content(outcome);
        let before = content.strip_suffix(text).expect("the text ends it");
        serde_json::to_string(before).expect("a string").len() - 2
    };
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
    ] {
        leads.push(lead(&ToolOutcome::Killed {
            partial: Some(text.into()),
            by,
        }));
        // With no partial there is no gate's text: the whole is this crate's.
        let alone = outcome_content(&ToolOutcome::Killed { partial: None, by });
        assert!(
            alone.len() < usize::try_from(weaver_types::TOOL_ANSWER_BYTES.1).unwrap(),
            "{alone}"
        );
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
