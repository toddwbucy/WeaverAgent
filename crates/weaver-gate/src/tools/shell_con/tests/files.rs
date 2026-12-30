//! The save and the lay of the agent's files, against the same stand-ins.

use super::*;
use weaver_types::{FilesOutcome, FilesWord};

const LIST: &str = "5555555555555555555555555555555555555555555555555555555555555555";

fn saved_line() -> String {
    format!(
        "{{\"saved\":{{\"id\":\"{ID}\",\"list\":\"{LIST}\",\"files\":2,\"bytes\":9,\"skipped\":1}}}}"
    )
}

fn errored_line(word: &str) -> String {
    format!("{{\"errored\":{{\"id\":\"{ID}\",\"word\":\"{word}\",\"detail\":\"why\"}}}}")
}

fn save(bench: &Bench) -> Result<Saved, Unanswered> {
    let (near, _far) = super::super::super::tests::pair();
    bench.dial().save(&near, &exchange())
}

fn lay_of(bench: &Bench, files: Option<&str>) -> Result<Result<(), LayRefused>, Unanswered> {
    let (near, _far) = super::super::super::tests::pair();
    bench.dial().lay(files, &near, &exchange())
}

/// **The two requests are the contract's lines**, `list` `null` for an empty
/// folder, and a saved list comes back with its counts. Perturbation: send
/// another `timeout_ms`, or leave `list` out.
#[test]
fn the_save_and_the_lay_send_their_lines_and_carry_their_answers() {
    let bench = Bench::both();
    let seen = stand_in(bench.listen(), false, Some(saved_line()));
    let saved = save(&bench).expect("answered");
    assert_eq!(
        saved.outcome,
        FilesOutcome::Saved {
            list: LIST.into(),
            files: 2,
            bytes: 9,
            skipped: 1
        }
    );
    assert!(!saved.ends_gate && !bench.killed());
    assert_eq!(
        seen.recv().expect("the stand-in reports"),
        [format!(
            "{{\"save\":{{\"id\":\"{ID}\",\"timeout_ms\":120000}}}}"
        )]
    );
    for (files, written) in [(Some(LIST), format!("\"{LIST}\"")), (None, "null".into())] {
        let bench = Bench::both();
        let laid = format!("{{\"laid\":{{\"id\":\"{ID}\",\"files\":2,\"bytes\":9}}}}");
        let seen = stand_in(bench.listen(), false, Some(laid));
        lay_of(&bench, files).expect("answered").expect("laid");
        assert_eq!(
            seen.recv().expect("the stand-in reports"),
            [format!(
                "{{\"lay\":{{\"id\":\"{ID}\",\"list\":{written},\"timeout_ms\":120000}}}}"
            )]
        );
    }
}

/// **A word the request may meet is carried and shell-con is kept**: three for
/// a save, six for a lay. Perturbation: take every `errored` as a loss.
#[test]
fn an_errored_the_request_may_meet_keeps_shell_con() {
    for (word, wanted) in [
        ("store_full", FilesWord::StoreFull),
        ("store_failed", FilesWord::StoreFailed),
        ("time_out", FilesWord::TimeOut),
    ] {
        let bench = Bench::both();
        let _seen = stand_in(bench.listen(), false, Some(errored_line(word)));
        let saved = save(&bench).expect("answered");
        assert_eq!(
            saved.outcome,
            FilesOutcome::Failed {
                word: wanted,
                detail: "why".into()
            }
        );
        assert!(!saved.ends_gate && !bench.killed(), "{word}");
    }
    for word in LAY_WORDS {
        let bench = Bench::both();
        let _seen = stand_in(bench.listen(), false, Some(errored_line(word)));
        let refused = lay_of(&bench, Some(LIST))
            .expect("answered")
            .expect_err("refused");
        assert_eq!(
            (refused.word.as_str(), refused.detail.as_str()),
            (word, "why")
        );
        assert!(!refused.ends_gate && !bench.killed(), "{word}");
    }
}

/// **Every other end of a save or a lay is the loss**: the cgroup killed,
/// `shell_con_lost`, and the gate ends. Perturbations: take an unknown word,
/// or a word the request cannot meet, as a failure of the request; answer
/// without the kill.
#[test]
fn a_save_or_a_lay_out_of_the_contract_is_the_loss() {
    let other_id = "{\"saved\":{\"id\":\"00000000000000ff\"}}".to_string();
    let no_list =
        format!("{{\"saved\":{{\"id\":\"{ID}\",\"files\":2,\"bytes\":9,\"skipped\":0}}}}");
    for (why, answer) in [
        ("closed", None),
        ("an unknown word", Some(errored_line("folder_gone"))),
        ("the gate's own word", Some(errored_line("shell_con_lost"))),
        ("another id", Some(other_id)),
        ("a member absent", Some(no_list)),
        (
            "a list that is no sha256",
            Some(saved_line().replace(LIST, "55")),
        ),
        (
            "a refusal",
            Some("{\"refused\":{\"id\":null,\"word\":\"busy\",\"detail\":\"\"}}".to_string()),
        ),
    ] {
        for lay in [false, true] {
            let bench = Bench::both();
            let _seen = stand_in(bench.listen(), false, answer.clone());
            if lay {
                let refused = lay_of(&bench, None).expect("answered").expect_err(why);
                assert_eq!(refused.word, "shell_con_lost", "{why}");
                assert!(refused.ends_gate, "{why}");
            } else {
                assert_save_lost(&bench, why);
            }
            assert!(bench.killed(), "{why}");
        }
    }
    // A save cannot meet the lay's own words.
    for word in ["list_missing", "list_damaged", "folder_full"] {
        let bench = Bench::both();
        let _seen = stand_in(bench.listen(), false, Some(errored_line(word)));
        assert_save_lost(&bench, word);
    }
    // Nobody at the socket, another's peer, and silence.
    assert_save_lost(&Bench::both(), "nobody");
    let mut bench = Bench::both();
    bench.grant.uid = bench.grant.uid.wrapping_add(1);
    let _seen = stand_in(bench.listen(), false, None);
    assert_save_lost(&bench, "another uid");
    let bench = Bench::both();
    let listener = bench.listen();
    let started = Instant::now();
    assert_save_lost(&bench, "silent");
    assert!(started.elapsed() >= Duration::from_millis(400));
    drop(listener);
}

fn assert_save_lost(bench: &Bench, case: &str) {
    let saved = save(bench).expect("answered");
    assert!(
        matches!(
            saved.outcome,
            FilesOutcome::Failed {
                word: FilesWord::ShellConLost,
                ..
            }
        ),
        "{case}: {:?}",
        saved.outcome
    );
    assert!(saved.ends_gate && bench.killed(), "{case}");
}

#[test]
fn a_loss_at_a_save_that_cannot_be_contained_is_left_unanswered() {
    let bench = Bench::new(&[RUN_PYTHON_TOOL], true);
    let ended = save(&bench);
    assert!(
        matches!(ended, Err(Unanswered::ShellConUncontained)),
        "{ended:?}"
    );
}

/// **The wait reads the channel for its closing**, and leaves what else is
/// queued where it is. Perturbations: wait without reading the channel, and the
/// save runs to its bound and answers; receive what is queued, and the frame is
/// gone.
#[test]
fn a_save_hears_the_channel_close_and_takes_nothing_off_it() {
    let bench = Bench::both();
    let _listener = bench.listen();
    let (near, far) = super::super::super::tests::pair();
    drop(far);
    let ended = bench.dial().save(&near, &exchange());
    assert!(
        matches!(
            ended,
            Err(Unanswered::Channel(crate::channel::ChannelFault::Closed))
        ),
        "{ended:?}"
    );
    assert!(!bench.killed());

    let bench = Bench::both();
    let _seen = stand_in(bench.listen(), false, Some(saved_line()));
    let (near, far) = super::super::super::tests::pair();
    send_control(&far, Payload::ToolCancel);
    let saved = bench.dial().save(&near, &exchange()).expect("answered");
    assert!(matches!(saved.outcome, FilesOutcome::Saved { .. }));
    assert_eq!(
        near.recv().expect("still queued").payload,
        Payload::ToolCancel
    );
}
