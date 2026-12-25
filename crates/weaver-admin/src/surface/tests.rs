use super::*;

#[test]
fn foundation_plan_command_has_one_agent_and_keeps_the_legacy_parser_selected() {
    let args = ["plan-update".to_owned(), "alpha".to_owned()];
    assert_eq!(
        parse_arguments(args.clone()),
        Err(LifecycleRefusal::Malformed)
    );
    let request = parse_foundation_arguments(args).unwrap();
    assert_eq!(request, Request::PlanUpdate(AgentName("alpha".into())));
    assert_eq!(request.agent(), &AgentName("alpha".into()));
    for args in [
        vec!["plan-update"],
        vec!["plan-update", "alpha", "file.json"],
        vec!["plan-update", "alpha", "-"],
        vec!["plan-update", "alpha", "--stdin"],
    ] {
        assert_eq!(
            parse_foundation_arguments(args.into_iter().map(str::to_owned)),
            Err(LifecycleRefusal::Malformed)
        );
    }
    assert!(FOUNDATION_HELP.contains("plan-update <agent>"));
    assert!(FOUNDATION_HELP.contains("plan-update.json"));
    assert!(FOUNDATION_HELP.contains("stdin"));
}

#[test]
fn plan_outcomes_use_the_existing_single_answer_rendering() {
    use weaver_types::state_flow as s;
    let answer = LifecycleAnswer::PlanUpdated {
        plan: s::PlanRef {
            plan_id: s::PlanId {
                seed_id: "seed".into(),
                local_id: 1.into(),
            },
            revision: 2.into(),
        },
        source: s::SourcePosition {
            block_id: s::SourceBlockId {
                run: "run".into(),
                sequence: 17.into(),
                block: 0.into(),
            },
            turn: None,
        },
    };
    assert_eq!(
        serde_json::from_str::<LifecycleAnswer>(&render_answer(&answer)).unwrap(),
        answer
    );
    let refusal = LifecycleRefusal::PlanUpdateRefused {
        case: s::PlanUpdateCase::ReadRefused,
        detail: "exact member detail".into(),
        rejected_blocks: vec![],
        read_code: Some(s::ReadRefusalCode::ResultUnavailable),
    };
    assert_eq!(
        serde_json::from_str::<LifecycleRefusal>(&render_refusal(&refusal)).unwrap(),
        refusal
    );
}

/// **The answer and the exit status agree.** Zero exits an answer and a
/// non-zero status exits a refusal, so a shell reads the status and a tool
/// reads the object and the two never disagree.
///
/// The rendering carries the floor's tag, which is the discriminant: the
/// case sets are disjoint, so a reader keys on the tag and needs no
/// wrapper.
///
/// Perturbation: exit zero on the refusal branch of `main` and a refusal
/// reads as success to every shell. The pairing below is what that
/// contradicts.
#[test]
fn the_answer_and_the_exit_status_agree() {
    let answer = render_answer(&LifecycleAnswer::Validated { tool_text: None });
    assert!(
        answer.contains("\"kind\":\"validated\""),
        "the answer renders with the floor's tag, got {answer}"
    );
    let refusal = render_refusal(&LifecycleRefusal::NoResidency);
    assert!(
        refusal.contains("\"kind\":\"no_residency\""),
        "the refusal renders with the floor's tag, got {refusal}"
    );
    // The two tag spaces are disjoint, which is what lets one status
    // discriminate them.
    assert_ne!(answer, refusal);
    assert_eq!(EXIT_REFUSED, 1, "a refusal exits non-zero");
}

/// One verb per invocation, the agent as the one further argument where
/// the verb takes one. Nothing is guessed at.
#[test]
fn the_verb_and_its_agent_arrive_as_arguments() {
    let parsed = parse_arguments(["load".to_string(), "alpha".to_string()]);
    assert_eq!(parsed, Ok(Request::Load(AgentName("alpha".into()))));
    // The three verbs of A3.2, each one fixed command line.
    for (verb, request) in [
        ("save-point", Request::SavePoint(AgentName("alpha".into()))),
        ("restore", Request::Restore(AgentName("alpha".into()))),
        (
            "force-unload",
            Request::ForceUnload(AgentName("alpha".into())),
        ),
        // The loop's two lines, of the Python loop's act.
        (
            "install-loop",
            Request::InstallLoop(AgentName("alpha".into())),
        ),
        ("read-loop", Request::ReadLoop(AgentName("alpha".into()))),
        // The prompt act's verb and two reads, of act 5.
        ("seed", Request::Seed(AgentName("alpha".into()))),
        (
            "read-prompt",
            Request::ReadPrompt(AgentName("alpha".into())),
        ),
        (
            "list-save-points",
            Request::ListSavePoints(AgentName("alpha".into())),
        ),
        // Gate-con's two lines, of the gate-con act.
        ("gate-request", Request::GateKey(AgentName("alpha".into()))),
        ("gate-adopt", Request::GateAdopt(AgentName("alpha".into()))),
    ] {
        assert_eq!(
            parse_arguments([verb.to_string(), "alpha".to_string()]),
            Ok(request)
        );
        assert_eq!(
            parse_arguments([verb.to_string(), "alpha".to_string(), "x".to_string()]),
            Err(LifecycleRefusal::Malformed),
            "{verb} takes no argument"
        );
    }

    for bad in [
        vec![],
        vec!["load".to_string()],
        vec!["load".to_string(), "a".to_string(), "b".to_string()],
        vec!["list".to_string()],
        vec!["list".to_string(), "alpha".to_string()],
        vec!["enter".to_string(), "alpha".to_string()],
        vec!["".to_string()],
    ] {
        assert_eq!(
            parse_arguments(bad.clone()),
            Err(LifecycleRefusal::Malformed),
            "a malformed invocation refuses rather than guessing: {bad:?}"
        );
    }
}

/// **The root check refuses before any verb touches anything.** The suite
/// runs as an ordinary uid, so this asserts the predicate reads the real
/// uid rather than asserting an outcome the environment fixes.
///
/// Perturbation: remove the `running_as_root` guard from `run` and a
/// non-root invocation proceeds to the verb. The binary test in
/// `tests/invocation.rs` is the half that watches that, because it can run
/// the binary and read its status.
#[test]
fn the_root_check_reads_the_real_uid() {
    let expected = nix::unistd::getuid().as_raw() == 0;
    assert_eq!(
        running_as_root(),
        expected,
        "the check reads the invocation's own uid"
    );
}

/// **Each verb's name is the word the command line reads**, so an act's
/// record carries the verb the grant names (`weaver-admin-Spec` section 8):
/// every word of the floor's verb set parses to a request whose `verb` is
/// that word. Perturbation: name `GateKey` by its variant and the
/// `gate-request` case fails.
#[test]
fn every_verb_is_named_by_its_command_word() {
    for word in weaver_types::admin_act::ADMIN_VERBS {
        let request = parse_foundation_arguments([word.to_owned(), "alpha".to_owned()])
            .unwrap_or_else(|refused| panic!("{word} parses: {refused:?}"));
        assert_eq!(request.verb(), word);
    }
}
