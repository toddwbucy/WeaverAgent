use super::*;

fn adapter() -> Option<weaver_trace::ContextAdapter> {
    Some(weaver_trace::ContextAdapter {
        artifact: "/models/adapter.gguf".into(),
        sha256: "a".repeat(64),
    })
}

/// **SCL-3: the harness answers `fullness` per scale.** `None` before a
/// context's first generation, and a loop's `null` and the declared number
/// written out read one pair.
///
/// Perturbation: key the pairs by the ask's argument rather than its
/// resolved scale, or keep one pair for every context, and this fails.
#[test]
fn fullness_is_kept_per_context_and_null_names_the_declared_one() {
    let mut contexts = Contexts::load(Some(1.0), adapter());
    assert_eq!(contexts.fullness(None), None);
    contexts.generated(Some(1.0), (40, 512));
    assert_eq!(contexts.fullness(None), Some((40, 512)));
    assert_eq!(contexts.fullness(Some(1.0)), Some((40, 512)));
    assert_eq!(contexts.fullness(Some(0.5)), None);

    contexts.opened(0.5, 9);
    assert_eq!(contexts.fullness(Some(0.5)), None);
    contexts.generated(Some(0.5), (20, 512));
    assert_eq!(contexts.fullness(Some(0.5)), Some((20, 512)));
    assert_eq!(contexts.fullness(None), Some((40, 512)));
    assert_eq!(
        contexts.prefix(Some(0.5)),
        9,
        "a generation keeps the prefix"
    );
    assert_eq!(contexts.prefix(Some(0.25)), 0, "no context at the scale");
    assert_eq!(contexts.others(), vec![0.5]);
}

/// **A base-only load holds one context**: its pair answers `null`, and a
/// number, `0` included, names nothing.
#[test]
fn a_base_only_load_answers_null_alone() {
    let mut contexts = Contexts::load(None, None);
    contexts.generated(None, (9, 64));
    assert_eq!(contexts.fullness(None), Some((9, 64)));
    assert_eq!(contexts.fullness(Some(0.0)), None);
    assert_eq!(contexts.fullness(Some(1.0)), None);
    assert!(contexts.others().is_empty());
}

/// **SCL-3: 0 and -0 are one context.**
#[test]
fn zero_and_negative_zero_name_one_pair() {
    let mut contexts = Contexts::load(Some(1.0), adapter());
    contexts.generated(Some(-0.0), (5, 64));
    assert_eq!(contexts.fullness(Some(0.0)), Some((5, 64)));
    assert_eq!(contexts.others(), vec![0.0]);
    assert!(contexts.others()[0].is_sign_positive());
}

/// **SCL-3: a cut moves its own context's count, and a context that closes
/// takes its pair with it.** The load's context is never dropped.
///
/// Perturbation: move every pair on a cut, or keep the pair of a closed
/// context, and this fails.
#[test]
fn a_cut_moves_its_context_and_a_closed_context_drops_its_pair() {
    let mut contexts = Contexts::load(Some(1.0), adapter());
    contexts.generated(Some(1.0), (40, 512));
    contexts.generated(Some(0.5), (20, 512));
    contexts.cut(Some(0.5), 7);
    assert_eq!(contexts.fullness(Some(0.5)), Some((7, 512)));
    assert_eq!(contexts.fullness(None), Some((40, 512)));
    contexts.closed(0.5);
    assert_eq!(contexts.fullness(Some(0.5)), None);
    assert!(contexts.others().is_empty());
    contexts.closed(1.0);
    assert_eq!(contexts.fullness(None), Some((40, 512)));
}

fn opened(adapter: serde_json::Value) -> weaver_types::Opened {
    let raw = |value: serde_json::Value| {
        serde_json::value::RawValue::from_string(value.to_string()).unwrap()
    };
    weaver_types::Opened {
        session: weaver_types::SessionId("session".into()),
        prefix_tokens: 1,
        capacity: 99,
        generation_limit: 7,
        terminal_tokens: 1,
        request: raw(serde_json::json!({ "rendered": "r", "template": "t" })),
        measurement: raw(serde_json::json!({
            "model": "m", "weights_hash": "h", "adapter": adapter, "engine": null,
            "device": null, "prefix_token_ids": [7],
            "blocks": [{ "label": "identity-prefix", "start": 0, "end": 1 }],
        })),
    }
}

/// **The harness learns the declared scale from the Open answer's
/// `adapter`** (`weaver-coordinator-Spec` section 6), and the load's
/// `model.context` carries it with the adapter's identity alone.
///
/// Perturbation: read the declared scale as `None` whatever the answer
/// says, and the adapted load's `null` names no pair and its record names
/// no scale, and this fails.
#[test]
fn the_declared_scale_is_the_open_answers_and_the_loads_context_names_it() {
    let sha256 = "b".repeat(64);
    let mut adapted = Contexts::from_open(&opened(serde_json::json!({
        "artifact": "/models/a.gguf", "sha256": sha256, "scale": 0.5,
    })));
    adapted.generated(Some(0.5), (11, 99));
    assert_eq!(adapted.fullness(None), Some((11, 99)));
    assert_eq!(adapted.prefix(None), 1, "the Open answer's prefix");
    let context = adapted.load_context();
    assert_eq!(context.scale, Some(0.5));
    assert_eq!(
        context.adapter,
        Some(weaver_trace::ContextAdapter {
            artifact: "/models/a.gguf".into(),
            sha256: sha256.clone(),
        })
    );
    assert!(context.prefix.is_none() && context.placement.is_none());

    let base = Contexts::from_open(&opened(serde_json::Value::Null));
    let context = base.load_context();
    assert_eq!((context.scale, context.adapter), (None, None));
}

/// **A new context's `model.context` carries its scale, the load's
/// adapter, its prefix and its placement records**, the scale never `-0`.
#[test]
fn a_new_contexts_record_carries_its_prefix_and_placement() {
    let contexts = Contexts::load(Some(1.0), adapter());
    let opened = weaver_types::ContextOpened {
        scale: -0.0,
        prefix: vec![7, 8, 9],
        placement: vec!["a record".into()],
    };
    let context = opened_context(&contexts, &opened).unwrap();
    assert!(context.scale.unwrap().is_sign_positive());
    assert_eq!(context.adapter, adapter());
    assert_eq!(context.prefix, Some(vec![7, 8, 9]));
    assert_eq!(context.placement.unwrap().get(), r#"["a record"]"#);
}
