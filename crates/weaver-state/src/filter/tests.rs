//! The holding of the rules' outcomes (`weaver-state-Spec` section 4,
//! `state-management-spec-16` TF-RECORD and TF-BOUND), apart from any store.

use super::*;

fn row(rule: &str, key: i64) -> RuleLanding {
    RuleLanding {
        rule: rule.into(),
        result: Ok(key),
    }
}

fn refused(rule: &str, refusal: RuleRefusal) -> RuleLanding {
    RuleLanding {
        rule: rule.into(),
        result: Err(refusal),
    }
}

/// One landed row of rule `r` on each sequence of the range, keyed by it.
fn rows(holding: &mut RuleHolding, sequences: std::ops::RangeInclusive<u64>) {
    for sequence in sequences {
        holding.landed("r-1", sequence, vec![row("r", sequence as i64)]);
    }
}

/// The numbers an answer's outcomes carry, and its gap.
fn read(answer: &str) -> (Vec<u64>, Option<serde_json::Value>) {
    let value: serde_json::Value = serde_json::from_str(answer).expect("one JSON value");
    let filtered = &value["answer"]["filtered"];
    let numbers = filtered["outcomes"]
        .as_array()
        .expect("outcomes")
        .iter()
        .map(|outcome| outcome["n"].as_u64().expect("n"))
        .collect();
    (numbers, filtered.get("gap").cloned())
}

/// **The bounds are the Spec's numbers**, and the row's is the write's own
/// (`state-management-spec-16` TF-BOUND).
#[test]
fn the_bounds_are_the_specs() {
    assert_eq!(FILTER_OUTCOME_BOUND, 1024);
    assert_eq!(RULE_TABLES_BOUND, 268_435_456);
    assert_eq!(RULE_ROW_BOUND, 61_440);
    assert_eq!(RULE_ROW_BOUND, weaver_trace::STATE_WRITE_VALUE_BOUND);
}

/// **An outcome is numbered from 1 in landing order and spelled as the
/// contract spells it**, a landed row by its key and each refusal by its name,
/// with `through` the highest sequence landed, a line no rule matched
/// included.
///
/// Perturbations: number from 0; leave `through` where a line no rule matched
/// landed; spell a refusal otherwise.
#[test]
fn an_answer_names_each_outcome_and_how_far_the_member_saw() {
    let mut holding = RuleHolding::default();
    holding.landed(
        "r-1",
        4,
        vec![
            row("chat_turns", 7),
            refused("d", RuleRefusal::TypeMismatch),
        ],
    );
    holding.landed("r-1", 5, Vec::new());
    assert_eq!(
        holding.answer("r-1", 1, 0),
        concat!(
            r#"{"answer":{"filtered":{"ordinal":1,"through":5,"outcomes":["#,
            r#"{"n":1,"sequence":4,"rule":"chat_turns","row":7},"#,
            r#"{"n":2,"sequence":4,"rule":"d","refused":"type-mismatch"}]}}}"#
        )
    );
    // The names are the record's own (`weaver-trace-Spec` section 3).
    for (ours, record) in [
        (
            RuleRefusal::TypeMismatch,
            weaver_trace::RuleRefusal::TypeMismatch,
        ),
        (
            RuleRefusal::MissingMember,
            weaver_trace::RuleRefusal::MissingMember,
        ),
        (
            RuleRefusal::RowTooLarge,
            weaver_trace::RuleRefusal::RowTooLarge,
        ),
        (
            RuleRefusal::TablesFull,
            weaver_trace::RuleRefusal::TablesFull,
        ),
        (
            RuleRefusal::LandingRefused,
            weaver_trace::RuleRefusal::LandingRefused,
        ),
    ] {
        assert_eq!(serde_json::json!(ours.spelled()), serde_json::json!(record));
    }
}

/// **An outcome leaves only once an ask acknowledges it**: an answer repeated
/// under the same `acknowledged` holds the same outcomes, and an ask drops
/// what it names and nothing past it.
///
/// Perturbations: drop what is answered, and the second answer is empty; drop
/// nothing, and the third repeats the acknowledged two.
#[test]
fn an_outcome_stays_held_until_an_ask_acknowledges_it() {
    let mut holding = RuleHolding::default();
    rows(&mut holding, 1..=3);
    assert_eq!(read(&holding.answer("r-1", 1, 0)).0, [1, 2, 3]);
    assert_eq!(read(&holding.answer("r-1", 2, 0)).0, [1, 2, 3]);
    assert_eq!(read(&holding.answer("r-1", 3, 2)).0, [3]);
    assert_eq!(read(&holding.answer("r-1", 4, 3)).0, [] as [u64; 0]);
    rows(&mut holding, 4..=4);
    assert_eq!(read(&holding.answer("r-1", 5, 3)).0, [4], "numbers go on");
}

/// **1024 outcomes are held and the 1025th opens the gap**, which names the
/// first and the last it did not hold and counts what they did; the ask that
/// acknowledges them frees the holding, and the next outcome is held.
///
/// Perturbations: hold the 1025th; leave the gap's range or its counts still;
/// keep the gap past its acknowledgement.
#[test]
fn past_1024_outcomes_the_holding_names_one_gap() {
    let mut holding = RuleHolding::default();
    rows(&mut holding, 1..=1024);
    let (held, gap) = read(&holding.answer("r-1", 1, 0));
    assert_eq!((held.len(), gap), (1024, None));

    holding.landed("r-1", 1030, vec![row("r", 1)]);
    let (held, gap) = read(&holding.answer("r-1", 2, 0));
    assert_eq!((held.len(), held.last()), (1024, Some(&1024)));
    assert_eq!(
        gap,
        Some(serde_json::json!({"from_n": 1025, "through_n": 1025,
            "from_sequence": 1030, "through_sequence": 1030, "landed": 1, "refused": 0}))
    );
    holding.landed(
        "r-1",
        1033,
        vec![
            refused("r", RuleRefusal::TablesFull),
            refused("s", RuleRefusal::MissingMember),
        ],
    );
    let answer = holding.answer("r-1", 3, 0);
    assert!(
        answer.ends_with(concat!(
            r#","gap":{"from_n":1025,"through_n":1027,"from_sequence":1030,"#,
            r#""through_sequence":1033,"landed":1,"refused":2}}}}"#
        )),
        "{}",
        &answer[answer.len() - 160..]
    );

    assert_eq!(read(&holding.answer("r-1", 4, 1027)), (Vec::new(), None));
    rows(&mut holding, 1034..=1034);
    assert_eq!(read(&holding.answer("r-1", 5, 1027)), (vec![1028], None));
}

/// **A gap that grew after the answer an ask acknowledges stays, and the room
/// that ask frees holds what follows it**, so the gap stops growing and the
/// next ask drops it: an agent whose every turn matches a rule is not left
/// holding nothing after its first gap. **Where the holding fills again first,
/// what it held after the gap joins the gap**, one contiguous run still.
///
/// Perturbations: widen a standing gap whatever the room, and 1027 is not
/// held; leave the later outcomes out of the gap they are followed past, and
/// the gap skips them.
#[test]
fn a_standing_gap_stops_growing_once_an_ask_frees_room() {
    let mut holding = RuleHolding::default();
    rows(&mut holding, 1..=1025);
    assert!(read(&holding.answer("r-1", 1, 0)).1.is_some());
    rows(&mut holding, 1026..=1026);
    let (held, gap) = read(&holding.answer("r-1", 2, 1025));
    assert_eq!(held, [] as [u64; 0]);
    assert_eq!(gap.expect("it grew")["through_n"], 1026);
    rows(&mut holding, 1027..=1027);
    assert_eq!(read(&holding.answer("r-1", 3, 1026)), (vec![1027], None));

    let mut holding = RuleHolding::default();
    rows(&mut holding, 1..=1026);
    holding.answer("r-1", 1, 1025);
    rows(&mut holding, 1027..=1026 + 1024);
    let (held, gap) = read(&holding.answer("r-1", 2, 1025));
    assert_eq!(
        (held.len(), gap.expect("stands")["through_n"].as_u64()),
        (1024, Some(1026))
    );
    rows(&mut holding, 2051..=2051);
    let (held, gap) = read(&holding.answer("r-1", 3, 1025));
    assert_eq!(held, [] as [u64; 0]);
    assert_eq!(
        gap,
        Some(serde_json::json!({"from_n": 1025, "through_n": 2051,
            "from_sequence": 1025, "through_sequence": 2051, "landed": 1027, "refused": 0}))
    );
}

/// **An ask naming a run the member landed no line of answers its ordinal and
/// no outcome, and drops nothing**, before the first line and beside a run
/// that stands; a line of another run numbers its outcomes from 1.
///
/// Perturbation: answer whatever run is asked, and another run's ask drops the
/// outcome.
#[test]
fn an_ask_of_another_run_answers_none_and_drops_none() {
    let nothing = r#"{"answer":{"filtered":{"ordinal":9,"outcomes":[]}}}"#;
    let mut holding = RuleHolding::default();
    assert_eq!(holding.answer("r-1", 9, 0), nothing);
    rows(&mut holding, 1..=1);
    assert_eq!(holding.answer("r-2", 9, 5), nothing);
    assert_eq!(read(&holding.answer("r-1", 1, 0)).0, [1]);
    holding.landed("r-2", 3, vec![row("r", 2)]);
    assert_eq!(read(&holding.answer("r-2", 1, 0)).0, [1]);
}

/// **An answer at its widest stays inside the seam's 1 MiB**: a full holding
/// of the widest numbers and the longest rule name the grammar takes, beside
/// a gap.
#[test]
fn an_answer_at_its_widest_stays_inside_the_seams_bound() {
    let name = "r".repeat(64);
    let mut holding = RuleHolding {
        run: Some("r-1".into()),
        numbered: u64::MAX - 2000,
        ..RuleHolding::default()
    };
    for _ in 0..1030 {
        holding.landed("r-1", u64::MAX, vec![row(&name, i64::MIN)]);
    }
    let answer = holding.answer("r-1", u64::MAX, 0);
    assert!(answer.contains("\"gap\""));
    assert!(answer.len() < 1 << 20, "{}", answer.len());
}
