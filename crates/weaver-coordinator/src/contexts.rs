//! **The session's contexts as the harness keeps them**, per
//! `weaver-coordinator-Spec` section 6's context ports and the adapter scale
//! amendment SCL-3.
//!
//! The SPU holds one context for each scale the session uses, the load's at
//! the declared scale and at most one more. The harness keeps one fullness
//! pair for each, as that context's last answer carried it, `None` before the
//! context's first generation. The pairs are keyed by the resolved scale, so
//! a loop's `null` and the declared number written out name one pair, as they
//! name one context.
//!
//! **An answer's scale is already resolved**: the SPU names the number it ran
//! at, or `null` for a base-only load. **An ask's scale is not**: `null` names
//! the declared scale, and a number where no adapter is resident names no
//! context the harness can hold.

use std::collections::BTreeMap;

use weaver_types::{normalized_scale, scale_key};

/// A context's key: its resolved scale's bits, `None` for a base-only load's
/// one context.
type Key = Option<u32>;

/// A context as the harness holds it: its scale, the fullness pair its last
/// answer carried, `None` before its first generation, and the tokens of its
/// identity prefix, which no cut goes below.
#[derive(Debug)]
struct Held {
    scale: Option<f32>,
    pair: Option<(u64, u64)>,
    prefix: u64,
}

/// The session's contexts, the load's included, each with its fullness pair.
#[derive(Debug, Default)]
pub(crate) struct Contexts {
    /// The declared scale, `None` for a base-only load.
    declared: Option<f32>,
    /// The adapter the load attached, by artifact and digest, `None` for a
    /// base-only load. Every context's `model.context` names it.
    adapter: Option<weaver_trace::ContextAdapter>,
    /// The contexts the SPU reported, by key, each with its scale and the
    /// pair its last answer carried.
    open: BTreeMap<Key, Held>,
}

impl Contexts {
    /// The load's contexts once the Open answer stands: the load's own, at
    /// the declared scale, before any generation.
    pub(crate) fn load(
        declared: Option<f32>,
        adapter: Option<weaver_trace::ContextAdapter>,
    ) -> Contexts {
        let declared = declared.map(normalized_scale);
        let mut open = BTreeMap::new();
        let held = Held {
            scale: declared,
            pair: None,
            prefix: 0,
        };
        open.insert(declared.map(scale_key), held);
        Contexts {
            declared,
            adapter,
            open,
        }
    }

    /// **The load's contexts from the Open answer it validated**
    /// (`weaver-coordinator-Spec` section 6): the measurement's `adapter`, which
    /// `open_evidence` has already held to `null` or the closed object
    /// `artifact`, `sha256`, `scale`, the scale narrowing to a finite f32.
    pub(crate) fn from_open(opened: &weaver_types::Opened) -> Contexts {
        let adapter = serde_json::from_str::<serde_json::Value>(opened.measurement.get())
            .ok()
            .and_then(|measurement| {
                let adapter = measurement.get("adapter")?;
                Some((
                    adapter.get("scale")?.as_f64()? as f32,
                    weaver_trace::ContextAdapter {
                        artifact: adapter.get("artifact")?.as_str()?.to_owned(),
                        sha256: adapter.get("sha256")?.as_str()?.to_owned(),
                    },
                ))
            });
        let mut contexts = match adapter {
            Some((scale, adapter)) => Contexts::load(Some(scale), Some(adapter)),
            None => Contexts::load(None, None),
        };
        contexts.set_prefix(opened.prefix_tokens);
        contexts
    }

    /// The tokens of the load's identity prefix, once the Open answer told them.
    pub(crate) fn set_prefix(&mut self, prefix: u64) {
        for held in self.open.values_mut() {
            held.prefix = prefix;
        }
    }

    /// **The load's `model.context`** (`weaver-trace-Spec` section 3): the
    /// declared scale and the adapter's identity alone, no prefix and no
    /// placement.
    pub(crate) fn load_context(&self) -> weaver_trace::ModelContext {
        weaver_trace::ModelContext {
            scale: self.declared,
            adapter: self.adapter.clone(),
            prefix: None,
            placement: None,
        }
    }

    /// The adapter the load attached, `None` for a base-only load.
    pub(crate) fn adapter(&self) -> Option<&weaver_trace::ContextAdapter> {
        self.adapter.as_ref()
    }

    /// An ask's scale as a key: `null` names the declared scale's context,
    /// and a number names its own, or nothing where no adapter is resident.
    fn asked(&self, scale: Option<f32>) -> Option<Key> {
        match scale {
            None => Some(self.declared.map(scale_key)),
            Some(_) if self.declared.is_none() => None,
            Some(scale) => Some(Some(scale_key(normalized_scale(scale)))),
        }
    }

    /// An answer's scale as a key, already resolved by the SPU.
    fn answered(scale: Option<f32>) -> Key {
        scale.map(|scale| scale_key(normalized_scale(scale)))
    }

    /// **The fullness read at an ask's scale** (the context ports): the
    /// context's pair as its last answer carried it, `None` before its first
    /// generation, for a scale with no context, and for a number where no
    /// adapter is resident.
    pub(crate) fn fullness(&self, scale: Option<f32>) -> Option<(u64, u64)> {
        self.open
            .get(&self.asked(scale)?)
            .and_then(|held| held.pair)
    }

    /// **The tokens of the identity prefix of the context at an ask's scale**,
    /// as the SPU's Open or its `ScaleOpened` told them, 0 for a scale with no
    /// context. A context whose resident count is this holds nothing of the
    /// conversation.
    pub(crate) fn prefix(&self, scale: Option<f32>) -> u64 {
        self.asked(scale)
            .and_then(|key| self.open.get(&key))
            .map_or(0, |held| held.prefix)
    }

    /// A context the SPU reported opening at `scale` over a prefix of `prefix`
    /// tokens, before any generation.
    pub(crate) fn opened(&mut self, scale: f32, prefix: u64) {
        let scale = normalized_scale(scale);
        self.open.entry(Some(scale_key(scale))).or_insert(Held {
            scale: Some(scale),
            pair: None,
            prefix,
        });
    }

    /// A generation answered at `scale` with its context's counts.
    pub(crate) fn generated(&mut self, scale: Option<f32>, pair: (u64, u64)) {
        let scale = scale.map(normalized_scale);
        self.open
            .entry(Self::answered(scale))
            .or_insert(Held {
                scale,
                pair: None,
                prefix: 0,
            })
            .pair = Some(pair);
    }

    /// A cut confirmed at `scale`: the context's resident count follows it,
    /// its capacity standing. A context before its first generation has no
    /// pair to move.
    pub(crate) fn cut(&mut self, scale: Option<f32>, resident_after: u64) {
        if let Some(held) = self.open.get_mut(&Self::answered(scale))
            && let Some((resident, _)) = &mut held.pair
        {
            *resident = resident_after;
        }
    }

    /// **The context at `scale` closed** (SCL-3, a cut that failed on another
    /// context): its pair is dropped with it. The load's context is never
    /// dropped here.
    pub(crate) fn closed(&mut self, scale: f32) {
        let key = Some(scale_key(normalized_scale(scale)));
        if key != self.declared.map(scale_key) {
            self.open.remove(&key);
        }
    }

    /// The scales of the contexts beside the load's, in key order.
    pub(crate) fn others(&self) -> Vec<f32> {
        let load = self.declared.map(scale_key);
        self.open
            .iter()
            .filter(|(key, _)| **key != load)
            .filter_map(|(_, held)| held.scale)
            .collect()
    }
}

/// **A new context's `model.context`** (`weaver-trace-Spec` section 3): its
/// scale, the load's adapter, the identity prefix's identifiers and the
/// capture window's records for it, spliced as the SPU's own account.
pub(crate) fn opened_context(
    contexts: &Contexts,
    opened: &weaver_types::ContextOpened,
) -> Result<weaver_trace::ModelContext, serde_json::Error> {
    let placement =
        serde_json::value::RawValue::from_string(serde_json::to_string(&opened.placement)?)?;
    Ok(weaver_trace::ModelContext {
        scale: Some(normalized_scale(opened.scale)),
        adapter: contexts.adapter().cloned(),
        prefix: Some(opened.prefix.clone()),
        placement: Some(placement),
    })
}

#[cfg(test)]
impl Contexts {
    /// A base-only load whose one context stands at `pair`.
    pub(crate) fn standing(pair: (u64, u64)) -> Contexts {
        let mut contexts = Contexts::load(None, None);
        contexts.generated(None, pair);
        contexts
    }
}

#[cfg(test)]
mod tests;
