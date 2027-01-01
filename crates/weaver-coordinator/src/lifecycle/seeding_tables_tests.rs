//! Test-only: the tables form of the `Seeding` enter, per `weaver-coordinator-Spec`
//! section 6.1 and `weaver-admin-coordinator-contract` section 3 (the operator's
//! ruling of 2026-12-16, OPEN-10): it names the lineage it restores, carries no
//! prompt, clears the nine tables with one turnless `state.clear`, writes each
//! table's rows and reads each back as this run's own write, and leaves naming
//! the restored prompt.

use super::lineage;
use super::seeding::{
    KARL, ReadBack, Seeded, canonical, every_seal, kinds, memfd_holding, seed_carrying,
    seeding_payload, sha,
};
use super::*;

/// The nine tables' rows as entries, one per table, in the nine's order.
const NINE: &[(&str, &str)] = &[
    ("vocabulary", "[]"),
    ("gate_input", "[]"),
    ("state_output", "[]"),
    ("model_output", "[]"),
    ("supervisory", "[]"),
    ("risky_words", "[]"),
    ("tools", "[]"),
    ("settings", "[]"),
    ("routes", r#"[{"route":"r","loop":"l"}]"#),
];

/// A tables-form enter's payload over the entries' canonical `form`: no
/// prompt, the lineage `cd`, `r-0`, 7, 2, and the entries named by `count`.
fn tables_payload(form: &str, count: u64) -> weaver_types::EnterPayload {
    let mut payload = seeding_payload("unused");
    payload.binding = weaver_types::EnterBinding::Seeding {
        prompt: None,
        entries: Some(weaver_types::SeedEntries {
            sha256: sha(form),
            count,
        }),
    };
    payload.restore = Some(lineage("cd", "r-0", 7, 2));
    payload
}

/// Enters a tables-form run over `entries` against a double answering as
/// `read_back` says.
fn install(payload: weaver_types::EnterPayload, form: &str, read_back: ReadBack) -> Seeded {
    seed_carrying(
        payload,
        true,
        Some(memfd_holding(form.as_bytes(), every_seal())),
        None,
        None,
        read_back,
    )
}

/// **A tables-form run restores, clears, writes and keeps the prompt**
/// (`weaver-admin-coordinator-contract` section 3, T0 to W(k)): the member is
/// asked `restored` and answers the named lineage, the `load` names that
/// lineage, then one turnless `state.clear` names the nine in their order,
/// then one turnless `state.write` per table, each read back before the
/// next; no `message.system` is authored, and the `Left` names the restored
/// prompt's sha256 and the entries. Where the entries are `routes` alone,
/// the clear names `routes` alone; where a table crosses as parts (`tools`
/// and `tools.2`), the parts name their table and the clear names the nine.
///
/// The run has no gate, and its save point names the list of the agent's
/// files that the restored one named (`weaver-shell-con-Spec` section
/// 12.2).
///
/// Perturbations: author no clear, and the kinds differ; admit the run's
/// writes under `Admitted`, and the clear is refused after `load`; leave
/// `held_prompt` empty, and the report's prompt is `null`; judge the keys
/// rather than the tables they name, and the split table refuses.
#[test]
fn a_tables_form_run_restores_clears_writes_and_keeps_the_prompt() {
    let form = canonical(NINE);
    let seeded = install(tables_payload(&form, 9), &form, ReadBack::Restoring);
    assert_eq!(seeded.refusal, None, "{:?}", seeded.member);
    let kinds = kinds(&seeded.events);
    let mut expected = vec!["load".to_string(), "state.clear".to_string()];
    expected.extend(std::iter::repeat_n("state.write".to_string(), 9));
    assert_eq!(kinds[..11], expected[..], "{kinds:?}");
    assert!(!kinds.contains(&"message.system".to_string()));
    assert_eq!(seeded.events[0]["payload"]["lineage"]["save_point"], "cd");
    assert_eq!(
        seeded.events[1]["payload"]["tables"],
        serde_json::json!(weaver_trace::CLEARED_TABLES),
        "the nine, in their order"
    );
    assert!(
        seeded.events[1].get("turn").is_none(),
        "the clear is turnless"
    );
    let written: Vec<&str> = seeded.events[2..11]
        .iter()
        .map(|event| {
            assert!(event.get("turn").is_none(), "turnless: {event}");
            event["payload"]["key"].as_str().unwrap()
        })
        .collect();
    let given: Vec<&str> = NINE.iter().map(|(key, _)| *key).collect();
    assert_eq!(written, given, "the canonical form's order");
    let restored = seeded
        .member
        .iter()
        .filter(|line| line.starts_with(r#"{"ask":{"restored""#))
        .count();
    assert_eq!(restored, 1, "restored is asked once");
    let named: Vec<serde_json::Value> = seeded
        .member
        .iter()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|line| line["ask"]["snapshot"].is_object())
        .map(|line| line["ask"]["snapshot"]["files"].clone())
        .collect();
    assert_eq!(
        named,
        [serde_json::json!("5".repeat(64))],
        "an install keeps the list"
    );
    match seeded.left {
        Some(weaver_types::Payload::Answer(weaver_types::LifecycleAnswer::Left {
            save_point: Some(report),
            ..
        })) => {
            assert_eq!(report.prompt, weaver_types::HeldPrompt::One(sha(KARL)));
            assert_eq!(
                report.entries,
                Some(weaver_types::SeedEntries {
                    sha256: sha(&form),
                    count: 9
                })
            );
        }
        other => panic!("a graceful Left with its save point: {other:?}"),
    }

    let routes = canonical(&NINE[8..]);
    let alone = install(tables_payload(&routes, 1), &routes, ReadBack::Restoring);
    assert_eq!(alone.refusal, None, "{:?}", alone.member);
    assert_eq!(
        alone.events[1]["payload"]["tables"],
        serde_json::json!(["routes"])
    );

    let mut parts: Vec<(&str, &str)> = NINE.to_vec();
    parts.insert(7, ("tools.2", "[]"));
    let parts = canonical(&parts);
    let split = install(tables_payload(&parts, 10), &parts, ReadBack::Restoring);
    assert_eq!(split.refusal, None, "{:?}", split.member);
    assert_eq!(
        split.events[1]["payload"]["tables"],
        serde_json::json!(weaver_trace::CLEARED_TABLES),
        "a table's parts name their table"
    );
    let written: Vec<&str> = split.events[2..12]
        .iter()
        .map(|event| event["payload"]["key"].as_str().unwrap())
        .collect();
    assert_eq!(written[6..8], ["tools", "tools.2"]);
}

/// **A tables-form enter is judged before `load`** (T0): one naming no
/// lineage, one naming no entries, entries naming eight of the nine, the nine
/// and another key, a key of none of them, or a part no number admits
/// (`tools.1`), and a member whose `restored`
/// names no save point where the enter names one, each refuse with nothing
/// on the record.
///
/// Perturbations: drop the lineage check, the entries check or the set check;
/// each fails here.
#[test]
fn a_tables_form_enter_is_judged_before_load() {
    let form = canonical(NINE);
    let eight = canonical(&NINE[..8]);
    let mut more: Vec<(&str, &str)> = NINE.to_vec();
    more.push(("plan", "1"));
    let more = canonical(&more);
    let other = canonical(&[("plan", "1")]);
    let mut misnumbered: Vec<(&str, &str)> = NINE.to_vec();
    misnumbered.insert(7, ("tools.1", "[]"));
    let misnumbered = canonical(&misnumbered);
    let mut no_lineage = tables_payload(&form, 9);
    no_lineage.restore = None;
    let mut no_entries = tables_payload(&form, 9);
    no_entries.binding = weaver_types::EnterBinding::Seeding {
        prompt: None,
        entries: None,
    };
    let cases = [
        (
            "no lineage",
            no_lineage,
            form.clone(),
            ReadBack::Restoring,
            LifecycleRefusal::Malformed,
        ),
        (
            "no entries",
            no_entries,
            form.clone(),
            ReadBack::Restoring,
            LifecycleRefusal::Malformed,
        ),
        (
            "eight of the nine",
            tables_payload(&eight, 8),
            eight,
            ReadBack::Restoring,
            LifecycleRefusal::Malformed,
        ),
        (
            "the nine and another",
            tables_payload(&more, 10),
            more,
            ReadBack::Restoring,
            LifecycleRefusal::Malformed,
        ),
        (
            "none of the nine",
            tables_payload(&other, 1),
            other,
            ReadBack::Restoring,
            LifecycleRefusal::Malformed,
        ),
        (
            "a part numbered 1",
            tables_payload(&misnumbered, 10),
            misnumbered,
            ReadBack::Restoring,
            LifecycleRefusal::Malformed,
        ),
        (
            "restored names none",
            tables_payload(&form, 9),
            form.clone(),
            ReadBack::Honest,
            LifecycleRefusal::DescriptorsUnusable { word: None },
        ),
    ];
    for (name, payload, held, read_back, refusal) in cases {
        let seeded = install(payload, &held, read_back);
        assert_eq!(seeded.refusal, Some(refusal), "{name}");
        assert!(seeded.events.is_empty(), "{name}: nothing recorded");
    }
}

/// **An install that writes `queries` is judged by the rows it wrote**
/// (`weaver-coordinator-Spec` section 6.1, `state-management-spec-15`
/// VB-QUERIES): the row the save point held does not prove and stops nothing,
/// since the run replaces it; the clear names `queries` last; the member is
/// asked `restored` again after the writes, and a row that does not prove
/// refuses the install by its name, with no `Left` and so no save point. The
/// `load` names no query, a `Seeding` run serving none.
///
/// Perturbations: judge the restored rows in a `Seeding` run, and the good
/// install refuses; skip the second ask, and the bad one stands.
#[test]
fn an_install_of_queries_is_judged_by_what_it_wrote() {
    let with = |rows: &'static str| {
        let mut parts: Vec<(&str, &str)> = NINE.to_vec();
        parts.push(("queries", rows));
        canonical(&parts)
    };
    let good = with(r#"[{"name":"good"}]"#);
    let stood = install(tables_payload(&good, 10), &good, ReadBack::RestoringQueries);
    assert_eq!(stood.refusal, None, "{:?}", stood.member);
    assert!(stood.left.is_some());
    let mut cleared = weaver_trace::CLEARED_TABLES.to_vec();
    cleared.push("queries");
    assert_eq!(
        stood.events[1]["payload"]["tables"],
        serde_json::json!(cleared)
    );
    assert!(!stood.events[0].to_string().contains("queries"));
    let bad = with(r#"[{"name":"bad"}]"#);
    let refused = install(tables_payload(&bad, 10), &bad, ReadBack::RestoringQueries);
    assert_eq!(
        refused.refusal,
        Some(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName("queries.bad".into()))
        })
    );
    assert!(refused.left.is_none(), "nothing is published");
    let routes = canonical(&[NINE[8], ("queries", "[]")]);
    let alone = install(
        tables_payload(&routes, 2),
        &routes,
        ReadBack::RestoringQueries,
    );
    assert_eq!(alone.refusal, None, "{:?}", alone.member);
    assert_eq!(
        alone.events[1]["payload"]["tables"],
        serde_json::json!(["routes", "queries"])
    );
}

/// **The read-back accepts only this run's own write** (W(k)): a member whose
/// read names the restored write's run, with the same value, refuses the
/// enter `Malformed` after the first table's write, the clear recorded and no
/// second write following.
///
/// Perturbation: drop the run comparison from the read-back; this fails.
#[test]
fn a_tables_form_read_back_refuses_a_restored_write() {
    let form = canonical(NINE);
    let seeded = install(tables_payload(&form, 9), &form, ReadBack::RestoredRun);
    assert_eq!(seeded.refusal, Some(LifecycleRefusal::Malformed));
    assert!(seeded.left.is_none(), "the enter never stood");
    assert_eq!(
        kinds(&seeded.events)[..3],
        ["load", "state.clear", "state.write"],
        "{:?}",
        kinds(&seeded.events)
    );
    assert_eq!(
        kinds(&seeded.events)
            .iter()
            .filter(|kind| *kind == "state.write")
            .count(),
        1
    );
}

/// **A tables-form run whose restored prompt goes unread refuses
/// `DescriptorsUnusable` after `load`** (`weaver-coordinator-Spec` section 6.1,
/// T1, and `weaver-admin-coordinator-contract` section 3): a member that answers
/// `restored` and never `identity` leaves the run no prompt to keep, so the
/// enter refuses with `load` and its `unload` recorded and no clear, no
/// write and no `Left`.
/// Perturbation: go on with an empty held prompt where `identity` is missed,
/// and the clear is recorded.
#[test]
fn a_tables_form_run_whose_identity_goes_unanswered_refuses() {
    let form = canonical(NINE);
    let seeded = install(tables_payload(&form, 9), &form, ReadBack::RestoredMute);
    assert_eq!(
        seeded.refusal,
        Some(LifecycleRefusal::DescriptorsUnusable { word: None })
    );
    assert!(seeded.left.is_none(), "the enter never stood");
    assert_eq!(
        kinds(&seeded.events),
        ["load", "unload"],
        "{:?}",
        kinds(&seeded.events)
    );
    assert!(
        seeded
            .member
            .iter()
            .any(|line| line.starts_with(r#"{"ask":{"identity""#)),
        "identity is asked: {:?}",
        seeded.member
    );
}

/// **The same where the identity does not fit, and the record says its size.**
/// Perturbation: refuse without the fault, and the record does not say why.
#[test]
fn a_tables_form_run_whose_identity_is_past_the_bound_says_so() {
    let form = canonical(NINE);
    let seeded = install(tables_payload(&form, 9), &form, ReadBack::RestoredPastBound);
    assert_eq!(
        seeded.refusal,
        Some(LifecycleRefusal::DescriptorsUnusable { word: None })
    );
    assert_eq!(kinds(&seeded.events), ["load", "fault", "unload"]);
    assert_eq!(super::past_bound_faults(&seeded.events), 1);
}
