use super::*;

use std::cell::RefCell;
use std::rc::Rc;

use crate::decoder::backend::{Backend, FlushMechanism};

/// What each context's double saw: the tokens decoded into it and whether
/// it was closed, keyed by the scale it was made at.
#[derive(Default)]
struct Seen {
    decoded: Vec<(Option<f32>, Vec<TokenId>)>,
    closed: Vec<Option<f32>>,
    dropped: Vec<Option<f32>>,
    holds: Vec<Option<f32>>,
    fail_prefix: bool,
    /// Fail every cut's truncation and re-establishment, on the context at
    /// this scale alone.
    fail_cut: Option<Option<f32>>,
}

struct Double(Option<f32>, Rc<RefCell<Seen>>);

impl Drop for Double {
    fn drop(&mut self) {
        self.1.borrow_mut().dropped.push(self.0);
    }
}

impl Backend for Double {
    fn decode_at(&mut self, tokens: &[TokenId], _position: usize) -> Result<(), DecodeFault> {
        let mut seen = self.1.borrow_mut();
        seen.decoded.push((self.0, tokens.to_vec()));
        if seen.fail_prefix && self.0.is_some_and(|scale| scale != 1.0) {
            return Err(DecodeFault::Engine {
                detail: "scripted".into(),
            });
        }
        Ok(())
    }
    fn distribution(&self) -> Result<&[f32], DecodeFault> {
        Ok(&[1.0])
    }
    fn sample(&mut self) -> Result<TokenId, DecodeFault> {
        Ok(TokenId(0))
    }
    fn reseed(
        &mut self,
        _seed: u64,
        _sampling: &crate::sampling::Sampling,
        _window: &[TokenId],
    ) -> Result<(), DecodeFault> {
        Ok(())
    }
    fn truncate_to(&mut self, _position: usize) -> Result<(), DecodeFault> {
        self.cut()
    }
    fn reestablish(&mut self) -> Result<(), DecodeFault> {
        self.cut()
    }
    fn close(&mut self) {
        self.1.borrow_mut().closed.push(self.0);
    }
    fn hold_columns(&mut self, hold: bool) {
        if hold {
            self.1.borrow_mut().holds.push(self.0);
        }
    }
}

impl Double {
    fn cut(&self) -> Result<(), DecodeFault> {
        if self.1.borrow().fail_cut == Some(self.0) {
            return Err(DecodeFault::Engine {
                detail: "scripted cut".into(),
            });
        }
        Ok(())
    }
}

fn session<'a>(scale: Option<f32>, seen: &Rc<RefCell<Seen>>) -> Session<'a> {
    Session::new(
        Box::new(Double(scale, seen.clone())),
        64,
        FlushMechanism::TruncateToPosition,
        false,
    )
}

const PREFIX: [TokenId; 3] = [TokenId(7), TokenId(8), TokenId(9)];

fn adapted(seen: &Rc<RefCell<Seen>>) -> Lanes<'static> {
    let mut load = session(Some(1.0), seen);
    load.open(&PREFIX).unwrap();
    Lanes::new(load, Some(1.0), PREFIX.to_vec(), false)
}

fn maker(seen: &Rc<RefCell<Seen>>) -> impl FnOnce(f32) -> Result<Made<'static>, MakeFailure> + '_ {
    move |scale| {
        Ok(Made {
            session: session(Some(scale), seen),
            placement: vec![format!("placed at {scale}")],
        })
    }
}

#[test]
fn a_null_scale_names_the_declared_context_and_a_number_is_judged() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let lanes = adapted(&seen);
    assert_eq!(lanes.resolve(None).map(Resolved::scale), Ok(Some(1.0)));
    assert_eq!(
        lanes.resolve(Some(-0.0)).map(Resolved::scale),
        Ok(Some(0.0))
    );
    assert!(
        lanes
            .resolve(Some(-0.0))
            .unwrap()
            .scale()
            .unwrap()
            .is_sign_positive()
    );
    for refused in [-0.5, f32::NAN, f32::INFINITY, -1.0] {
        assert_eq!(
            lanes.resolve(Some(refused)),
            Err(TokenRefusal::SamplingOutOfRange {
                member: SamplingMember::Scale
            }),
            "{refused}"
        );
    }
    assert!(lanes.is_load(Resolved(Some(1.0))));
    assert!(lanes.is_load(Resolved(None)));
    assert!(!lanes.is_load(Resolved(Some(0.0))));

    let mut base = session(None, &seen);
    base.open(&PREFIX).unwrap();
    let base = Lanes::new(base, None, PREFIX.to_vec(), false);
    assert_eq!(base.resolve(None).map(Resolved::scale), Ok(None));
    // `0` included: with no adapter resident no number names a context.
    for asked in [0.0, 1.0] {
        assert_eq!(
            base.resolve(Some(asked)),
            Err(TokenRefusal::ScaleWithoutAdapter)
        );
    }
}

#[test]
fn a_new_context_holds_the_identity_prefix_alone_and_reports_its_opening() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let mut lanes = adapted(&seen);
    seen.borrow_mut().decoded.clear();
    let opened = lanes.open(0.5, maker(&seen)).unwrap();
    assert_eq!(opened.scale, 0.5);
    assert_eq!(opened.prefix, vec![7, 8, 9]);
    assert_eq!(opened.placement, vec!["placed at 0.5".to_string()]);
    assert_eq!(seen.borrow().decoded, vec![(Some(0.5), PREFIX.to_vec())]);
    assert_eq!(lanes.other_scale(), Some(0.5));
    assert_eq!(
        lanes.session(Resolved(Some(0.5))).unwrap().resident_len(),
        3
    );
    // The same scale again, or the declared one, is out of order.
    assert_eq!(
        lanes.open(0.5, maker(&seen)).unwrap_err().0,
        TokenRefusal::OutOfOrder
    );
    assert_eq!(
        lanes.open(1.0, maker(&seen)).unwrap_err().0,
        TokenRefusal::OutOfOrder
    );
}

#[test]
fn a_third_scale_refuses_the_bound_and_drops_no_context() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let mut lanes = adapted(&seen);
    lanes.open(0.0, maker(&seen)).unwrap();
    let made = std::cell::Cell::new(false);
    let refused = lanes
        .open(0.5, |scale| {
            made.set(true);
            maker(&seen)(scale)
        })
        .unwrap_err();
    assert_eq!(refused.0, TokenRefusal::ScaleCacheBound { scale: 0.5 });
    assert!(!made.get(), "the bound refuses before a context is made");
    assert_eq!(lanes.other_scale(), Some(0.0));
    assert!(seen.borrow().closed.is_empty());
    assert_eq!(lanes.room_for(0.0), Ok(()));
    assert_eq!(
        lanes.room_for(2.0),
        Err(TokenRefusal::ScaleCacheBound { scale: 2.0 })
    );
}

#[test]
fn a_context_that_fails_to_open_names_its_stage_and_leaves_the_load_standing() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let mut lanes = adapted(&seen);
    for stage in [ScaleStage::Create, ScaleStage::Attach] {
        let refused = lanes
            .open(0.5, |_| {
                Err(MakeFailure {
                    stage,
                    fault: DecodeFault::Engine {
                        detail: "scripted".into(),
                    },
                })
            })
            .unwrap_err();
        assert_eq!(
            refused.0,
            TokenRefusal::ScaleCacheFailed { scale: 0.5, stage }
        );
        assert!(refused.1.is_some());
    }
    seen.borrow_mut().fail_prefix = true;
    let refused = lanes.open(0.5, maker(&seen)).unwrap_err();
    assert_eq!(
        refused.0,
        TokenRefusal::ScaleCacheFailed {
            scale: 0.5,
            stage: ScaleStage::Prefix
        }
    );
    // The half-made context was released with its session, and nothing
    // stands at the scale; the load's context is untouched and still serves.
    assert_eq!(seen.borrow().dropped, vec![Some(0.5)]);
    assert_eq!(lanes.other_scale(), None);
    assert_eq!(lanes.load().resident_len(), 3);
}

#[test]
fn close_and_a_failed_cut_drop_only_the_other_context() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let mut lanes = adapted(&seen);
    assert_eq!(lanes.close(1.0), Err(TokenRefusal::OutOfOrder));
    assert_eq!(
        lanes.close(0.5),
        Err(TokenRefusal::NoScaleContext { scale: 0.5 })
    );
    lanes.open(0.5, maker(&seen)).unwrap();
    assert_eq!(lanes.close(0.5), Ok(()));
    assert_eq!(lanes.other_scale(), None);
    assert_eq!(seen.borrow().dropped, vec![Some(0.5)]);
    lanes.open(0.25, maker(&seen)).unwrap();
    assert_eq!(
        lanes.cut_failed(0.25),
        TokenRefusal::ScaleCacheFailed {
            scale: 0.25,
            stage: ScaleStage::Refill
        }
    );
    assert_eq!(lanes.other_scale(), None);
    assert_eq!(seen.borrow().dropped, vec![Some(0.5), Some(0.25)]);
    // A third scale has room again once the other context is gone.
    assert_eq!(lanes.room_for(3.0), Ok(()));
    assert_eq!(lanes.load().resident_len(), 3);
}

#[test]
fn the_other_context_is_released_before_the_loads() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let mut lanes = adapted(&seen);
    lanes.open(0.5, maker(&seen)).unwrap();
    drop(lanes);
    assert_eq!(seen.borrow().dropped, vec![Some(0.5), Some(1.0)]);
}

fn sized<'a>(scale: Option<f32>, seen: &Rc<RefCell<Seen>>, capacity: usize) -> Session<'a> {
    Session::new(
        Box::new(Double(scale, seen.clone())),
        capacity,
        FlushMechanism::TruncateToPosition,
        false,
    )
}

/// One generation on a context: the delta appended, token 0 drawn, which
/// is the terminator, made resident.
fn generate(session: &mut Session<'_>, delta: &[TokenId]) -> Result<(), DecodeFault> {
    use crate::decoder::session::{NeverCancels, PositionedSinks, SamplerBuild, StopCondition};
    session
        .append_and_generate(
            delta,
            &StopCondition {
                stop_tokens: vec![TokenId(0)],
                terminator: TokenId(0),
                max_tokens: 4,
            },
            &mut NeverCancels,
            &mut |_| {},
            PositionedSinks {
                field: None,
                on_column: &mut |_, _| {},
            },
            SamplerBuild {
                seed: 3,
                sampling: crate::sampling::Sampling {
                    temperature: 0.7,
                    top_k: 40,
                    top_p: 0.95,
                    repetition_penalty: 1.1,
                    repetition_window: 8,
                    seed: 0,
                },
            },
        )
        .map(|_| ())
}

/// A maker that counts its calls.
fn counted<'s>(
    seen: &'s Rc<RefCell<Seen>>,
    made: &'s std::cell::Cell<usize>,
    capacity: usize,
) -> impl FnOnce(f32) -> Result<Made<'static>, MakeFailure> + 's {
    move |scale| {
        made.set(made.get() + 1);
        Ok(Made {
            session: sized(Some(scale), seen, capacity),
            placement: Vec::new(),
        })
    }
}

/// **SCL-3: one context per scale, each keeping its own history.** The
/// declared scale, then 0.5, then the declared scale again: one context is
/// made, at 0.5, and the third generation continues the load's resident
/// count rather than the 0.5 context's.
///
/// Perturbation: share the load's context for another scale in
/// `Lanes::session`, or make a context on every `ensure`, and this fails.
#[test]
fn each_scale_keeps_its_own_context_and_its_own_history() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let made = std::cell::Cell::new(0);
    let mut lanes = adapted(&seen);
    assert_eq!(
        lanes.ensure(Resolved(Some(1.0)), counted(&seen, &made, 64)),
        Ok(None)
    );
    generate(
        lanes.session_mut(Resolved(Some(1.0))).unwrap(),
        &[TokenId(4)],
    )
    .unwrap();
    assert_eq!(lanes.load().resident_len(), 5);

    let opened = lanes
        .ensure(Resolved(Some(0.5)), counted(&seen, &made, 64))
        .unwrap();
    assert_eq!(opened.map(|o| o.scale), Some(0.5));
    generate(
        lanes.session_mut(Resolved(Some(0.5))).unwrap(),
        &[TokenId(4), TokenId(5)],
    )
    .unwrap();
    assert_eq!(
        lanes.session(Resolved(Some(0.5))).unwrap().resident_len(),
        6
    );

    assert_eq!(
        lanes.ensure(Resolved(None), counted(&seen, &made, 64)),
        Ok(None)
    );
    generate(lanes.session_mut(Resolved(None)).unwrap(), &[TokenId(6)]).unwrap();
    assert_eq!(lanes.load().resident_len(), 7);
    assert_eq!(
        lanes.session(Resolved(Some(0.5))).unwrap().resident_len(),
        6
    );
    assert_eq!(
        lanes.ensure(Resolved(Some(0.5)), counted(&seen, &made, 64)),
        Ok(None)
    );
    assert_eq!(made.get(), 1);
    // The 0.5 context decoded the prefix and its own delta alone.
    let at_half: Vec<Vec<TokenId>> = seen
        .borrow()
        .decoded
        .iter()
        .filter(|(scale, _)| *scale == Some(0.5))
        .map(|(_, tokens)| tokens.clone())
        .collect();
    assert_eq!(at_half[0], PREFIX.to_vec());
    assert_eq!(at_half[1], vec![TokenId(4), TokenId(5)]);
}

/// **SCL-3: 0 and -0 are one context**, the base model's.
///
/// Perturbation: key the lanes by the raw bits rather than `scale_key`, and
/// this fails.
#[test]
fn zero_and_negative_zero_reach_one_context() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let made = std::cell::Cell::new(0);
    let mut lanes = adapted(&seen);
    let zero = lanes.resolve(Some(0.0)).unwrap();
    assert!(
        lanes
            .ensure(zero, counted(&seen, &made, 64))
            .unwrap()
            .is_some()
    );
    let negative = lanes.resolve(Some(-0.0)).unwrap();
    assert_eq!(lanes.ensure(negative, counted(&seen, &made, 64)), Ok(None));
    assert_eq!(made.get(), 1);
    assert!(lanes.session(Resolved(Some(-0.0))).is_some());
}

/// **SCL-3: the attach decision.** A context attaches at its scale once,
/// and at 0 or -0 not at all: the base model is a context with nothing
/// attached. A base-only load attaches nothing.
///
/// Perturbation: attach at 0, or drop the -0 case, and this fails.
#[test]
fn a_context_attaches_at_its_scale_and_at_zero_not_at_all() {
    assert_eq!(attached_at(None), None);
    assert_eq!(attached_at(Some(0.0)), None);
    assert_eq!(attached_at(Some(-0.0)), None);
    assert_eq!(attached_at(Some(0.5)), Some(0.5));
    assert_eq!(attached_at(Some(1.0)), Some(1.0));
}

/// **SCL-2: a measurement at a scale** reads that context's counts, before
/// the context exists the prefix alone with no context made, and past the
/// bound the bound's refusal.
///
/// Perturbation: measure the load's context for every scale, or make a
/// context in `measure`, or drop its bound check, and this fails.
#[test]
fn a_measurement_reads_the_scales_context_or_the_prefix_alone() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let made = std::cell::Cell::new(0);
    let mut lanes = adapted(&seen);
    generate(lanes.load_mut(), &[TokenId(4), TokenId(5), TokenId(6)]).unwrap();
    let load = lanes
        .measure(Resolved(Some(1.0)), u64::MAX)
        .unwrap()
        .unwrap();
    assert_eq!((load.resident, load.keep), (7, 7));
    assert_eq!(
        lanes.measure(Resolved(None), u64::MAX).unwrap().unwrap(),
        load
    );

    let before = lanes
        .measure(Resolved(Some(0.5)), u64::MAX)
        .unwrap()
        .unwrap();
    assert_eq!(
        (
            before.resident,
            before.prefix_tokens,
            before.keep,
            before.capacity
        ),
        (3, 3, 3, 64)
    );
    assert_eq!(lanes.other_scale(), None);

    lanes
        .ensure(Resolved(Some(0.5)), counted(&seen, &made, 64))
        .unwrap();
    generate(
        lanes.session_mut(Resolved(Some(0.5))).unwrap(),
        &[TokenId(4)],
    )
    .unwrap();
    let half = lanes
        .measure(Resolved(Some(0.5)), u64::MAX)
        .unwrap()
        .unwrap();
    assert_eq!((half.resident, half.keep), (5, 5));
    assert_eq!(
        lanes.measure(Resolved(Some(0.25)), 0),
        Err(TokenRefusal::ScaleCacheBound { scale: 0.25 })
    );
}

/// **SCL-3: the opening precedes an overflow.** A generation at a new
/// scale whose delta the new context cannot hold makes the context first,
/// so its opening is answered, then refuses for overflow on it; the context
/// stands for the next generation there.
///
/// Perturbation: judge the overflow before `ensure` makes the context, and
/// the opening goes missing here.
#[test]
fn a_new_context_opens_before_an_overflow_refuses_on_it() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let made = std::cell::Cell::new(0);
    let mut load = sized(Some(1.0), &seen, 8);
    load.open(&PREFIX).unwrap();
    let mut lanes = Lanes::new(load, Some(1.0), PREFIX.to_vec(), false);
    let opened = lanes
        .ensure(Resolved(Some(0.5)), counted(&seen, &made, 8))
        .unwrap();
    assert!(opened.is_some());
    let delta = vec![TokenId(4); 10];
    let refused = generate(lanes.session_mut(Resolved(Some(0.5))).unwrap(), &delta);
    assert!(matches!(
        refused,
        Err(DecodeFault::Overflow {
            resident: 3,
            requested: 10,
            capacity: 8
        })
    ));
    assert_eq!(lanes.other_scale(), Some(0.5));
}

/// The refusal a cut answered, or a panic naming what it answered instead.
fn refused(answered: Result<TokenAnswer, CutFailure>) -> (TokenRefusal, bool) {
    match answered {
        Err(CutFailure::Refused(refusal, fault)) => (refusal, fault.is_some()),
        other => panic!("not a refusal: {other:?}"),
    }
}

/// **SCL-2: a cut's scale is judged, and a cut never makes a context.** A
/// flush or an elision at a scale with no context refuses `NoScaleContext`,
/// a number below 0 refuses `SamplingOutOfRange`, and on a base-only load
/// any number refuses `ScaleWithoutAdapter`. A cut at `null` or at the
/// declared number reaches the load's context and answers the resolved
/// scale with both counts.
///
/// Perturbation: drop the judgment of the scale in `Lanes::flush` or
/// `Lanes::elide`, let a cut fall back to the load's context, or answer the
/// asked scale in place of the resolved one, and this fails.
#[test]
fn a_cut_judges_its_scale_and_never_makes_a_context() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let mut lanes = adapted(&seen);
    generate(lanes.load_mut(), &[TokenId(4), TokenId(5)]).unwrap();
    for answered in [lanes.flush(Some(0.5), 3), lanes.elide(Some(0.5), 3, 4)] {
        assert_eq!(
            refused(answered),
            (TokenRefusal::NoScaleContext { scale: 0.5 }, false)
        );
    }
    assert_eq!(lanes.other_scale(), None);
    for answered in [lanes.flush(Some(-0.5), 3), lanes.elide(Some(-0.5), 3, 4)] {
        assert_eq!(
            refused(answered),
            (
                TokenRefusal::SamplingOutOfRange {
                    member: SamplingMember::Scale
                },
                false
            )
        );
    }
    let resident = lanes.load().resident_len() as u64;
    assert!(resident > 4, "the load's context holds a generation");
    assert_eq!(
        lanes.elide(None, 3, 4).unwrap(),
        TokenAnswer::Elided {
            resident_before: resident,
            resident_after: resident - 1,
            scale: Some(1.0),
        }
    );
    assert_eq!(
        lanes.flush(Some(1.0), 3).unwrap(),
        TokenAnswer::Flushed {
            resident_before: resident - 1,
            resident_after: 3,
            scale: Some(1.0),
        }
    );
    // An unremovable span refuses with the span as it arrived, and nothing
    // reaches the operator's channel.
    assert!(matches!(
        refused(lanes.elide(None, 0, 2)),
        (TokenRefusal::UnremovableSpan { from: 0, to: 2, .. }, false)
    ));

    let mut base = session(None, &seen);
    base.open(&PREFIX).unwrap();
    let mut base = Lanes::new(base, None, PREFIX.to_vec(), false);
    for answered in [base.flush(Some(0.0), 3), base.elide(Some(1.0), 3, 4)] {
        assert_eq!(
            refused(answered),
            (TokenRefusal::ScaleWithoutAdapter, false)
        );
    }
    assert_eq!(
        base.flush(None, 3).unwrap(),
        TokenAnswer::Flushed {
            resident_before: 3,
            resident_after: 3,
            scale: None,
        }
    );
}

/// **SCL-3: a cut that fails on another context closes that context
/// alone.** The refusal is `ScaleCacheFailed` at `refill` with the engine's
/// account beside it, the other context is gone, and the load's context
/// still generates. The same failure on the load's context closes the
/// session.
///
/// Perturbation: answer every cut failure as the load's (`Closed`), or keep
/// the failed context, and this fails.
#[test]
fn a_refill_failure_on_the_other_context_closes_it_alone() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let mut lanes = adapted(&seen);
    lanes.open(0.5, maker(&seen)).unwrap();
    generate(
        lanes.session_mut(Resolved(Some(0.5))).unwrap(),
        &[TokenId(4), TokenId(5)],
    )
    .unwrap();
    seen.borrow_mut().fail_cut = Some(Some(0.5));
    assert_eq!(
        refused(lanes.flush(Some(0.5), 3)),
        (
            TokenRefusal::ScaleCacheFailed {
                scale: 0.5,
                stage: ScaleStage::Refill
            },
            true
        )
    );
    assert_eq!(lanes.other_scale(), None);
    assert_eq!(seen.borrow().dropped, vec![Some(0.5)]);
    generate(lanes.load_mut(), &[TokenId(6)]).unwrap();

    lanes.open(0.25, maker(&seen)).unwrap();
    generate(
        lanes.session_mut(Resolved(Some(0.25))).unwrap(),
        &[TokenId(4), TokenId(5)],
    )
    .unwrap();
    seen.borrow_mut().fail_cut = Some(Some(0.25));
    assert_eq!(
        refused(lanes.elide(Some(0.25), 3, 4)),
        (
            TokenRefusal::ScaleCacheFailed {
                scale: 0.25,
                stage: ScaleStage::Refill
            },
            true
        )
    );
    assert_eq!(lanes.other_scale(), None);

    seen.borrow_mut().fail_cut = Some(Some(1.0));
    assert!(matches!(lanes.flush(None, 3), Err(CutFailure::Closed(_))));
}

/// **SCL-2: the replay's `OpenScale` and `CloseScale` judge their number
/// first**, and a re-feed's context must stand. A number below 0 refuses
/// `SamplingOutOfRange`, any number on a base-only load refuses
/// `ScaleWithoutAdapter`, the declared scale is out of order, `-0` opens and
/// closes the one context at 0 and answers `0`, and a re-feed at a scale
/// with no context refuses `NoScaleContext`.
///
/// Perturbation: drop the judgment in `open_scale` or `close_scale`, answer
/// the asked number unnormalized, or let `standing` pass a missing context,
/// and this fails.
#[test]
fn the_replays_scale_directives_judge_their_number_first() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let mut lanes = adapted(&seen);
    assert_eq!(
        lanes.open_scale(-0.5, maker(&seen)).unwrap_err().0,
        TokenRefusal::SamplingOutOfRange {
            member: SamplingMember::Scale
        }
    );
    assert_eq!(
        lanes.close_scale(-0.5),
        Err(TokenRefusal::SamplingOutOfRange {
            member: SamplingMember::Scale
        })
    );
    assert_eq!(
        lanes.open_scale(1.0, maker(&seen)).unwrap_err().0,
        TokenRefusal::OutOfOrder
    );
    let half = lanes.resolve(Some(0.5)).unwrap();
    assert_eq!(
        lanes.standing(half),
        Err(TokenRefusal::NoScaleContext { scale: 0.5 })
    );
    assert_eq!(lanes.standing(lanes.resolve(None).unwrap()), Ok(()));

    let opened = lanes.open_scale(-0.0, maker(&seen)).unwrap();
    assert!(opened.scale == 0.0 && opened.scale.is_sign_positive());
    assert_eq!(lanes.standing(lanes.resolve(Some(0.0)).unwrap()), Ok(()));
    let closed = lanes.close_scale(-0.0).unwrap();
    assert!(closed == 0.0 && closed.is_sign_positive());
    assert_eq!(lanes.other_scale(), None);

    let mut base = session(None, &seen);
    base.open(&PREFIX).unwrap();
    let mut base = Lanes::new(base, None, PREFIX.to_vec(), false);
    assert_eq!(
        base.open_scale(0.5, maker(&seen)).unwrap_err().0,
        TokenRefusal::ScaleWithoutAdapter
    );
    assert_eq!(
        base.close_scale(0.0),
        Err(TokenRefusal::ScaleWithoutAdapter)
    );
}

/// **A declared scale of -0 is held as 0** (SCL-2): the load's context
/// answers `null` with a positive zero, so no record writes `-0`.
///
/// Perturbation: keep the declared scale as read in `Lanes::new`, and this
/// fails.
#[test]
fn a_declared_negative_zero_is_held_as_zero() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let mut load = session(Some(0.0), &seen);
    load.open(&PREFIX).unwrap();
    let lanes = Lanes::new(load, Some(-0.0), PREFIX.to_vec(), false);
    let declared = lanes.declared().expect("a declared scale");
    assert!(declared == 0.0 && declared.is_sign_positive());
    let resolved = lanes.resolve(None).unwrap().scale().unwrap();
    assert!(resolved.is_sign_positive());
}

/// **SCL-3: a new context carries the open's column ask.** With the ask
/// standing, each context is armed as the load's was.
///
/// Perturbation: drop the `ask_columns` call in `Lanes::open`, and this
/// fails.
#[test]
fn a_new_context_is_armed_as_the_loads_was() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let mut load = session(Some(1.0), &seen);
    load.open(&PREFIX).unwrap();
    load.ask_columns();
    let mut lanes = Lanes::new(load, Some(1.0), PREFIX.to_vec(), true);
    lanes.open(0.5, maker(&seen)).unwrap();
    assert_eq!(seen.borrow().holds, vec![Some(1.0), Some(0.5)]);
}
