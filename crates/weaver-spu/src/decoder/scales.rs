//! **One context per scale**, per the adapter scale amendment SCL-3.
//!
//! A KV cache holds tokens computed at one scale, and the pinned engine
//! attaches an adapter per context without touching the cache, so a scale set
//! again on a live context would decode new tokens over keys and values
//! computed at the old one with no error to say so. This module holds the
//! session's contexts instead: the load's, at the declared scale, and at most
//! one more, each attached once at its scale before its first token and never
//! set again.
//!
//! **What a scale names.** `None` names the declared scale where an adapter is
//! resident and base-only where none is. A number names the context at that
//! scale, `0` and `-0` one context, the base model with no adapter attached.
//! A number where no adapter is resident refuses `ScaleWithoutAdapter`, and a
//! number below 0 or not finite refuses `SamplingOutOfRange` naming `Scale`.
//!
//! **The bound is two contexts, fixed in code**, and no context is dropped to
//! make room: a third distinct scale refuses `ScaleCacheBound`.
//!
//! **A context's failure is its own.** Making one fails at `create`, `attach`
//! or `prefix`, and a cut on one fails at `refill`. Each refuses
//! `ScaleCacheFailed` naming the stage, closes that context, and leaves the
//! load's context and the session standing. A failure on the load's context
//! stays the decode-engine failure it is today.
//!
//! **Release.** The fields drop in declaration order, the other context before
//! the load's, and the whole before the residency that owns the adapter and the
//! model (LORA-5).

use weaver_types::{
    ContextOpened, SamplingMember, ScaleStage, TokenRefusal, normalized_scale, scale_admitted,
    scale_key,
};

use super::backend::{DecodeFault, TokenId};
use super::session::{PlacementPosition, Session};

/// **The bound on a session's contexts**, per SCL-3: the load's and one more.
pub const SCALE_CONTEXTS: usize = 2;

/// **The scale a context attaches at** (SCL-3): its own, once, and at `0`
/// or `-0` nothing at all, the base model being a context with nothing
/// attached. `None`, a base-only load, attaches nothing. The engine reads
/// this and does not rely on its own drop of a zero scale.
pub fn attached_at(scale: Option<f32>) -> Option<f32> {
    scale.filter(|scale| scale_key(*scale) != scale_key(0.0))
}

/// A context made at a scale, its session not yet holding the identity
/// prefix, and the capture window's records of its making (SCL-3, SCL-4).
pub struct Made<'a> {
    pub session: Session<'a>,
    pub placement: Vec<String>,
}

/// Where making a context failed, and the engine's account of why.
#[derive(Debug)]
pub struct MakeFailure {
    pub stage: ScaleStage,
    pub fault: DecodeFault,
}

/// **The session's contexts, one per scale.**
pub struct Lanes<'a> {
    /// The context another scale opened, keyed by its normalized scale.
    /// Declared before `load` so it drops first.
    other: Option<(f32, Session<'a>)>,
    /// The context the load opened, at the declared scale.
    load: Session<'a>,
    /// The declared scale, `None` where no adapter is resident.
    declared: Option<f32>,
    /// The identity prefix, decoded into each new context alone.
    prefix: Vec<TokenId>,
    /// Whether the open's column ask stood, armed on each new context too.
    columns: bool,
}

impl<'a> Lanes<'a> {
    pub fn new(
        load: Session<'a>,
        declared: Option<f32>,
        prefix: Vec<TokenId>,
        columns: bool,
    ) -> Lanes<'a> {
        Lanes {
            other: None,
            load,
            declared,
            prefix,
            columns,
        }
    }

    /// The load's context.
    pub fn load(&self) -> &Session<'a> {
        &self.load
    }

    /// The load's context, to drive.
    pub fn load_mut(&mut self) -> &mut Session<'a> {
        &mut self.load
    }

    /// The declared scale, `None` for a base-only load.
    pub fn declared(&self) -> Option<f32> {
        self.declared
    }

    /// The identity prefix a new context holds alone.
    pub fn prefix(&self) -> &[TokenId] {
        &self.prefix
    }

    /// The scale of the other context, where one stands.
    pub fn other_scale(&self) -> Option<f32> {
        self.other.as_ref().map(|(scale, _)| *scale)
    }

    /// **A directive's scale, resolved** (SCL-2): `None` to the declared
    /// scale, or to `None` for a base-only load, and a number judged and
    /// normalized.
    pub fn resolve(&self, asked: Option<f32>) -> Result<Option<f32>, TokenRefusal> {
        let Some(scale) = asked else {
            return Ok(self.declared);
        };
        if self.declared.is_none() {
            return Err(TokenRefusal::ScaleWithoutAdapter);
        }
        if !scale_admitted(scale) {
            return Err(TokenRefusal::SamplingOutOfRange {
                member: SamplingMember::Scale,
            });
        }
        Ok(Some(normalized_scale(scale)))
    }

    /// Whether a resolved scale names the load's context.
    pub fn is_load(&self, resolved: Option<f32>) -> bool {
        match (resolved, self.declared) {
            (None, _) => true,
            (Some(scale), Some(declared)) => scale_key(scale) == scale_key(declared),
            (Some(_), None) => false,
        }
    }

    /// The context a resolved scale names, where it stands.
    pub fn session(&self, resolved: Option<f32>) -> Option<&Session<'a>> {
        if self.is_load(resolved) {
            return Some(&self.load);
        }
        let scale = resolved?;
        self.other
            .as_ref()
            .filter(|(other, _)| scale_key(*other) == scale_key(scale))
            .map(|(_, session)| session)
    }

    /// The context a resolved scale names, where it stands, to drive.
    pub fn session_mut(&mut self, resolved: Option<f32>) -> Option<&mut Session<'a>> {
        if self.is_load(resolved) {
            return Some(&mut self.load);
        }
        let scale = resolved?;
        self.other
            .as_mut()
            .filter(|(other, _)| scale_key(*other) == scale_key(scale))
            .map(|(_, session)| session)
    }

    /// **Whether a context at `scale` could be made**: the bound counts the
    /// load's context and the other, and refuses a third.
    pub fn room_for(&self, scale: f32) -> Result<(), TokenRefusal> {
        match &self.other {
            Some((other, _)) if scale_key(*other) != scale_key(scale) => {
                Err(TokenRefusal::ScaleCacheBound {
                    scale: normalized_scale(scale),
                })
            }
            _ => Ok(()),
        }
    }

    /// **What a measurement at a resolved scale reads** (SCL-2): the
    /// context's own account where it stands, and where it does not, the
    /// account a context made now would hold, the identity prefix alone at
    /// the load's capacity, with no context made. A scale past the bound
    /// refuses as the generation would.
    pub fn measure(
        &self,
        resolved: Option<f32>,
        keep: u64,
    ) -> Result<Result<PlacementPosition, DecodeFault>, TokenRefusal> {
        if let Some(session) = self.session(resolved) {
            return Ok(session.placement_position(keep));
        }
        let scale = resolved.expect("the load's context answers every unnumbered scale");
        self.room_for(scale)?;
        Ok(self
            .load
            .placement_position(0)
            .map(|load| PlacementPosition {
                resident: load.prefix_tokens,
                prefix_tokens: load.prefix_tokens,
                keep: load.prefix_tokens,
                capacity: load.capacity,
            }))
    }

    /// **The context a generation at a resolved scale runs on**, made where
    /// none stands (SCL-3), its opening returned so it crosses before the
    /// generation's stream. A generation the new context then cannot hold
    /// refuses there, after the opening, so the record holds the context
    /// whatever the generation does next.
    pub fn ensure(
        &mut self,
        resolved: Option<f32>,
        make: impl FnOnce(f32) -> Result<Made<'a>, MakeFailure>,
    ) -> Result<Option<ContextOpened>, (TokenRefusal, Option<DecodeFault>)> {
        if self.session(resolved).is_some() {
            return Ok(None);
        }
        let scale = resolved.expect("the load's context answers every unnumbered scale");
        self.open(scale, make).map(Some)
    }

    /// **The context a cut at a resolved scale acts on** (SCL-3), and
    /// whether it is the load's: a cut never makes a context, so a scale
    /// with none refuses `NoScaleContext`.
    pub fn cut(&mut self, resolved: Option<f32>) -> Result<(&mut Session<'a>, bool), TokenRefusal> {
        let on_load = self.is_load(resolved);
        match self.session_mut(resolved) {
            Some(session) => Ok((session, on_load)),
            None => Err(TokenRefusal::NoScaleContext {
                scale: resolved.expect("the load's context answers every unnumbered scale"),
            }),
        }
    }

    /// **Open the context at `scale`** (SCL-3): made by `make`, attached at
    /// its scale there, and the identity prefix alone decoded into it. A
    /// scale whose context stands, or the declared scale, is out of order. A
    /// failure at any stage closes the half-made context and refuses
    /// `ScaleCacheFailed` naming the stage, the session standing.
    pub fn open(
        &mut self,
        scale: f32,
        make: impl FnOnce(f32) -> Result<Made<'a>, MakeFailure>,
    ) -> Result<ContextOpened, (TokenRefusal, Option<DecodeFault>)> {
        let scale = normalized_scale(scale);
        if self.session(Some(scale)).is_some() {
            return Err((TokenRefusal::OutOfOrder, None));
        }
        self.room_for(scale).map_err(|refusal| (refusal, None))?;
        let failed = |stage, fault| (TokenRefusal::ScaleCacheFailed { scale, stage }, Some(fault));
        let Made {
            mut session,
            placement,
        } = make(scale).map_err(|failure| failed(failure.stage, failure.fault))?;
        // The half-made context closes with `session` on this path.
        session
            .open(&self.prefix)
            .map_err(|fault| failed(ScaleStage::Prefix, fault))?;
        if self.columns {
            session.ask_columns();
        }
        self.other = Some((scale, session));
        Ok(ContextOpened {
            scale,
            prefix: self.prefix.iter().map(|token| token.0).collect(),
            placement,
        })
    }

    /// **Close the context at `scale`**, as the replay's `CloseScale` asks
    /// (SCL-2): the declared scale is out of order, and a scale with no
    /// context refuses `NoScaleContext`.
    pub fn close(&mut self, scale: f32) -> Result<(), TokenRefusal> {
        let scale = normalized_scale(scale);
        if self.is_load(Some(scale)) {
            return Err(TokenRefusal::OutOfOrder);
        }
        match &self.other {
            Some((other, _)) if scale_key(*other) == scale_key(scale) => {
                self.other = None;
                Ok(())
            }
            _ => Err(TokenRefusal::NoScaleContext { scale }),
        }
    }

    /// **A cut failed on the context at `scale`, not the load's** (SCL-3):
    /// the context closes, its history gone, and the refusal names the
    /// `refill` stage.
    pub fn cut_failed(&mut self, scale: f32) -> TokenRefusal {
        let scale = normalized_scale(scale);
        if self
            .other
            .as_ref()
            .is_some_and(|(other, _)| scale_key(*other) == scale_key(scale))
        {
            self.other = None;
        }
        TokenRefusal::ScaleCacheFailed {
            scale,
            stage: ScaleStage::Refill,
        }
    }
}

#[cfg(test)]
mod tests;
