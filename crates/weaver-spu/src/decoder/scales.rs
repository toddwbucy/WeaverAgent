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
    ContextOpened, SamplingMember, ScaleStage, TokenAnswer, TokenRefusal, normalized_scale,
    scale_admitted, scale_key,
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

/// **A directive's scale once judged** (SCL-2): `None` for a base-only
/// load, or the normalized number naming a context. Only
/// [`Lanes::resolve`] makes one, so every call that reaches a context has
/// had its scale judged, and a directive that skips the judgment does not
/// compile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resolved(Option<f32>);

impl Resolved {
    /// The scale as the wire and the record carry it.
    pub fn scale(self) -> Option<f32> {
        self.0
    }
}

/// **A cut that did not answer its counts** (SCL-3).
#[derive(Debug)]
pub enum CutFailure {
    /// Refused, the session standing. The engine's account, where there is
    /// one, goes to the operator's channel beside the refusal.
    Refused(TokenRefusal, Option<DecodeFault>),
    /// The load's context failed, and the session it held closes.
    Closed(DecodeFault),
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
            declared: declared.map(normalized_scale),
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

    /// The declared scale, normalized, `None` for a base-only load.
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
    pub fn resolve(&self, asked: Option<f32>) -> Result<Resolved, TokenRefusal> {
        let Some(scale) = asked else {
            return Ok(Resolved(self.declared));
        };
        if self.declared.is_none() {
            return Err(TokenRefusal::ScaleWithoutAdapter);
        }
        if !scale_admitted(scale) {
            return Err(TokenRefusal::SamplingOutOfRange {
                member: SamplingMember::Scale,
            });
        }
        Ok(Resolved(Some(normalized_scale(scale))))
    }

    /// Whether a resolved scale names the load's context.
    pub fn is_load(&self, resolved: Resolved) -> bool {
        match (resolved.0, self.declared) {
            (None, _) => true,
            (Some(scale), Some(declared)) => scale_key(scale) == scale_key(declared),
            (Some(_), None) => false,
        }
    }

    /// The context a resolved scale names, where it stands.
    pub fn session(&self, resolved: Resolved) -> Option<&Session<'a>> {
        if self.is_load(resolved) {
            return Some(&self.load);
        }
        let scale = resolved.0?;
        self.other
            .as_ref()
            .filter(|(other, _)| scale_key(*other) == scale_key(scale))
            .map(|(_, session)| session)
    }

    /// The context a resolved scale names, where it stands, to drive.
    pub fn session_mut(&mut self, resolved: Resolved) -> Option<&mut Session<'a>> {
        if self.is_load(resolved) {
            return Some(&mut self.load);
        }
        let scale = resolved.0?;
        self.other
            .as_mut()
            .filter(|(other, _)| scale_key(*other) == scale_key(scale))
            .map(|(_, session)| session)
    }

    /// **Whether a context at `scale` could be made**: the bound counts the
    /// load's context and the other, and refuses a third.
    fn room_for(&self, scale: f32) -> Result<(), TokenRefusal> {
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
        resolved: Resolved,
        keep: u64,
    ) -> Result<Result<PlacementPosition, DecodeFault>, TokenRefusal> {
        if let Some(session) = self.session(resolved) {
            return Ok(session.placement_position(keep));
        }
        let scale = resolved
            .0
            .expect("the load's context answers every unnumbered scale");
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
        resolved: Resolved,
        make: impl FnOnce(f32) -> Result<Made<'a>, MakeFailure>,
    ) -> Result<Option<ContextOpened>, (TokenRefusal, Option<DecodeFault>)> {
        if self.session(resolved).is_some() {
            return Ok(None);
        }
        let scale = resolved
            .0
            .expect("the load's context answers every unnumbered scale");
        self.open(scale, make).map(Some)
    }

    /// **Whether a re-feed's context stands** (SCL-2): a re-feed runs on the
    /// context its scale names and never makes one, the replay opening a
    /// context with `OpenScale`, so a scale with none refuses
    /// `NoScaleContext`.
    pub fn standing(&self, resolved: Resolved) -> Result<(), TokenRefusal> {
        match self.session(resolved) {
            Some(_) => Ok(()),
            None => Err(TokenRefusal::NoScaleContext {
                scale: resolved
                    .0
                    .expect("the load's context answers every unnumbered scale"),
            }),
        }
    }

    /// **The context a cut at a resolved scale acts on** (SCL-3), and
    /// whether it is the load's: a cut never makes a context, so a scale
    /// with none refuses `NoScaleContext`.
    fn cut(&mut self, resolved: Resolved) -> Result<(&mut Session<'a>, bool), TokenRefusal> {
        self.standing(resolved)?;
        let on_load = self.is_load(resolved);
        let session = self
            .session_mut(resolved)
            .expect("a standing context is reached");
        Ok((session, on_load))
    }

    /// **A flush at the scale a directive names** (SCL-2, SCL-3): the scale
    /// judged, the context it names cut to `keep`, and both counts answered
    /// from the session with the resolved scale. A failure on another
    /// context closes that context alone and refuses `ScaleCacheFailed` at
    /// `refill`. A failure on the load's context closes the session, which
    /// this process cannot restore to its fixed outcome.
    pub fn flush(&mut self, scale: Option<f32>, keep: u64) -> Result<TokenAnswer, CutFailure> {
        let resolved = self
            .resolve(scale)
            .map_err(|refusal| CutFailure::Refused(refusal, None))?;
        let (session, on_load) = self
            .cut(resolved)
            .map_err(|refusal| CutFailure::Refused(refusal, None))?;
        let resident_before = session.resident_len() as u64;
        // Saturating, not truncating: a keep past the platform's range must
        // stay large so the session's upper clamp cuts nothing, where a
        // truncation could cut more than asked.
        let keep = usize::try_from(keep).unwrap_or(usize::MAX);
        let outcome = session.flush(keep).map(|()| session.resident_len() as u64);
        match outcome {
            // Both counts from the one authority, per the decode contract:
            // the harness authors the record's flush event from exactly them.
            Ok(resident_after) => Ok(TokenAnswer::Flushed {
                resident_before,
                resident_after,
                scale: resolved.0,
            }),
            Err(fault) => Err(self.cut_fault(resolved, on_load, fault)),
        }
    }

    /// **An elision at the scale a directive names** (SCL-2, SCL-3), the
    /// asked span kept whole and only the judged copy narrowed. Saturating
    /// for the reason the flush's keep saturates, and in the direction that
    /// refuses rather than the one that removes: a bound past the platform's
    /// range stays large, so a span naming it fails the resident check
    /// instead of wrapping onto a region that exists. An unremovable span is
    /// a refusal naming the span as it arrived, the session as the directive
    /// found it, and a failure partway is a flush's.
    pub fn elide(
        &mut self,
        scale: Option<f32>,
        from: u64,
        to: u64,
    ) -> Result<TokenAnswer, CutFailure> {
        let resolved = self
            .resolve(scale)
            .map_err(|refusal| CutFailure::Refused(refusal, None))?;
        let (session, on_load) = self
            .cut(resolved)
            .map_err(|refusal| CutFailure::Refused(refusal, None))?;
        let judged_from = usize::try_from(from).unwrap_or(usize::MAX);
        let judged_to = usize::try_from(to).unwrap_or(usize::MAX);
        match session.elide(judged_from, judged_to) {
            // Both counts from the one authority, and no span: the harness
            // named it and writes the record's `elision` event from its own
            // ask, per the decode contract's rule that each party writes what
            // it is the authority on.
            Ok((resident_before, resident_after)) => Ok(TokenAnswer::Elided {
                resident_before: resident_before as u64,
                resident_after: resident_after as u64,
                scale: resolved.0,
            }),
            // **An unremovable span is a refusal and the session stands**,
            // where this parts company with the flush: the ask was
            // answerable and wrong rather than the session being unwell.
            Err(DecodeFault::UnremovableSpan {
                prefix, resident, ..
            }) => Err(CutFailure::Refused(
                TokenRefusal::UnremovableSpan {
                    from,
                    to,
                    prefix,
                    resident,
                },
                None,
            )),
            Err(fault) => Err(self.cut_fault(resolved, on_load, fault)),
        }
    }

    /// A cut's engine failure: on another context it closes that context
    /// alone, and on the load's it closes the session.
    fn cut_fault(&mut self, resolved: Resolved, on_load: bool, fault: DecodeFault) -> CutFailure {
        if on_load {
            return CutFailure::Closed(fault);
        }
        let scale = resolved.0.expect("another context has a number");
        CutFailure::Refused(self.cut_failed(scale), Some(fault))
    }

    /// **`OpenScale`** (SCL-2): the replay's number judged as a generation's
    /// scale is, then the context opened.
    pub fn open_scale(
        &mut self,
        scale: f32,
        make: impl FnOnce(f32) -> Result<Made<'a>, MakeFailure>,
    ) -> Result<ContextOpened, (TokenRefusal, Option<DecodeFault>)> {
        let resolved = self
            .resolve(Some(scale))
            .map_err(|refusal| (refusal, None))?;
        self.open(resolved.0.expect("a number resolves to a number"), make)
    }

    /// **`CloseScale`** (SCL-2): the replay's number judged, then the
    /// context closed, the closed scale answered normalized.
    pub fn close_scale(&mut self, scale: f32) -> Result<f32, TokenRefusal> {
        let scale = self
            .resolve(Some(scale))?
            .0
            .expect("a number resolves to a number");
        self.close(scale).map(|()| scale)
    }

    /// **Open the context at `scale`** (SCL-3): made by `make`, attached at
    /// its scale there, and the identity prefix alone decoded into it. A
    /// scale whose context stands, or the declared scale, is out of order. A
    /// failure at any stage closes the half-made context and refuses
    /// `ScaleCacheFailed` naming the stage, the session standing.
    fn open(
        &mut self,
        scale: f32,
        make: impl FnOnce(f32) -> Result<Made<'a>, MakeFailure>,
    ) -> Result<ContextOpened, (TokenRefusal, Option<DecodeFault>)> {
        let scale = normalized_scale(scale);
        if self.session(Resolved(Some(scale))).is_some() {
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
    fn close(&mut self, scale: f32) -> Result<(), TokenRefusal> {
        let scale = normalized_scale(scale);
        if self.is_load(Resolved(Some(scale))) {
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
    fn cut_failed(&mut self, scale: f32) -> TokenRefusal {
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
