//! Test-only: the agent's laid schema carried on the enter, per
//! `weaver-coordinator-Spec` section 6.1 and `weaver-admin-coordinator-contract`
//! section 3 (the operator's rulings of 2026-12-11): judged before `load`,
//! carried unchanged in the state channel's opener, named on the `load`
//! event, and a member that refuses it refusing the enter before `load`.

use super::seeding::{
    ADA, ReadBack, every_seal, kinds, memfd_holding, seed_carrying, seeding_payload,
};
use super::*;

/// A small laid schema, UTF-8 as the grammar requires, with a line feed and
/// a quote the opener's JSON string escapes.
const SCHEMA: &str = "[tables.notes]\nkey = \"id\"\n";

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

/// The enter's `schema` member naming `bytes`, under `version` 3 and the
/// origin `template-1`.
pub(super) fn named(bytes: &[u8]) -> weaver_types::EnterSchema {
    weaver_types::EnterSchema {
        sha256: sha256_hex(bytes),
        bytes: bytes.len() as u64,
        version: 3,
        origin: "template-1".into(),
    }
}

/// A `Seeding` enter naming `schema`.
fn carrying(schema: weaver_types::EnterSchema) -> weaver_types::EnterPayload {
    let mut payload = seeding_payload(ADA);
    payload.schema = Some(schema);
    payload
}

/// **A `Seeding` enter carries the laid schema to the member and names it on
/// the `load` event** (`weaver-coordinator-Spec` section 6.1, `weaver-trace-Spec`
/// sections 3 and 11): the member's first line is the opener, holding
/// `schema` with exactly the enter's sha256 and the memfd's bytes as one
/// string; the member is then asked `restored`; and the `load` names the
/// schema's sha256, version and origin as the enter named them.
///
/// Perturbations, each watched to fail: open the tee with no schema, and the
/// opener holds none; build the load's `schema` as `None`, and the load names
/// none; copy the load's version from anything but the enter, and it differs.
#[test]
fn a_seeding_enter_carries_the_laid_schema_to_the_member_and_the_load() {
    let seeded = seed_carrying(
        carrying(named(SCHEMA.as_bytes())),
        true,
        None,
        Some(memfd_holding(SCHEMA.as_bytes(), every_seal())),
        None,
        ReadBack::Honest,
    );
    assert_eq!(seeded.refusal, None, "the enter stood");
    let opener: serde_json::Value =
        serde_json::from_str(seeded.member.first().expect("an opener")).expect("the opener parses");
    assert_eq!(
        opener["schema"],
        serde_json::json!({"sha256": sha256_hex(SCHEMA.as_bytes()), "bytes": SCHEMA}),
        "{opener}"
    );
    assert!(
        seeded.member[1].starts_with(r#"{"ask":{"restored""#),
        "restored is asked after the opener: {:?}",
        seeded.member
    );
    let load = seeded
        .events
        .iter()
        .find(|event| event["kind"] == "load")
        .expect("a load");
    assert_eq!(
        load["payload"]["schema"],
        serde_json::json!({"sha256": sha256_hex(SCHEMA.as_bytes()), "version": 3, "origin": "template-1"})
    );
}

/// **An enter naming no schema carries none, in the opener or on the
/// `load`** (`weaver-trace-Spec` sections 3 and 11): both members are absent,
/// never null.
///
/// Perturbation: drop `skip_serializing_if` from the opener's `schema`, and
/// the opener carries `"schema":null`.
#[test]
fn an_enter_naming_no_schema_carries_none() {
    let seeded = seed_carrying(
        seeding_payload(ADA),
        true,
        None,
        None,
        None,
        ReadBack::Honest,
    );
    assert_eq!(seeded.refusal, None, "the enter stood");
    let opener: serde_json::Value =
        serde_json::from_str(seeded.member.first().expect("an opener")).expect("the opener parses");
    assert!(opener.get("schema").is_none(), "{opener}");
    let load = seeded
        .events
        .iter()
        .find(|event| event["kind"] == "load")
        .expect("a load");
    assert!(load["payload"].get("schema").is_none(), "{load}");
}

/// **A member that refuses the laid schema refuses a `Seeding` enter before
/// `load`** (`weaver-coordinator-Spec` section 6.1, on the rulings of
/// 2026-12-11): its `restored` answer refused, the stream stays clean, no
/// prompt is authored and the enter answers no `Ready`.
///
/// Perturbation: skip the `restored` ask under `Seeding`, and the install
/// stands over a schema the member refused.
#[test]
fn a_member_that_refuses_the_schema_refuses_the_install_before_load() {
    let seeded = seed_carrying(
        carrying(named(SCHEMA.as_bytes())),
        true,
        None,
        Some(memfd_holding(SCHEMA.as_bytes(), every_seal())),
        None,
        ReadBack::RestoredRefused,
    );
    assert_eq!(
        seeded.refusal,
        Some(LifecycleRefusal::DescriptorsUnusable { word: None }),
        "refused before load"
    );
    assert!(
        seeded.events.is_empty(),
        "nothing recorded: {:?}",
        kinds(&seeded.events)
    );
}

/// **The laid schema's memfd is judged before `load`**
/// (`weaver-admin-coordinator-contract` section 3, `weaver-coordinator-Spec` section
/// 6.1): no memfd, a named count of 0 or 65537, a count otherwise, bytes that
/// digest otherwise, bytes that are not UTF-8, and a memfd lacking any one of
/// its four seals each refuse `Malformed` with nothing on the record.
///
/// Perturbations, each watched to fail: drop the count bounds, the count
/// check, the digest check, the UTF-8 check or the seal check.
#[test]
fn a_laid_schema_memfd_is_judged_before_load() {
    use nix::fcntl::SealFlag;
    let bytes = SCHEMA.as_bytes();
    let sealed = |bytes: &[u8]| Some(memfd_holding(bytes, every_seal()));
    let invalid = b"[tables.notes]\nkey = \"\xff\"\n";
    let with = |count: u64| weaver_types::EnterSchema {
        bytes: count,
        ..named(bytes)
    };
    let mut cases: Vec<(&str, weaver_types::EnterSchema, Option<OwnedFd>)> = vec![
        ("no memfd", named(bytes), None),
        // Empty bytes named by their own digest, so the count's lower bound
        // alone refuses them.
        (
            "a count of 0",
            weaver_types::EnterSchema {
                sha256: sha256_hex(b""),
                ..with(0)
            },
            sealed(b""),
        ),
        ("a count of 65537", with(65_537), sealed(bytes)),
        (
            "a count otherwise",
            with(bytes.len() as u64 - 1),
            sealed(bytes),
        ),
        (
            "a digest otherwise",
            weaver_types::EnterSchema {
                sha256: sha256_hex(b"other"),
                ..named(bytes)
            },
            sealed(bytes),
        ),
        ("bytes that are not UTF-8", named(invalid), sealed(invalid)),
    ];
    for (name, missing) in [
        ("no write seal", SealFlag::F_SEAL_WRITE),
        ("no grow seal", SealFlag::F_SEAL_GROW),
        ("no shrink seal", SealFlag::F_SEAL_SHRINK),
        ("no seal seal", SealFlag::F_SEAL_SEAL),
    ] {
        cases.push((
            name,
            named(bytes),
            Some(memfd_holding(bytes, every_seal() - missing)),
        ));
    }
    for (name, schema, memfd) in cases {
        let seeded = seed_carrying(carrying(schema), true, None, memfd, None, ReadBack::Honest);
        assert_eq!(seeded.refusal, Some(LifecycleRefusal::Malformed), "{name}");
        assert!(seeded.events.is_empty(), "{name}: nothing recorded");
    }
}

/// **A memfd past 65536 bytes is refused by its size before it is read**
/// (`weaver-admin-coordinator-contract` section 3), and a named count past 65536
/// before the memfd is touched: each refusal names the bound, not the digest.
///
/// Perturbations: drop the size bound, and the oversized memfd's refusal
/// names its count; drop the count bound, and the 65537's names its digest.
#[test]
fn the_laid_schema_memfd_is_bounded_before_it_is_read() {
    let over = vec![b' '; weaver_types::SCHEMA_FILE_BOUND + 1];
    let why = judge_schema_memfd(
        &memfd_holding(&over, every_seal()),
        &named(SCHEMA.as_bytes()),
    )
    .expect_err("refused");
    assert!(why.contains("past its bound of 65536"), "{why}");
    let mut wide = named(SCHEMA.as_bytes());
    wide.bytes = 65_537;
    let why = judge_schema_memfd(&memfd_holding(SCHEMA.as_bytes(), every_seal()), &wide)
        .expect_err("refused");
    assert!(why.contains("outside 1 to 65536"), "{why}");
}

/// **Each rule's kind is judged as the enter carries it, before `load`**
/// (`weaver-coordinator-Spec` section 6.1, `state-management-spec-16` TF-RULE): an
/// election whose `carried` names a kind outside the trace's vocabulary
/// refuses `Malformed` with nothing on the record, a misspelling, another
/// case and the empty name among them, wherever it stands in the list, and
/// one naming kinds of the trace stands.
///
/// Perturbation: drop the judgment, and each misspelling enters.
#[test]
fn a_rules_kind_outside_the_vocabulary_refuses_before_load() {
    for (kinds_named, stands) in [
        (vec!["turn.started", "tool.call.completed"], true),
        (vec!["turn.start"], false),
        (vec!["Turn.Started"], false),
        (vec![""], false),
        (vec!["turn.started", "loop_ask"], false),
    ] {
        let mut payload = seeding_payload(ADA);
        payload.state_election.carried = kinds_named
            .iter()
            .map(|kind| weaver_types::ElectedKindConfig {
                kind: kind.to_string(),
                paths: vec!["request".into()],
            })
            .collect();
        let seeded = seed_carrying(payload, true, None, None, None, ReadBack::Honest);
        if stands {
            assert_eq!(seeded.refusal, None, "{kinds_named:?}");
        } else {
            assert_eq!(
                seeded.refusal,
                Some(LifecycleRefusal::Malformed),
                "{kinds_named:?}"
            );
            assert!(seeded.events.is_empty(), "{:?}", kinds(&seeded.events));
        }
    }
}

/// **A diagnostic enter naming `schema` is refused before anything**
/// (`weaver-admin-coordinator-contract` section 3), even where a memfd that
/// would judge is handed. The same enter naming none goes past the judgment
/// to its record.
///
/// Perturbation: drop the binding check, and the diagnostic enter goes past
/// the judgment.
#[test]
fn a_diagnostic_enter_naming_a_schema_is_refused() {
    for naming in [true, false] {
        let dir = crate::scratch::dir(format!(
            "weaver-schema-diagnostic-{}-{naming}",
            std::process::id()
        ));
        let sink_path = dir.join("trace.ndjson");
        let sink = crate::scratch::mirrored_sink(&sink_path);
        let mut harness = loop_harness(&dir, None);
        let mut payload = loop_enter(weaver_types::EnterBinding::Diagnostic, None);
        assert!(payload.well_formed());
        let memfd = naming.then(|| {
            payload.schema = Some(named(SCHEMA.as_bytes()));
            memfd_holding(SCHEMA.as_bytes(), every_seal())
        });
        let handed = Handed {
            schema: memfd,
            ..Handed::default()
        };
        let entered = harness.enter_handed(payload, Some(sink), handed);
        let refused_malformed = matches!(
            entered,
            Err(EnterFailure::BeforeLoad(LifecycleRefusal::Malformed))
        );
        assert_eq!(refused_malformed, naming, "naming a schema: {naming}");
        if naming {
            let held = crate::scratch::read_sink(&sink_path).expect("reads");
            assert!(held.is_empty(), "nothing recorded: {held}");
        }
        drop(entered);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
