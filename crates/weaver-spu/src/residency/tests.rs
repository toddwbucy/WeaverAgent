use super::*;
use crate::family::FamilyName;
use weaver_types::ArtifactRef;

/// A vocabulary that promotes what it was told to promote and splits the
/// rest, which is what a real tokenizer does to a marker it does not carry.
fn vocabulary(
    promoting: &'static [(&'static str, u32)],
) -> impl Fn(&str) -> Result<Vec<TokenId>, DecodeFault> {
    move |text: &str| {
        Ok(match promoting.iter().find(|(marker, _)| *marker == text) {
            Some((_, id)) => vec![TokenId(*id)],
            None => text.chars().map(|c| TokenId(c as u32)).collect(),
        })
    }
}

/// **The turn's close is the family's declaration, not the artifact's
/// end-of-sequence.**
///
/// The two coincide on every Qwen artifact, which declares `<|im_end|>` as
/// its EOS, and that coincidence is what let the composition root read the
/// artifact alone for as long as it did. The fixture is drawn from gemma4,
/// where they differ: `<eos>` is 1 and the turn closes with `<turn|>` at
/// 106. What the terminator carries decides what is made resident after a
/// generation, so a residency holding `<eos>` holds a turn the next
/// rendering does not continue from.
///
/// Perturbation: return the artifact's `eos` as the terminator and this
/// fails on the first assertion. Watched under exactly that.
#[test]
fn the_terminator_is_the_familys_close_rather_than_the_artifacts_eos() {
    let promoted = promote_stop_conditions(
        &["<turn|>"],
        TokenId(1),
        vocabulary(&[("<turn|>", 106), ("<eos>", 1)]),
    )
    .expect("a family whose close promotes has a stop set");

    assert_eq!(
        promoted.terminator,
        TokenId(106),
        "the turn's close is what the family declared"
    );
    assert!(
        promoted.tokens.contains(&TokenId(106)),
        "and it stops the generation"
    );
    assert!(
        promoted.tokens.contains(&TokenId(1)),
        "the artifact's end-of-sequence joins the set as a backstop rather \
         than replacing it"
    );
    assert!(promoted.unpromoted.is_empty());
}

/// **A declared condition the vocabulary splits is named rather than
/// carried.**
///
/// Llama is the standing case: `<|eom_id|>` arrived with 3.1 and the
/// tokenizer this workshop can reach is 3.0-era, which splits it into
/// several tokens. A split marker can never equal one drawn token, so
/// carrying it would be a stop condition that silently never fires.
///
/// Perturbation: push the first token of a split condition instead of
/// naming it, and the `unpromoted` assertion fails while a reader is told
/// the family's whole set is in force.
#[test]
fn a_condition_the_vocabulary_splits_is_named_rather_than_carried() {
    let promoted = promote_stop_conditions(
        &["<|eot_id|>", "<|eom_id|>"],
        TokenId(128009),
        vocabulary(&[("<|eot_id|>", 128009)]),
    )
    .expect("the close promotes even where a later condition does not");

    assert_eq!(promoted.terminator, TokenId(128009));
    assert_eq!(
        promoted.unpromoted,
        vec!["<|eom_id|>"],
        "the condition that could never fire is reported"
    );
    assert_eq!(
        promoted.tokens,
        vec![TokenId(128009)],
        "and it is not in the set, nor is the EOS twice"
    );
}

/// **A family whose turn close does not promote refuses rather than
/// running.**
///
/// Every turn would generate to the token cap and leave the close in the
/// emission as prose, which is a load that reports success and produces a
/// trace no reader can bracket.
#[test]
fn a_close_that_does_not_promote_refuses_the_open() {
    let outcome = promote_stop_conditions(&["<turn|>"], TokenId(1), vocabulary(&[]));
    assert!(
        matches!(outcome, Err(DecodeFault::Engine { .. })),
        "the open refuses, got {outcome:?}"
    );
}

/// **A second admit refuses on the ordering rather than re-running the
/// steps.** Nothing is idempotent: this crate begins empty, admits once,
/// and dies.
///
/// Perturbation: remove the `admit_attempted` guard from `admit` and this
/// test fails, because the second call runs step one again and refuses as
/// `Unresolvable` rather than as `AlreadyAttempted`. Watched under exactly
/// that removal.
#[test]
fn a_second_admit_refuses_on_the_ordering() {
    let mut residency = Residency::new();
    let binding = ModelBinding {
        artifact: ArtifactRef("/nonexistent/artifact".into()),
        devices: vec![DeviceOrdinal(0)],
        sha256: None,
        file_type: None,
        adapter: None,
    };
    let first = residency
        .admit(&binding, Headroom(0), 4096, ReadoutElection(false), false)
        .err();
    assert!(
        matches!(first, Some(AdmitRefusal::Unresolvable { .. })),
        "the fixture refuses at step one, got {first:?}"
    );
    let second = residency
        .admit(&binding, Headroom(0), 4096, ReadoutElection(false), false)
        .err();
    assert_eq!(
        second,
        Some(AdmitRefusal::AlreadyAttempted),
        "the second admit refuses on the ordering, not on the artifact"
    );
}

/// **Release with nothing resident refuses.**
#[test]
fn release_without_residency_refuses() {
    let mut residency = Residency::new();
    assert_eq!(residency.release(), Err(LifecycleRefusal::NoResidency));
}

/// The chat form the fixture carries, one the list serves.
const QWEN2_FORM: &str = include_str!(
    "../../tests/fixtures/chat_forms/d5495a1e5db0611132a97e46a65dbb64a642a499421228b9c8b93229097fa9a4.jinja"
);

/// A served form of the family the native path does not serve.
#[cfg(feature = "cuda")]
const QWEN3_FORM: &str = include_str!(
    "../../tests/fixtures/chat_forms/a55ee1b1660128b7098723e0abcd92caa0788061051c62d51cbe87d9cf1974d8.jinja"
);

/// A minimal GGUF whose header carries exactly what the free steps need, the
/// architecture and the chat form that select the entry and the block count
/// the layer division reads (device pair amendment PAIR-3 and PAIR-4), so an
/// admit against it walks past steps one and two.
///
/// **It answers a guard rather than a path**, which removes the scratch
/// directory when the test ends, pass or fail, as issue #704's guards do
/// across the other crates. Its `Drop` runs on the unwind a failed
/// assertion takes, so the caller binds it for the length of the test.
fn resolvable_gguf() -> Fixture {
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("weaver-spu-residency-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch dir");
    let path = dir.join("resolvable.gguf");
    let mut file = Vec::new();
    file.extend_from_slice(b"GGUF");
    file.extend_from_slice(&3u32.to_le_bytes());
    file.extend_from_slice(&0u64.to_le_bytes());
    file.extend_from_slice(&5u64.to_le_bytes());
    let key = b"general.architecture";
    file.extend_from_slice(&(key.len() as u64).to_le_bytes());
    file.extend_from_slice(key);
    file.extend_from_slice(&8u32.to_le_bytes());
    let value = b"qwen2";
    file.extend_from_slice(&(value.len() as u64).to_le_bytes());
    file.extend_from_slice(value);
    let key = b"tokenizer.chat_template";
    file.extend_from_slice(&(key.len() as u64).to_le_bytes());
    file.extend_from_slice(key);
    file.extend_from_slice(&8u32.to_le_bytes());
    file.extend_from_slice(&(QWEN2_FORM.len() as u64).to_le_bytes());
    file.extend_from_slice(QWEN2_FORM.as_bytes());
    // The block count and the attention shape PAIR-4's room reads: a header
    // with no head count leaves the layer kind unidentified and refuses.
    for (key, value) in [
        (&b"qwen2.block_count"[..], 2u32),
        (b"qwen2.embedding_length", 8),
        (b"qwen2.attention.head_count", 2),
    ] {
        file.extend_from_slice(&(key.len() as u64).to_le_bytes());
        file.extend_from_slice(key);
        file.extend_from_slice(&4u32.to_le_bytes());
        file.extend_from_slice(&value.to_le_bytes());
    }
    let mut handle = std::fs::File::create(&path).expect("a fixture file");
    handle.write_all(&file).expect("the fixture is written");
    Fixture { dir, path }
}

/// The fixture's path and the directory holding it, removed on drop.
struct Fixture {
    dir: std::path::PathBuf,
    path: std::path::PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// **An ordinal that appears twice refuses on the set's shape, on the admit
/// path.** Two shards of one artifact on one card is not a two-device
/// admission: judged as distinct, the pair would pass room on half the real
/// demand and skip the peer check.
///
/// The fixture resolves and its header reads, so the admit walks past the
/// free steps and the refusal read here is the shape judgment's own. A
/// first version of this test called `judge_distinct` directly and could
/// not fail under the call-site removal, which is why this one drives
/// `admit`.
///
/// Perturbation: remove the `judge_distinct` call from `admit` and this
/// test fails, because the refusal becomes the driver condition's rather
/// than the shape's. Watched under exactly that removal.
#[test]
fn a_duplicate_ordinal_refuses_on_the_admit_path() {
    let mut residency = Residency::new();
    let fixture = resolvable_gguf();
    let binding = ModelBinding {
        artifact: ArtifactRef(fixture.path.to_string_lossy().into_owned()),
        devices: vec![DeviceOrdinal(0), DeviceOrdinal(0)],
        sha256: None,
        file_type: None,
        adapter: None,
    };
    assert_eq!(
        residency
            .admit(&binding, Headroom(0), 4096, ReadoutElection(false), false)
            .err(),
        Some(AdmitRefusal::DuplicateDevice { ordinal: 0 }),
        "the refusal is the set's shape, before any driver condition"
    );
}

/// The floor's refusal set carries no family-naming case, so the name is
/// lost at the boundary by design and kept on this side of it. This pins
/// that the conversion is total rather than lossy in some other way.
#[test]
fn a_family_refusal_crosses_the_seam_as_a_floor_case() {
    let refusal = AdmitRefusal::Family(FamilyRefusal::UnknownFamily(FamilyName("x".into())));
    assert_eq!(
        LifecycleRefusal::from(refusal),
        LifecycleRefusal::ArtifactUnreadable
    );
}

/// A fixture file in its own scratch directory, removed on drop.
fn written(tag: &str, bytes: &[u8]) -> Fixture {
    let dir =
        std::env::temp_dir().join(format!("weaver-spu-residency-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch dir");
    let path = dir.join(format!("{tag}.gguf"));
    std::fs::write(&path, bytes).expect("a fixture file");
    Fixture { dir, path }
}

/// A dense qwen2 artifact of two layers whose first layer is four times its
/// second, with one KV head of width 32 per layer.
fn dense_pair_artifact(tag: &str) -> Fixture {
    use crate::room::tests::{Meta, gguf};
    let meta = [
        ("general.architecture", Meta::Text("qwen2")),
        ("tokenizer.chat_template", Meta::Text(QWEN2_FORM)),
        ("qwen2.block_count", Meta::U32(2)),
        ("qwen2.embedding_length", Meta::U32(64)),
        ("qwen2.attention.head_count", Meta::U32(2)),
        ("qwen2.attention.head_count_kv", Meta::U32(1)),
    ];
    let tensors: &[(&str, &[u64], u32)] = &[
        ("blk.0.ffn_up.weight", &[64, 256], 1),
        ("blk.1.ffn_up.weight", &[64, 64], 1),
        ("output.weight", &[64, 32], 1),
    ];
    written(tag, &gguf(&meta, tensors))
}

/// Admit `binding` against a stated environment and a recording driver,
/// answering the refusal.
fn refusal_on(
    binding: &ModelBinding,
    headroom: u64,
    visibility: Visibility,
    query: &crate::devices::tests::Recording,
) -> Option<AdmitRefusal> {
    let side = DeviceSide {
        visibility,
        query: Some(query),
    };
    Residency::new()
        .admit_on(
            binding,
            Headroom(headroom),
            4096,
            ReadoutElection(false),
            false,
            None,
            &side,
        )
        .err()
}

fn bound(fixture: &Fixture, devices: &[u32]) -> ModelBinding {
    ModelBinding {
        artifact: ArtifactRef(fixture.path.to_string_lossy().into_owned()),
        devices: devices.iter().copied().map(DeviceOrdinal).collect(),
        sha256: None,
        file_type: None,
        adapter: None,
    }
}

/// **A context longer than the model was trained for refuses a GGUF load**
/// (#1127; `weaver-spu-Spec` section 3), before any device is asked, and the
/// refusal says both numbers. A file that names a stretching of its positions
/// loads, and so does one that names no length. The admission asks for 4096.
///
/// Perturbations: judge nothing, and the first cases go on to the device; judge a
/// stretched file too, and `yarn` refuses.
#[test]
fn a_context_past_the_training_refuses_unless_the_file_stretches_it() {
    use crate::devices::tests::masked;
    use crate::room::tests::{Meta, gguf};
    let refused = |tag: &str, more: &[(&str, Meta)]| {
        let mut meta = vec![
            ("general.architecture", Meta::Text("qwen2")),
            ("tokenizer.chat_template", Meta::Text(QWEN2_FORM)),
            ("qwen2.block_count", Meta::U32(1)),
            ("qwen2.embedding_length", Meta::U32(64)),
            ("qwen2.attention.head_count", Meta::U32(2)),
            ("qwen2.attention.head_count_kv", Meta::U32(1)),
        ];
        meta.extend_from_slice(more);
        let tensors: &[(&str, &[u64], u32)] = &[("blk.0.ffn_up.weight", &[64, 64], 1)];
        let fixture = written(tag, &gguf(&meta, tensors));
        // No room, so a file the judgment passes stops at the device.
        let driver = crate::devices::tests::Recording::uniform(1, 0);
        match refusal_on(&bound(&fixture, &[0]), 0, masked("0"), &driver) {
            Some(AdmitRefusal::LoadFailed { detail }) => {
                assert!(
                    detail.contains("context of 4096") && detail.contains("4095 tokens"),
                    "{detail}"
                );
                true
            }
            other => {
                assert!(
                    matches!(other, Some(AdmitRefusal::DeviceRefused(_))),
                    "{other:?}"
                );
                false
            }
        }
    };
    let short = || ("qwen2.context_length", Meta::U32(4095));
    let kind = |kind| ("qwen2.rope.scaling.type", Meta::Text(kind));
    let factor = |of| ("qwen2.rope.scaling.factor", Meta::F32(of));
    assert!(refused("short", &[short()]));
    assert!(refused("none", &[short(), kind("none"), factor(4.0)]));
    assert!(refused("one", &[short(), factor(1.0)]));
    assert!(!refused(
        "enough",
        &[("qwen2.context_length", Meta::U32(4096))]
    ));
    assert!(!refused("yarn", &[short(), kind("yarn"), factor(4.0)]));
    assert!(!refused("factor", &[short(), factor(4.0)]));
    assert!(!refused(
        "old",
        &[short(), ("qwen2.rope.scale_linear", Meta::F32(2.0))]
    ));
    assert!(!refused("unnamed", &[]));
}

/// **A wrong mask refuses at admission, before any device query**, per the
/// device pair amendment PAIR-1: a missing order variable, and a mask that
/// is not the binding's, for a single device and for a pair. The recording
/// driver was asked nothing. The pair is what watches the identity
/// judgment's place, since a single device asks no identity.
///
/// Perturbation: drop the `judge_mask` call, or move it after the identity
/// or room judgment, and this test fails.
#[test]
fn a_wrong_mask_refuses_before_any_device_query() {
    use crate::devices::tests::{Recording, masked};
    let fixture = dense_pair_artifact("mask");
    let unordered = |mask: &str| Visibility {
        order: None,
        visible: Some(mask.into()),
    };
    let cases = [
        (&[0][..], "0", vec![unordered("0"), masked("1"), masked("")]),
        (
            &[0, 1][..],
            "0,1",
            vec![unordered("0,1"), masked("1,0"), masked("0")],
        ),
    ];
    for (devices, expected, wrong) in cases {
        let binding = bound(&fixture, devices);
        for found in wrong {
            let query = Recording::uniform(devices.len(), u64::MAX);
            let refusal = refusal_on(&binding, 0, found.clone(), &query);
            assert_eq!(
                refusal,
                Some(AdmitRefusal::Mask(crate::devices::MaskRefusal {
                    found,
                    expected: expected.into(),
                }))
            );
            assert!(query.asked.borrow().is_empty(), "{:?}", query.asked);
            assert_eq!(
                LifecycleRefusal::from(refusal.unwrap()),
                LifecycleRefusal::DeviceCannotAdmit
            );
        }
    }
}

/// **Mixed members refuse after the mask and before room**, per PAIR-2: a
/// pair whose second member differs in name refuses naming both members,
/// and the driver was asked for identities and nothing else.
///
/// Perturbation: skip the identity judgment for pairs, or judge room
/// first, and this test fails.
#[test]
fn mixed_members_refuse_before_room() {
    use crate::devices::tests::{Recording, card, masked};
    let fixture = dense_pair_artifact("mixed");
    let binding = bound(&fixture, &[0, 2]);
    let mut query = Recording::uniform(2, u64::MAX);
    query.identities[1] = Some(card("RTX 2000 Ada"));
    assert_eq!(
        refusal_on(&binding, 0, masked("0,2"), &query),
        Some(AdmitRefusal::DeviceRefused(DeviceRefusal::Mismatched {
            members: vec![(0, card("RTX A6000")), (2, card("RTX 2000 Ada"))],
        }))
    );
    assert_eq!(*query.asked.borrow(), ["identity 0", "identity 1"]);
}

/// **A refusal names the binding's ordinal, never the position**, on the
/// admit path: a binding of ordinal 7 whose device the driver cannot open
/// refuses as unreachable naming 7, though the driver was asked for
/// position 0.
///
/// Perturbation: report the position and this test fails.
#[test]
fn an_admit_refusal_names_the_binding_ordinal() {
    use crate::devices::tests::{Recording, masked};
    let fixture = dense_pair_artifact("ordinal");
    let query = Recording::uniform(0, 0);
    assert_eq!(
        refusal_on(&bound(&fixture, &[7]), 0, masked("7"), &query),
        Some(AdmitRefusal::DeviceRefused(DeviceRefusal::Unreachable {
            ordinal: 7
        }))
    );
    assert_eq!(*query.asked.borrow(), ["memory 0"]);
}

/// **Each device is judged against its own share on the admit path**, per
/// PAIR-4. The fixture's first layer is four times its second and the
/// output sits on the second device, with each layer's cache at 4096
/// positions. The second device is given one byte less than its share plus
/// the headroom and refuses, naming its ordinal and that need.
///
/// Perturbation: judge each device against the file over the width (the
/// even fraction) and this test fails: the even need is far below the
/// share, so the second device passes.
#[test]
fn each_device_is_judged_against_its_own_share() {
    use crate::devices::tests::{Recording, masked};
    let fixture = dense_pair_artifact("share");
    let binding = bound(&fixture, &[3, 5]);
    // One KV head of width 32, key and value, 4096 positions, F16.
    let cache = (32 + 32) * 4096 * 2;
    let first = 64 * 256 * 2 + cache;
    let second = 64 * 64 * 2 + 64 * 32 * 2 + cache;
    let headroom = 100;
    let mut query = Recording::uniform(2, 0);
    query.memory[0] = Some((first + headroom, 48 << 30));
    query.memory[1] = Some((second + headroom - 1, 48 << 30));
    assert_eq!(
        refusal_on(&binding, headroom, masked("3,5"), &query),
        Some(AdmitRefusal::DeviceRefused(DeviceRefusal::NoRoom {
            ordinal: 5,
            free: second + headroom - 1,
            needed: second + headroom,
            total: 48 << 30,
        }))
    );
}

/// **The native artifact and the recurrent or hybrid GGUF keep the even
/// fraction**, each device charged the file over the width plus the whole
/// adapter, as before this act. The GGUF still divides by its layer count,
/// because the PAIR-3 split binds every multi-device GGUF load; only its
/// room charge is deferred to the second child act.
///
/// Perturbation: charge the hybrid by its attention shares, or give the
/// native artifact a division, and this test fails.
#[test]
fn native_and_hybrid_artifacts_keep_the_even_fraction() {
    use crate::room::tests::{Meta, gguf};
    let devices = [DeviceOrdinal(0), DeviceOrdinal(1)];
    let native = plan(None, &devices, 4096, None, || Ok(1000)).expect("a plan");
    assert_eq!(native.division, None);
    assert_eq!(native.shares, None);
    assert_eq!(native.needs, [500, 500]);

    let meta = [
        ("general.architecture", Meta::Text("qwen35")),
        ("qwen35.block_count", Meta::U32(4)),
        ("qwen35.embedding_length", Meta::U32(64)),
        ("qwen35.attention.head_count", Meta::U32(2)),
    ];
    let fixture = written("hybrid", &gguf(&meta, &[]));
    let layout = Layout::read(&[&fixture.path]).expect("the layout reads");
    let hybrid = plan(Some(&layout), &devices, 4096, None, || Ok(1000)).expect("a plan");
    assert_eq!(hybrid.division, Division::even(4, 2));
    assert_eq!(hybrid.shares, None);
    assert_eq!(hybrid.needs, [500, 500]);
}

/// **No card of a hybrid pair is asked for less than the tensors the division
/// puts on it** (#490, #773). The even fraction of the file says nothing of
/// where the layers and the output go, so the last device held more than it
/// was asked for. A device that holds less than the fraction keeps it, so no
/// load is asked for less than before. The adapter is charged whole on top.
///
/// Perturbation: charge the even fraction alone, the tensors alone, or leave
/// the output out, and this test fails.
#[test]
fn a_hybrid_pair_is_asked_for_the_tensors_each_card_holds() {
    use crate::room::tests::{Meta, gguf};
    let devices = [DeviceOrdinal(0), DeviceOrdinal(1)];
    let meta = [
        ("general.architecture", Meta::Text("qwen35")),
        ("qwen35.block_count", Meta::U32(2)),
        ("qwen35.embedding_length", Meta::U32(64)),
        ("qwen35.attention.head_count", Meta::U32(2)),
    ];
    let tensors: &[(&str, &[u64], u32)] = &[
        ("blk.0.ffn_up.weight", &[64, 64], 1),
        ("blk.1.ffn_up.weight", &[64, 256], 1),
        ("output.weight", &[64, 32], 1),
    ];
    let fixture = written("hybrid-room", &gguf(&meta, tensors));
    let layout = Layout::read(&[&fixture.path]).expect("the layout reads");
    let (first, last) = (64 * 64 * 2, 64 * 256 * 2 + 64 * 32 * 2);
    let file = first + last;
    let asked = plan(Some(&layout), &devices, 4096, None, || Ok(file)).expect("a plan");
    assert!(first < file / 2, "the first card holds less than the half");
    assert_eq!(asked.needs, [file / 2, last]);
    assert_eq!(asked.shares, None, "the shares wait for the caches' table");

    let adapter = crate::lora::Identity {
        sha256: "a".repeat(64),
        base_weights_hash: "b".repeat(64),
        scale: 1.0,
        alpha: None,
        targets: Default::default(),
        target_bytes: Default::default(),
        tensor_bytes: 1000,
    };
    let adapted = plan(Some(&layout), &devices, 4096, Some(&adapter), || Ok(file));
    assert_eq!(
        adapted.expect("a plan").needs,
        [file / 2 + 1000, last + 1000]
    );
}

/// **A tensor directory that does not parse keeps its account**: the
/// refusal carries no detail, so the typed standard-error line names the
/// shard and the reader's own words.
///
/// Perturbation: drop the detail from the line and this test fails.
#[test]
fn a_layout_fault_line_names_the_shard_and_the_detail() {
    let line = layout_fault_line(
        Path::new("/models/m-00002-of-00003.gguf"),
        "tensor blk.7.attn_q.weight has type 99",
    );
    let value: serde_json::Value = serde_json::from_str(&line).expect("one typed line");
    assert_eq!(
        value,
        serde_json::json!({"layout_fault": {
            "shard": "/models/m-00002-of-00003.gguf",
            "detail": "tensor blk.7.attn_q.weight has type 99",
        }})
    );
    assert!(!line.contains('\n'));
}

/// **The declaration is the caller**, per the adapter binding amendment
/// ADP-2: production `admit` builds the adapter request from the binding's
/// declared table and admits it on LORA-1's one path, so a declared adapter
/// meets LORA-2's checks before any device question. An absent adapter file
/// refuses `ArtifactUnresolvable` at `adapter-open` naming the declared
/// path, and a file the agent's own uid owns refuses at `adapter-custody`.
/// Neither reaches the mask, which the hidden-card environment would refuse.
///
/// Perturbation: have `admit` pass no request (the binding's table ignored),
/// and the admission runs on to the mask and refuses there, so this fails.
#[test]
fn production_admission_carries_the_declared_adapter_into_lora_two() {
    use crate::lora::{Failure, FailureKind};
    let fixture = dense_pair_artifact("declared-adapter");
    let adapted = |artifact: &std::path::Path| {
        let mut binding = bound(&fixture, &[0]);
        binding.adapter = Some(Box::new(weaver_types::AdapterBinding {
            artifact: ArtifactRef(artifact.to_string_lossy().into_owned()),
            sha256: "a".repeat(64),
            base_blake3: "b".repeat(64),
            scale: 1.0,
        }));
        binding
    };
    let admit = |binding: &ModelBinding| {
        Residency::new()
            .admit(binding, Headroom(0), 4096, ReadoutElection(false), false)
            .err()
    };

    let absent = fixture.dir.join("absent-adapter.gguf");
    match admit(&adapted(&absent)) {
        Some(AdmitRefusal::Adapter(Failure {
            kind: FailureKind::Missing,
            stage: "adapter-open",
            path,
            ..
        })) => assert_eq!(path, absent),
        other => panic!("an absent declared adapter refuses at adapter-open, got {other:?}"),
    }

    let owned = fixture.dir.join("agent-owned-adapter.gguf");
    std::fs::write(&owned, b"not an adapter").expect("a fixture file");
    match admit(&adapted(&owned)) {
        Some(AdmitRefusal::Adapter(failure)) => {
            assert_eq!(failure.stage, "adapter-custody");
            assert_eq!(
                LifecycleRefusal::from(AdmitRefusal::Adapter(failure)),
                LifecycleRefusal::ArtifactUnreadable
            );
        }
        other => panic!("an agent-owned declared adapter refuses at custody, got {other:?}"),
    }
}

/// The native admission of a snapshot with this config and chat form, up to
/// the load and with no card.
#[cfg(feature = "cuda")]
fn native_refusal(name: &str, config: &str, form: &str) -> Option<AdmitRefusal> {
    let root =
        std::env::temp_dir().join(format!("weaver-spu-native-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let blobs = root.join("blobs");
    let snapshot = root.join("snapshots").join("rev");
    std::fs::create_dir_all(&blobs).expect("the blob store");
    std::fs::create_dir_all(&snapshot).expect("the snapshot");
    let declared = br#"{"__metadata__":{"format":"pt"}}"#;
    let mut container = (declared.len() as u64).to_le_bytes().to_vec();
    container.extend_from_slice(declared);
    for (name, digest, bytes) in [
        ("model.safetensors", "c0", container.as_slice()),
        ("config.json", "cfg", config.as_bytes()),
        ("chat_template.jinja", "form", form.as_bytes()),
    ] {
        std::fs::write(blobs.join(digest), bytes).expect("a blob");
        std::os::unix::fs::symlink(format!("../../blobs/{digest}"), snapshot.join(name))
            .expect("a relative link into the store");
    }

    // **Through the admission itself**, so the watch covers the directory's
    // carriage from the pin into the door as well as the loader's read of it:
    // a recording driver with room to spare and the binding's own mask carry
    // the admission past every judgment to the load.
    let binding = ModelBinding {
        artifact: ArtifactRef(snapshot.to_string_lossy().into_owned()),
        devices: vec![DeviceOrdinal(0)],
        sha256: None,
        file_type: None,
        adapter: None,
    };
    let refusal = refusal_on(
        &binding,
        0,
        crate::devices::tests::masked("0"),
        &crate::devices::tests::Recording::uniform(1, u64::MAX),
    );
    std::fs::remove_dir_all(&root).ok();
    refusal
}

/// **The native admission reads a snapshot's sidecars beside the name**
/// (issue 752). The fixture is a Hugging Face cache snapshot, its container
/// and `config.json` relative links into a blob store of bare digests, and
/// its config declares a family the native path does not serve. Reading the
/// config from the snapshot reaches the family judgment, which refuses as a
/// family before any device is opened, so the watch needs no card.
///
/// Perturbation: take the directory from the pinned inode's link target
/// again (`read_link` on the admission's descriptor path), or leave the
/// admission's directory empty where `admit` builds the door, and this fails,
/// the admission refusing `LoadFailed`.
#[cfg(feature = "cuda")]
#[test]
fn the_native_admission_reads_a_snapshots_sidecars_beside_the_name() {
    let refusal = native_refusal("snapshot", r#"{"model_type": "qwen3"}"#, QWEN3_FORM);

    assert_eq!(
        refusal,
        Some(AdmitRefusal::Family(
            crate::family::FamilyRefusal::BackendDoesNotServe {
                family: FamilyName("qwen3".into()),
                backend: crate::decoder::native::NATIVE_BACKEND,
            }
        )),
        "the config beside the container's name is read, and judged before any device"
    );
}

/// **A context longer than the model refuses the load**, before any device is
/// opened, and the refusal says both numbers. The admission asks for 4096. A
/// model of that many positions passes on to the device, which is not here.
///
/// Perturbation: judge it at the session's open alone, and the load goes on to
/// the device: an agent would load and fail at its first turn.
#[cfg(feature = "cuda")]
#[test]
fn a_context_past_the_models_positions_refuses_the_load() {
    let refused = |positions: u32| {
        let config = format!(
            r#"{{"model_type": "qwen2", "vocab_size": 300, "hidden_size": 8,
                "intermediate_size": 8, "num_hidden_layers": 1, "num_attention_heads": 2,
                "num_key_value_heads": 1, "max_position_embeddings": {positions},
                "sliding_window": 8, "max_window_layers": 1, "tie_word_embeddings": true,
                "rope_theta": 10000.0, "rms_norm_eps": 1e-6, "use_sliding_window": false,
                "hidden_act": "silu"}}"#
        );
        match native_refusal(&format!("positions-{positions}"), &config, QWEN2_FORM) {
            Some(AdmitRefusal::LoadFailed { detail }) => detail,
            other => panic!("{other:?}"),
        }
    };
    let short = refused(4095);
    assert!(
        short.contains("context of 4096") && short.contains("4095 positions"),
        "{short}"
    );
    let enough = refused(4096);
    assert!(!enough.contains("context of 4096"), "{enough}");
}

/// **SCL-3: an adapted load charges two contexts.** The device's charge
/// takes a second KV cache term, computed as the first, and the headroom is
/// added a second time as the stand-in for the second context's compute and
/// output buffers. A base-only load charges one context, as before.
///
/// Perturbation: drop the second cache term from `charged`, or the second
/// headroom from `room_headroom`, and this fails.
#[test]
fn an_adapted_load_charges_a_second_cache_and_the_headroom_twice() {
    let share = Share {
        weights: 10,
        output: 1,
        every_device: 2,
        cache: 100,
        adapter: 5,
    };
    assert_eq!(charged(&share, false), Some(118));
    assert_eq!(charged(&share, true), Some(218));
    assert_eq!(room_headroom(512, false), Some(512));
    assert_eq!(room_headroom(512, true), Some(1024));
    assert_eq!(room_headroom(u64::MAX, true), None);
    let full = Share {
        cache: u64::MAX,
        ..share
    };
    assert_eq!(charged(&full, true), None);
}

/// **SCL-3: a device that holds one context and not two refuses an adapted
/// load at load.** The room judgment is read with the adapted charge: free
/// memory enough for the first context and its headroom is short by the
/// second.
///
/// Perturbation: judge the adapted load with the base-only charge, and this
/// fails.
#[test]
fn a_device_that_holds_one_context_refuses_an_adapted_load() {
    use crate::devices::tests::Recording;
    let share = Share {
        weights: 1000,
        output: 0,
        every_device: 0,
        cache: 400,
        adapter: 50,
    };
    let headroom = 100;
    let one = charged(&share, false).unwrap() + room_headroom(headroom, false).unwrap();
    let mut query = Recording::uniform(1, 0);
    query.memory[0] = Some((one, 48 << 30));
    let devices = [DeviceOrdinal(0)];
    let planned = |adapted| Plan {
        division: None,
        shares: None,
        needs: vec![charged(&share, adapted).unwrap()],
        adapted,
    };
    assert_eq!(
        judge_room(&devices, &planned(false), headroom, &query),
        Ok(())
    );
    assert_eq!(
        judge_room(&devices, &planned(true), headroom, &query),
        Err(AdmitRefusal::DeviceRefused(
            devices::DeviceRefusal::NoRoom {
                ordinal: 0,
                free: one,
                needed: 1450 + 400 + 200,
                total: 48 << 30,
            }
        ))
    );
}

/// **The plan carries the adapter into the charge and the room judgment**
/// (SCL-3): on a dense layout an adapted plan's need is the base-only need
/// plus one more KV cache, and the plan marks itself adapted so the room
/// judgment adds the second headroom. On the fallback path the need is the
/// file's shard plus the whole adapter, with no cache term for either
/// context, and the plan is still marked adapted.
///
/// Perturbation: pass no adapter to `charged` in `plan`, or leave `adapted`
/// false on either path, and this fails.
#[test]
fn an_adapted_plan_charges_the_second_cache_and_marks_the_second_headroom() {
    let identity = crate::lora::Identity {
        sha256: "a".repeat(64),
        base_weights_hash: "b".repeat(64),
        scale: 1.0,
        alpha: None,
        targets: Default::default(),
        target_bytes: Default::default(),
        tensor_bytes: 50,
    };
    let devices = [DeviceOrdinal(0)];
    let fixture = dense_pair_artifact("adapted-plan");
    let layout = Layout::read(&[&fixture.path]).expect("the layout reads");
    let base = plan(Some(&layout), &devices, 4096, None, || Ok(1000)).expect("a plan");
    let adapted =
        plan(Some(&layout), &devices, 4096, Some(&identity), || Ok(1000)).expect("a plan");
    let cache = base.shares.as_ref().expect("a dense layout's shares")[0].cache;
    assert!(cache > 0, "the fixture holds a KV cache");
    assert_eq!(adapted.needs, [base.needs[0] + cache]);
    assert!(!base.adapted);
    assert!(adapted.adapted);

    let fallback = plan(
        None,
        &[DeviceOrdinal(0), DeviceOrdinal(1)],
        4096,
        Some(&identity),
        || Ok(1000),
    )
    .expect("a plan");
    assert_eq!(fallback.needs, [550, 550]);
    assert!(fallback.adapted);
}

/// **Each context of a load is made with the readout that the load elected**
/// (the adapter scale amendment's SCL-3, #808): the load's own, and one that
/// is made later at a scale. Read from the context the engine made, over a
/// model of one layer that runs on the host, so no card and no model file is
/// needed. The scale is `0`, which attaches nothing: this model has no adapter.
///
/// Perturbations: hand `false`, or `true`, to either open in place of the
/// election, and this fails.
#[cfg(feature = "gguf")]
#[test]
fn every_context_is_made_with_the_loads_readout() {
    use crate::room::tests::{Meta, gguf};
    let meta = [
        ("general.architecture", Meta::Text("qwen2")),
        ("general.file_type", Meta::U32(0)),
        ("tokenizer.ggml.model", Meta::Text("gpt2")),
        ("tokenizer.ggml.pre", Meta::Text("qwen2")),
        (
            "tokenizer.ggml.tokens",
            Meta::Texts(
                (0..32u8)
                    .map(|n| char::from(b'A' + n).to_string())
                    .collect(),
            ),
        ),
        ("tokenizer.ggml.merges", Meta::Texts(vec!["A B".into()])),
        ("qwen2.context_length", Meta::U32(64)),
        ("qwen2.embedding_length", Meta::U32(32)),
        ("qwen2.block_count", Meta::U32(1)),
        ("qwen2.feed_forward_length", Meta::U32(32)),
        ("qwen2.attention.head_count", Meta::U32(1)),
        ("qwen2.attention.layer_norm_rms_epsilon", Meta::F32(1e-6)),
    ];
    let square: &[u64] = &[32, 32];
    let tensors: &[(&str, &[u64], u32)] = &[
        ("token_embd.weight", square, 0),
        ("output_norm.weight", &[32], 0),
        ("blk.0.attn_norm.weight", &[32], 0),
        ("blk.0.attn_q.weight", square, 0),
        ("blk.0.attn_q.bias", &[32], 0),
        ("blk.0.attn_k.weight", square, 0),
        ("blk.0.attn_k.bias", &[32], 0),
        ("blk.0.attn_v.weight", square, 0),
        ("blk.0.attn_v.bias", &[32], 0),
        ("blk.0.attn_output.weight", square, 0),
        ("blk.0.ffn_norm.weight", &[32], 0),
        ("blk.0.ffn_gate.weight", square, 0),
        ("blk.0.ffn_down.weight", square, 0),
        ("blk.0.ffn_up.weight", square, 0),
    ];
    for elected in [true, false] {
        let fixture = written(
            &format!("readout-of-each-context-{elected}"),
            &gguf(&meta, tensors),
        );
        let mut pinned = crate::artifact::pin(&fixture.path).expect("the file pins");
        let header = crate::artifact::read_header(&mut pinned, crate::artifact::Reference::File)
            .expect("the header reads");
        let model = crate::decoder::gguf::host_only(&fixture.path).expect("the model loads");
        let resident = Resident {
            artifact: fixture.path.clone(),
            header,
            declaration: family::REGISTRY
                .iter()
                .find(|entry| entry.family == "qwen2")
                .expect("the entry"),
            generation_opener: family::qwen2::GENERATION_OPENER,
            devices: Vec::new(),
            weights_hash: WeightsHash(String::new()),
            readout: ReadoutElection(elected),
            surprisal_elected: false,
            placement: Placement {
                visible: String::new(),
                division: None,
                shares: None,
                needs: Vec::new(),
                input_bytes: None,
            },
            model: LoadedModel::Gguf(model),
        };
        let load = resident.open_session(64).expect("the load's context");
        assert_eq!(load.made_with().readout, elected, "the load's");
        let made = resident.open_scaled_session(64, 0.0);
        let later = made.expect("a context at a scale").session;
        assert_eq!(later.made_with().readout, elected, "one made later");
    }
}
