//! conforms: spu-service-serial-one-loop
//! conforms: spu-out-of-order-refused-on-residency
//! conforms: spu-out-of-order-refused-on-decode
//! conforms: spu-fault-below-the-exchange-layer
//! conforms: spu-artifact-refusal-names-path-and-identity
//!
//! Entry, the hygiene sets, and the service loop, per `weaver-spu-Spec`
//! sections 2, 3, and 9.
//!
//! **The service is serial per channel and the two channels are one loop.** One
//! lifecycle directive at a time, one decode exchange at a time, per both
//! contracts' ordering. Nothing here is concurrent in this pass, and the shape
//! that would change it is the executor election deferred in Spec section 1.1.
//!
//! **The order is judged against the channel's recorded position before the
//! directive reaches residency,** per Spec section 9, which is what makes
//! not-queued mean anything at all: a refusal that had already run the work
//! would be a refusal about nothing. The residency seam has three positions and
//! the last is terminal: before-admit, admitted, released. A release before any
//! admit answers `OutOfOrder`, a second admit answers the same whatever the
//! first answered, and any directive after a release answers the same.
//! conforms: spu-session-parameters-carry-dispositions

use std::process::ExitCode;

use weaver_spu::channel::{
    self, ChannelFault, DecodeSocket, EntryFault, Inherited, LifecycleChannel,
};
use weaver_spu::decoder::backend::{DecodeFault, TokenId};
use weaver_spu::decoder::session::{
    CancelPoll, FieldSink, PositionedSinks, SamplerBuild, StopCondition, Stopped,
};
use weaver_spu::emission::{PieceBuffer, Step};
use weaver_spu::family;
use weaver_spu::readout::ReadoutElection;
use weaver_spu::residency::{Headroom, Residency, Resident, StopSet};
use weaver_spu::sampling::{
    Disposition, EffectiveSessionParameters, KnobRefusal, SessionParameters, TunableValues,
};
#[cfg(test)]
use weaver_traits::Message;
use weaver_types::{
    ExchangeId, Finish, Generation, LifecycleAnswer, LifecycleDirective, LifecycleRefusal, Opener,
    OrganEnvelope, Payload, Position, TokenAnswer, TokenDirective, TokenRefusal,
};

mod placement;
use placement::{OpenedSession, PlacementFailure, PreparedDelta};

#[cfg(test)]
mod open_evidence_tests;
#[cfg(test)]
mod placement_tests;
#[cfg(test)]
mod refeed_tests;

/// The headroom the worker's composition root supplies. A deployment fact
/// rather than an operator election, per Spec section 3, and a number a builder
/// can supply before the measurement that replaces it exists.
const HEADROOM_BYTES: u64 = 512 * 1024 * 1024;

/// The residency seam's recorded position, per Spec section 9 and
/// `weaver-harness-spu-contract` section 3. The order is judged here, before a
/// directive reaches residency, and the released position is terminal.
///
/// A refused admit still spends the one admission: a second admit answers
/// `OutOfOrder` whatever the first answered, this crate admitting once and
/// dying rather than matching a prior residency against a later request.
#[derive(Debug, Clone, Copy, PartialEq)]
enum SeamPosition {
    /// No admit has arrived. Only an admit is in order.
    BeforeAdmit,
    /// An admit arrived and was refused. Nothing further is in order: the
    /// process holds no residency and will accept no second attempt.
    AdmitRefused,
    /// The residency stands. Only a release is in order.
    Admitted,
    /// Terminal. A directive of any kind arriving after a release answers
    /// `OutOfOrder`.
    Released,
}

/// The decode seam's recorded position, per Spec section 9 and
/// `weaver-harness-spu-decode-contract` section 3. The seam holds the richer
/// state and the same discipline: the order is judged here, before a directive
/// reaches the session.
///
/// The mid-generation cases the contract names, a second append or a flush
/// while a generation is in flight, are not positions of this machine: the
/// service is serial, so a generation runs inside the handling of its own
/// exchange and the only reader mid-flight is the cancel poll, which refuses
/// what it polls up that is not a cancel. What this machine holds is the
/// between-exchanges state.
#[derive(Debug, Clone, Copy, PartialEq)]
enum DecodePosition {
    /// No open has arrived. Only an open is in order, and only once the
    /// residency it serves is confirmed on the lifecycle seam.
    BeforeOpen,
    /// The session stands at rest. Append-and-generate, cancel answering at
    /// rest, and flush are in order. A second open is not: the contract has
    /// open first and once, and rewinding is what the flush is for.
    AtRest,
}

/// The ordering judgment for the decode seam, pure and total: a refusal, or
/// the directive is in order for the position. Judged before the session is
/// reached, which is what makes not-queued mean anything, per Spec section 9
/// on both seams alike.
///
/// **No sampling value reaches this seam to be judged.** The tunable map left
/// the directive when the values moved to the declaration, per
/// `weaver-spu-Spec` section 8, so what this judges is position and order
/// alone. The finiteness check that rode here went with the map: the floor
/// judges it at parse and this crate judges a value against its parameter at
/// resolve, both before any device work.
fn judge_decode(
    position: DecodePosition,
    residency_confirmed: bool,
    directive: &TokenDirective,
) -> Option<TokenRefusal> {
    match (position, directive) {
        (DecodePosition::BeforeOpen, TokenDirective::Open { .. }) => {
            if residency_confirmed {
                None
            } else {
                // Open is valid only after the residency it serves is
                // confirmed, one contract's ordering read against the other's.
                Some(TokenRefusal::OutOfOrder)
            }
        }
        // The session is not open for the ask. The re-feed sits with the
        // seam's general arms here, per charter 13.14: session and ordering
        // refusals cover the drive as they cover every ask and are no arm
        // of its own registry.
        (
            DecodePosition::BeforeOpen,
            TokenDirective::AppendAndGenerate { .. }
            | TokenDirective::MeasureDelta { .. }
            | TokenDirective::ReFeed { .. }
            | TokenDirective::Cancel { .. }
            | TokenDirective::Flush { .. }
            | TokenDirective::Elide { .. }
            | TokenDirective::OpenScale { .. }
            | TokenDirective::CloseScale { .. },
        ) => Some(TokenRefusal::NotOpen),
        // A second open refuses rather than rewinding.
        (DecodePosition::AtRest, TokenDirective::Open { .. }) => Some(TokenRefusal::OutOfOrder),
        (
            DecodePosition::AtRest,
            TokenDirective::AppendAndGenerate { .. }
            | TokenDirective::MeasureDelta { .. }
            | TokenDirective::ReFeed { .. },
        ) => None,
        // The elision is valid between turns on the flush's ground and for
        // its reason, per the decode contract: a span named against a
        // resident sequence that is still growing names positions that will
        // have moved by the time it lands. `AtRest` is that window.
        (
            DecodePosition::AtRest,
            TokenDirective::Cancel { .. }
            | TokenDirective::Flush { .. }
            | TokenDirective::Elide { .. }
            | TokenDirective::OpenScale { .. }
            | TokenDirective::CloseScale { .. },
        ) => None,
    }
}

/// **This binary's session-parameter elections, per charter section 13.8 and
/// `weaver-spu-Spec` sections 4.2 and 8**: the context capacity and the
/// generation ceiling. Each is `Frozen` with its value compiled in, or
/// `OperatorTunable` and read from `decoder.tunable_values` at admit, so
/// changing one is this line and a recompile. The ceiling is the session's
/// room: each generation carries its own bound under it. The sampling values
/// carry no disposition: every generation carries them (section 8).
///
/// **The ceiling is operator-tunable as of 2026-08-19, per issue #218**:
/// the frozen 512 was the first outside consumer's first wall, a code
/// answer needing four to eight times that, so the election moves to the
/// declaration where the deployment sizes it. A declaration must now
/// supply `max-tokens-per-turn` in `tunable-values` or the load refuses by
/// name, which is the explicitness the tunable route carries.
///
/// The capacity unfroze on the operator's ruling of 2026-08-19, issue
/// #221: the frozen 4096 was the wall both of that issue's faults hit,
/// while the declaration's stated capacity had been silently ignored
/// under the frozen rule since it was written. The declaration now
/// governs, sized by the operator against the KV cache's device
/// footprint, 32768 being the ruled starting point on this deployment.
const SESSION_PARAMETERS: SessionParameters = SessionParameters {
    context_capacity: Disposition::OperatorTunable,
    max_tokens_per_turn: Disposition::OperatorTunable,
};

/// What this load runs with, resolved once from the declaration.
#[derive(Debug, Clone, Copy)]
struct Effective {
    session: EffectiveSessionParameters,
    /// The probability field's declared depth where its election stood,
    /// per `weaver-spu-Spec` section 7.5. Resolved at admit and judged at
    /// each generation against the `top_k` that generation carries.
    field_depth: Option<u32>,
    /// The re-feed drive's permission, per `weaver-spu-PRD` section 13.14:
    /// admin's member, resolved at admit beside the elections because it is
    /// a property of the binding the run opened under, never of any one
    /// exchange.
    refeed_permission: bool,
    /// The column stream's permission, per `weaver-spu-PRD` section 13.7:
    /// admin's member on the re-feed permission's own terms, judged at the
    /// open where the ask arrives.
    column_permission: bool,
    /// Whether the readout was elected at admit, retained for the open's
    /// registry: no election means no tap runs and no column exists to
    /// continue, the registry's second arm.
    readout_elected: bool,
}

/// Resolve the session parameters against what the declaration supplied.
///
/// **Called before the admit takes a device.** A parameter this binary left
/// tunable with nothing supplied for it, or a count supplied as a fraction or
/// a negative or something past its type, refuses the load naming the
/// parameter rather than reaching an engine, and refusing before the admit
/// keeps a declaration's mistake from costing device work.
fn resolve_effective(supplied: &TunableValues) -> Result<Effective, KnobRefusal> {
    Ok(Effective {
        field_depth: None,
        refeed_permission: false,
        column_permission: false,
        readout_elected: false,
        session: SESSION_PARAMETERS.resolve(supplied)?,
    })
}

/// One frame out on the decode seam: the trio crosses as bare JSON, per
/// `weaver-types-Spec` section 4.4's provisional encoding.
fn send_answer(decode: &DecodeSocket, answer: &TokenAnswer) -> Result<(), ChannelFault> {
    let body = serde_json::to_vec(answer).map_err(|_| ChannelFault::Undecodable)?;
    let sent = decode.send_octets(&body);
    if let Err(fault) = &sent {
        // **A failed send ends service, and it says so before it does.**
        // The silent return here was issue #236's second defect: a close
        // that outgrew the envelope exited this process with no output at
        // all, and two days of archaeology stood where one line belonged.
        // The fault and the frame's size are the whole diagnosis.
        eprintln!(
            "{}",
            serde_json::json!({
                "send_failed": format!("{fault:?}"),
                "answer_bytes": body.len(),
            })
        );
    }
    sent
}

fn send_refusal(decode: &DecodeSocket, refusal: &TokenRefusal) -> Result<(), ChannelFault> {
    let body = serde_json::to_vec(refusal).map_err(|_| ChannelFault::Undecodable)?;
    let sent = decode.send_octets(&body);
    if let Err(fault) = &sent {
        // The refusal's carriage failing is the same silent class, said
        // the same way.
        eprintln!(
            "{}",
            serde_json::json!({
                "send_failed": format!("{fault:?}"),
                "refusal_bytes": body.len(),
            })
        );
    }
    sent
}

/// A decode fault the seam cannot answer dies loudly: the fault exchange's
/// payload shape is the open election the harness lane gathers, so until it
/// lands, the contract's own closure rule is the signal, a closed channel
/// with an exchange outstanding being that exchange's failure and never its
/// success. The line on standard error is the operator's account of why.
fn decode_fault_line(fault: &DecodeFault) -> String {
    serde_json::json!({"decode_fault": format!("{fault:?}")}).to_string()
}

/// The cancel poll over the decode socket, per Spec section 4.3: between
/// tokens the loop asks the channel rather than waiting on it. A cancel
/// stops the generation at the boundary. **Any other directive polled up
/// mid-flight is out of order for a seam with a generation outstanding and
/// is refused right here, not queued**, which is where the contract's
/// mid-generation cases live in a serial service. A channel fault mid-flight
/// marks the poll fatal: the generation stops and the phase dies with the
/// exchange open, closure with an exchange outstanding being that exchange's
/// failure per the contract's own rule, and an answer on a channel the poll
/// just faulted would be a promise the channel cannot keep.
struct SeamCancel<'a> {
    socket: &'a DecodeSocket,
    /// ReFeed accepts cancellation only for its retained turn. Ordinary
    /// generation keeps its existing cancellation policy.
    refeed_turn: Option<&'a weaver_types::TurnKey>,
    cancelled: bool,
    fatal: bool,
    /// Set by the stream when the engine could not render a drawn token's
    /// piece (#493): the generation stops at the next poll rather than
    /// decoding to its bound with nothing streamed, and the phase then ends
    /// as that decode fault. Neither a cancel nor a channel fault, so it
    /// sets neither flag.
    halt: Option<&'a std::cell::Cell<bool>>,
}

impl CancelPoll for SeamCancel<'_> {
    fn cancelled(&mut self) -> bool {
        if self.halt.is_some_and(std::cell::Cell::get) {
            return true;
        }
        loop {
            match self.socket.try_recv_octets() {
                Ok(None) => return false,
                Ok(Some(frame)) => match serde_json::from_slice::<TokenDirective>(&frame) {
                    Ok(TokenDirective::Cancel { turn })
                        if self.refeed_turn.is_none_or(|active| *active == turn) =>
                    {
                        self.cancelled = true;
                        return true;
                    }
                    Ok(_) => {
                        if send_refusal(self.socket, &TokenRefusal::OutOfOrder).is_err() {
                            self.fatal = true;
                            return true;
                        }
                    }
                    Err(_) => {
                        self.fatal = true;
                        return true;
                    }
                },
                Err(_) => {
                    self.fatal = true;
                    return true;
                }
            }
        }
    }
}

/// Settle the interrupted result before its Cancel. A complete path returns
/// to the caller's Generation construction. Engine errors never reach this
/// function, and a failed stream or cancel poll remains a channel failure.
fn finish_refeed(
    decode: &DecodeSocket,
    turn: &weaver_types::TurnKey,
    session: &weaver_spu::decoder::session::Session<'_>,
    generated: &weaver_spu::decoder::session::Generated,
    cancel: &SeamCancel<'_>,
    stream_failed: bool,
) -> Result<bool, ()> {
    if cancel.fatal || stream_failed {
        eprintln!("{}", fault_line(&ChannelFault::Undecodable));
        return Err(());
    }
    if !cancel.cancelled {
        return Ok(false);
    }
    let answer = TokenAnswer::RefeedInterrupted {
        turn: turn.clone(),
        consumed: generated.tokens.len() as u64,
        resident: session.resident_len() as u64,
        capacity: session.capacity() as u64,
    };
    if send_answer(decode, &answer).is_err() || send_answer(decode, &TokenAnswer::AtRest).is_err() {
        return Err(());
    }
    Ok(true)
}

/// The measurement, rendered by this organ to the shape the trace's model
/// events accept, per the custody rule: the trace owns the boxes, the organ
/// owns the contents, and conformance is the harness's to check at the
/// submit call. The blocks carry the declared label vocabulary of Spec
/// section 6, the turn's delta being the one span this measurement covers.
fn render_measurement(
    resident: &Resident,
    adapter: Option<&weaver_spu::lora::RecordedAdapter>,
    blocks: Option<&weaver_spu::decoder::backend::Blocks>,
    input_tokens: &[TokenId],
    generated: &weaver_spu::decoder::session::Generated,
    delta_text_len: usize,
) -> String {
    let mut measurement = serde_json::json!({
        "model": resident.artifact.display().to_string(),
        "weights_hash": resident.weights_hash.0,
        "input_tokens": input_tokens.iter().map(|t| t.0).collect::<Vec<u32>>(),
        "output_tokens": generated.tokens.iter().map(|t| t.0).collect::<Vec<u32>>(),
        "blocks": [{"label": "turn-delta", "start": 0, "end": delta_text_len as u64}],
        "timings": {
            "prefill_ns": generated.prefill_ns.to_string(),
            "decode_ns": generated.decode_ns.to_string(),
        },
    });
    // Absent rather than empty, per Spec section 6: an unproduced reading
    // emits no member at all, the absence itself being the report, which is
    // the same discipline the record's own serialization carries.
    if let Some(bits) = &generated.signals.entropy_bits {
        measurement["entropies"] =
            serde_json::json!(bits.iter().map(|b| f64::from(*b)).collect::<Vec<f64>>());
    }
    if let Some(bits) = &generated.signals.surprisal_bits {
        measurement["surprisals"] =
            serde_json::json!(bits.iter().map(|b| f64::from(*b)).collect::<Vec<f64>>());
    }
    // **The perplexity carries no election and is absent on the one ground
    // the entropies are absent on**, per Spec section 6 and charter section
    // 13.12: a mean needs terms, and a backend serving no distribution
    // supplies none, so a generation that measured nothing renders no
    // perplexity and no entropies together. It is not a member that always
    // stands, which would oblige this crate to render a mean of nothing.
    // The perplexity is finite where it is present, guaranteed by the
    // accumulator that produced it, so this renders a number or no member
    // and never the `null` `serde_json` gives a non-finite float.
    if let Some(perplexity) = generated.signals.perplexity {
        measurement["perplexity"] = serde_json::json!(perplexity);
    }
    // The residual reductions where the residency was admitted with readout
    // elected, per Spec sections 6 and 7: one norm per layer per forward
    // this generation ran, and absent rather than empty like every reading.
    // **The shape renders beside the figures**, per Spec section 6. A flat
    // array left a reader recovering the layer count by dividing its length
    // by the token count plus one, which no document stated and which holds
    // only while every forward taps every layer. Both counts are rendered so
    // a reader checks rather than assumes, and their product is the array's
    // length by construction.
    if let Some(reduction) = &generated.residual {
        measurement["residual_norms"] = serde_json::json!(
            reduction
                .per_layer_norm()
                .iter()
                .map(|n| f64::from(*n))
                .collect::<Vec<f64>>()
        );
        measurement["residual_layers"] = serde_json::json!(reduction.layers());
        measurement["residual_forwards"] = serde_json::json!(reduction.forwards());
    }
    let members = measurement
        .as_object()
        .expect("the measurement is built as an object literal");
    lead_with_adapter(adapter, blocks, members)
}

/// **The adapter identity at the scale a generation ran at**, per the adapter
/// scale amendment SCL-4: the loaded artifact and digest with the resolved
/// scale, or none for a base-only load. The Open answer keeps the declared
/// scale, and this is every generation's.
fn adapter_at(
    resident: &Resident,
    resolved: Option<f32>,
) -> Option<weaver_spu::lora::RecordedAdapter> {
    resident
        .adapter()
        .map(|adapter| weaver_spu::lora::RecordedAdapter {
            scale: resolved.unwrap_or(adapter.scale),
            ..adapter.clone()
        })
}

/// The request's `adapter` member (SCL-4), spelled as the measurement's is,
/// so the scale reads as the same f32 in both.
fn request_adapter(
    adapter: Option<&weaver_spu::lora::RecordedAdapter>,
) -> serde_json::Result<serde_json::Value> {
    let mut rendered = Vec::new();
    weaver_spu::lora::RecordedAdapter::write_member(adapter, &mut rendered)?;
    serde_json::from_slice(&rendered)
}

/// **A context that could not be made** (SCL-3): the engine's own account
/// goes to the operator's channel beside the typed refusal, and the session
/// stands.
fn scale_context_failed(refusal: &TokenRefusal, fault: Option<&DecodeFault>) {
    if let Some(fault) = fault {
        eprintln!(
            "{}",
            serde_json::json!({
                "scale_context_failed": format!("{refusal:?}"),
                "decode_fault": format!("{fault:?}"),
            })
        );
    }
}

/// **The adapter identity leads every generation's measurement, written
/// typed**, per the adapter binding amendment ADP-3: the actual loaded
/// identity, `null` for base-only. It is written ahead of the generic
/// members rather than set among them, because a generic value would widen
/// the f32 scale to f64. The members follow in the map's order, each written
/// by serde_json into the one buffer, so an empty map still closes a valid
/// object. The generic members never carry `adapter`.
///
/// **The `engine` and `device` blocks follow the adapter**, per Spec section
/// 6, spliced as the bytes the session rendered once, so a generation's
/// blocks are its Open answer's byte for byte and their `f32` members are
/// never widened through a generic value.
fn lead_with_adapter(
    adapter: Option<&weaver_spu::lora::RecordedAdapter>,
    blocks: Option<&weaver_spu::decoder::backend::Blocks>,
    members: &serde_json::Map<String, serde_json::Value>,
) -> String {
    debug_assert!(
        !members.contains_key("adapter")
            && !members.contains_key("engine")
            && !members.contains_key("device"),
        "the typed adapter and the rendered blocks are the measurement's only such members"
    );
    let mut rendered = b"{\"adapter\":".to_vec();
    let written =
        weaver_spu::lora::RecordedAdapter::write_member(adapter, &mut rendered).and_then(|()| {
            weaver_spu::decoder::backend::Blocks::write_members(blocks, &mut rendered);
            members.iter().try_for_each(|(key, value)| {
                rendered.push(b',');
                serde_json::to_writer(&mut rendered, key)?;
                rendered.push(b':');
                serde_json::to_writer(&mut rendered, value)
            })
        });
    written.expect("writing to a vector cannot fail");
    rendered.push(b'}');
    String::from_utf8(rendered).expect("serde_json writes UTF-8")
}

/// The decode phase, entered once residency confirms and served until the
/// harness closes its decode end, which is the session ending with the run
/// rather than a fault. The lifecycle seam is silent between admit and
/// release by both contracts' ordering, so this phase owns the process until
/// the channel closes clean and the release path resumes on the other seam.
fn serve_decode(
    decode: &DecodeSocket,
    resident: &Resident,
    effective: &Effective,
) -> Result<(), ()> {
    let mut position = DecodePosition::BeforeOpen;
    let mut opened: Option<OpenedSession<'_>> = None;

    loop {
        let frame = match decode.recv_octets() {
            Ok(frame) => frame,
            Err(ChannelFault::Closed) => return Ok(()),
            Err(fault) => {
                eprintln!("{}", fault_line(&fault));
                return Err(());
            }
        };
        let directive: TokenDirective = match serde_json::from_slice(&frame) {
            Ok(directive) => directive,
            Err(_) => {
                // Below the exchange layer, per Spec section 9: octets that
                // are not a directive are not a message, and a channel this
                // process cannot read faithfully is one it stops serving.
                eprintln!("{}", fault_line(&ChannelFault::Undecodable));
                return Err(());
            }
        };

        // The order is judged before the session is reached. The residency is
        // confirmed by construction here: this phase is entered on admit.
        if let Some(refusal) = judge_decode(position, true, &directive) {
            if send_refusal(decode, &refusal).is_err() {
                return Err(());
            }
            continue;
        }

        match directive {
            TokenDirective::Open {
                session,
                messages,
                column_ask,
            } => {
                // **The entry selected at admit, held rather than looked up
                // again.** This was a second lookup by architecture with a
                // branch for losing the family between admit and decode. The
                // resident now carries what admit selected, so there is no
                // second derivation to disagree with the first and no miss to
                // report: the incoherence that branch described is no longer
                // expressible. A contested architecture is also not
                // answerable by architecture alone, so the lookup this
                // replaces could not have served one.
                let declaration = resident.declaration;
                // **The open's registry, three arms and no others**, per
                // `weaver-spu-PRD` section 13.7 and `weaver-spu-Spec`
                // section 7: an open carrying the ask refuses typed where
                // the instruction carries no admitted permission, where the
                // readout was not elected at admit, or where the family's
                // declaration holds no column - the open being the cheapest
                // moment that knows the ask. Judged before any session
                // work, in the clause's own arm order.
                if column_ask
                    && let Some(refusal) = weaver_spu::readout::judge_column_ask(
                        effective.column_permission,
                        effective.readout_elected,
                        declaration.taps_column,
                    )
                {
                    if send_refusal(decode, &refusal).is_err() {
                        return Err(());
                    }
                    continue;
                }
                let outcome = OpenedSession::open(
                    resident,
                    effective.session,
                    &messages,
                    column_ask,
                    session,
                );
                match outcome {
                    Ok((standing, evidence)) => {
                        // A declared stop the artifact cannot promote is named
                        // on the operator's channel rather than dropped: it is
                        // a condition this residency will never recognise, and
                        // a run that carried it silently would report a turn
                        // that ran to the cap as a turn that ended.
                        if !standing.stop.unpromoted.is_empty() {
                            eprintln!(
                                "{}",
                                serde_json::json!({
                                    "stop_conditions_unpromoted": standing.stop.unpromoted,
                                })
                            );
                        }
                        opened = Some(standing);
                        position = DecodePosition::AtRest;
                        if send_answer(decode, &TokenAnswer::Opened(evidence)).is_err() {
                            return Err(());
                        }
                    }
                    Err(PlacementFailure::Render(refusal)) => {
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                    }
                    Err(PlacementFailure::Decode(fault)) => {
                        eprintln!("{}", decode_fault_line(&fault));
                        return Err(());
                    }
                }
            }

            TokenDirective::MeasureDelta {
                keep,
                delta,
                tool_schemas,
                scale,
            } => {
                let standing = opened.as_ref().expect("at rest implies an open session");
                let resolved = match standing.lanes.resolve(scale) {
                    Ok(resolved) => resolved,
                    Err(refusal) => {
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                        continue;
                    }
                };
                let measured = match standing.measure_delta(keep, &delta, &tool_schemas, resolved) {
                    Ok(measured) => measured,
                    Err(PlacementFailure::Render(refusal)) => {
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                        continue;
                    }
                    Err(PlacementFailure::Decode(fault)) => {
                        eprintln!("{}", decode_fault_line(&fault));
                        return Err(());
                    }
                };
                if send_answer(
                    decode,
                    &TokenAnswer::DeltaMeasured {
                        resident: measured.resident,
                        prefix_tokens: measured.prefix_tokens,
                        keep: measured.keep,
                        input_tokens: measured.input_tokens,
                        capacity: measured.capacity,
                        scale: resolved,
                    },
                )
                .is_err()
                {
                    return Err(());
                }
            }

            TokenDirective::AppendAndGenerate {
                turn,
                delta,
                tool_schemas,
                sampling,
                max_tokens,
                scale,
            } => {
                // **The carried values are judged before the generation
                // touches the session**, per `weaver-spu-Spec` sections 7.5
                // and 8: a value outside its range, a bound above the
                // session's ceiling, or a field the carried `top_k` hides
                // refuses by name, and the session stays as it was.
                if let Err(refusal) = weaver_spu::sampling::judge(
                    &sampling,
                    Some((max_tokens, effective.session.max_tokens_per_turn as u64)),
                    effective.field_depth,
                ) {
                    if send_refusal(decode, &refusal).is_err() {
                        return Err(());
                    }
                    continue;
                }
                let standing = opened.as_mut().expect("at rest implies an open session");
                let resolved = match standing.lanes.resolve(scale) {
                    Ok(resolved) => resolved,
                    Err(refusal) => {
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                        continue;
                    }
                };
                // The delta's rendering closes with the assistant turn opened
                // and unfinished, so the generation completes that turn and
                // the terminator the engine makes resident closes it. The
                // identity prefix at open takes no opener: its turns are all
                // complete.
                // Measurement and append prepare the same complete proposal,
                // including schemas and the family generation opener.
                let PreparedDelta {
                    rendered: delta_text,
                    tokens: delta_tokens,
                } = match standing.prepare_delta(&delta, &tool_schemas) {
                    Ok(prepared) => prepared,
                    Err(PlacementFailure::Render(refusal)) => {
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                        continue;
                    }
                    Err(PlacementFailure::Decode(fault)) => {
                        eprintln!("{}", decode_fault_line(&fault));
                        return Err(());
                    }
                };
                // **A scale with no context makes one** (SCL-3), judged
                // against the bound first. Its opening crosses as the
                // `context` intermediate before the generation's stream, so
                // the harness records it whatever the generation does next,
                // an overflow refusal on the new context included.
                let opening = standing.lanes.ensure(resolved, |scale| {
                    resident.open_scaled_session(effective.session.context_capacity, scale)
                });
                match opening {
                    Ok(None) => {}
                    Ok(Some(opening)) => {
                        if send_answer(decode, &TokenAnswer::Context(opening)).is_err() {
                            return Err(());
                        }
                    }
                    Err((refusal, fault)) => {
                        scale_context_failed(&refusal, fault.as_ref());
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                        continue;
                    }
                }
                // The bound is the generation's own, judged above against
                // the session's ceiling, so it fits the ceiling's `usize`.
                let stop = StopCondition {
                    stop_tokens: standing.stop.tokens.clone(),
                    terminator: standing.stop.terminator,
                    max_tokens: max_tokens as usize,
                };
                let piece_halt = std::cell::Cell::new(false);
                let mut cancel = SeamCancel {
                    socket: decode,
                    refeed_turn: None,
                    cancelled: false,
                    fatal: false,
                    halt: Some(&piece_halt),
                };
                // **The stream, per the contract's section 2**: each retained
                // token crosses as it is drawn. The pieces ride a pending
                // buffer of bytes because a byte-pair vocabulary splits
                // characters across tokens: a tail a later token may still
                // complete waits for it, a sequence no later byte completes
                // crosses as U+FFFD, and the piece that crosses is the
                // rendering that became emittable at this token, per
                // `weaver-types-Spec` section 4.4 and `weaver-spu-Spec`
                // section 6 (#493). A send the socket refuses marks the
                // stream fatal and the phase dies after the exchange, closure
                // being the contract's signal. **A piece the engine cannot
                // render is a decode fault and ends the phase as one**, kept
                // apart from a tail that waits: the halt stops the generation
                // at the next poll. Before #493 both failed one strict
                // conversion and both waited, silently, to the end.
                let stream_fatal = std::cell::Cell::new(false);
                let mut piece_fault: Option<DecodeFault> = None;
                let mut pieces = PieceBuffer::default();
                let mut on_token = |token: TokenId| {
                    if stream_fatal.get() {
                        return;
                    }
                    match pieces.step(resident.emission_bytes(&[token])) {
                        Step::Cross(piece) => {
                            let frame = TokenAnswer::Token {
                                token: token.0,
                                piece,
                            };
                            if send_answer(decode, &frame).is_err() {
                                stream_fatal.set(true);
                            }
                        }
                        Step::Wait => {}
                        Step::Fault(fault) => {
                            piece_fault = Some(fault);
                            stream_fatal.set(true);
                            piece_halt.set(true);
                        }
                    }
                };
                // **The field's own intermediate**, per the decode contract's
                // section 2: one message per retained token where the
                // election stands, closing nothing, carrying its position
                // because the token message crosses per renderable piece and
                // cannot pair one. Absent where unelected: no message is
                // sent rather than an empty one.
                let mut on_field = |position: u64, ranked: Vec<(u32, f32)>, realized: u32| {
                    if stream_fatal.get() {
                        return;
                    }
                    let frame = TokenAnswer::Field {
                        position,
                        ranked: ranked
                            .into_iter()
                            .map(|(token, probability)| weaver_types::Candidate {
                                token,
                                probability,
                            })
                            .collect(),
                        realized,
                    };
                    if send_answer(decode, &frame).is_err() {
                        stream_fatal.set(true);
                    }
                };
                // **This generation's ordinal within its turn**, per
                // `weaver-spu-Spec` section 8.5: zero for a turn's first
                // generation and one more for each tool round after it,
                // reset when the turn changes. The count is held rather
                // than derived because the seam carries no ordinal and the
                // sequence of calls is the thing a replay reissues.
                let generation_in_turn = match &mut standing.turn_generations {
                    Some((held, count)) if *held == turn => {
                        *count += 1;
                        *count
                    }
                    slot => {
                        *slot = Some((turn.clone(), 0));
                        0
                    }
                };
                let generation_seed =
                    weaver_spu::sampling::derived_seed(sampling.seed, &turn, generation_in_turn);
                // **The column message, one per sampled position where the
                // ask stood**, per the decode contract's third intermediate:
                // it carries its position like the field's and closes
                // nothing, and where the ask does not stand the session
                // takes nothing and this closure never runs.
                let mut on_column = |position: u64, layers: Vec<Vec<f32>>| {
                    if stream_fatal.get() {
                        return;
                    }
                    let frame = TokenAnswer::Column { position, layers };
                    if send_answer(decode, &frame).is_err() {
                        stream_fatal.set(true);
                    }
                };
                let generated = match standing
                    .lanes
                    .session_mut(resolved)
                    .expect("the scale's context stands")
                    .append_and_generate(
                        &delta_tokens,
                        &stop,
                        &mut cancel,
                        &mut on_token,
                        PositionedSinks {
                            field: match effective.field_depth {
                                Some(d) => Some((d as usize, &mut on_field as FieldSink)),
                                None => None,
                            },
                            on_column: &mut on_column,
                        },
                        SamplerBuild {
                            seed: generation_seed,
                            sampling,
                        },
                    ) {
                    Ok(generated) => generated,
                    Err(DecodeFault::Overflow {
                        resident,
                        requested,
                        capacity,
                    }) => {
                        let refusal = TokenRefusal::Overflow {
                            resident: resident as u64,
                            requested: requested as u64,
                            capacity: capacity as u64,
                        };
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                        continue;
                    }
                    Err(fault) => {
                        eprintln!("{}", decode_fault_line(&fault));
                        return Err(());
                    }
                };
                // The channel's own failure first: a piece fault met after the
                // channel failed is not the cause (#493).
                if cancel.fatal {
                    eprintln!("{}", fault_line(&ChannelFault::Undecodable));
                    return Err(());
                }
                if let Some(fault) = piece_fault {
                    eprintln!("{}", decode_fault_line(&fault));
                    return Err(());
                }
                if stream_fatal.get() {
                    eprintln!("{}", fault_line(&ChannelFault::Undecodable));
                    return Err(());
                }
                // **The replaced decode, marked**, per `weaver-spu-Spec`
                // sections 6 and 9 (#493): bytes that are not UTF-8 are the
                // model's and are kept, and only the engine's failure to
                // render a piece faults.
                let (emission, invalid_utf8) = match resident.emission(&generated.tokens) {
                    Ok(converted) => converted,
                    Err(fault) => {
                        eprintln!("{}", decode_fault_line(&fault));
                        return Err(());
                    }
                };
                let finish = match generated.stopped {
                    Stopped::Complete => Finish::Completed,
                    Stopped::Cancelled | Stopped::CapacityReached => Finish::Stopped,
                    Stopped::LimitReached => Finish::Length,
                };
                let ran = standing
                    .lanes
                    .session(resolved)
                    .expect("the scale's context stands");
                let adapter = adapter_at(resident, resolved);
                let measurement = render_measurement(
                    resident,
                    adapter.as_ref(),
                    ran.blocks(),
                    &delta_tokens,
                    &generated,
                    delta_text.len(),
                );
                let measurement = match serde_json::value::RawValue::from_string(measurement) {
                    Ok(raw) => raw,
                    Err(_) => {
                        eprintln!(
                            "{}",
                            serde_json::json!({"decode_fault": "measurement did not render"})
                        );
                        return Err(());
                    }
                };
                // **The request is the model.request content whole**, per the
                // custody act: the rendered prompt with its template and the
                // values this generation carried, this crate rendering it
                // because the template and the sampler are this crate's, and
                // the harness splices it into the request box without reading
                // it. The values are the ones the generation sampled with,
                // per charter section 13.8 and `weaver-spu-Spec` section 8.
                let request = match serde_json::value::RawValue::from_string(
                    serde_json::json!({
                        "rendered": delta_text,
                        "template": standing.template,
                        // The adapter at the scale this generation ran at,
                        // per the adapter scale amendment SCL-4.
                        "adapter": request_adapter(adapter.as_ref()).unwrap_or_default(),
                        "sampling": {
                            "temperature": sampling.temperature,
                            "top_k": sampling.top_k,
                            "top_p": sampling.top_p,
                            "repetition_penalty": sampling.repetition_penalty,
                            "repetition_window": sampling.repetition_window,
                            // **Both seeds**, per `weaver-spu-Spec` section
                            // 8.5. `seed` keeps the meaning it always had,
                            // the declared run seed, so every record
                            // written before the derivation still reads
                            // correctly. `generation_seed` is what this
                            // generation drew from, recorded so a re-entry
                            // can be checked rather than supplied.
                            "seed": sampling.seed,
                            "generation_seed": generation_seed,
                        },
                        // **The bound the generation ran under**, per
                        // `weaver-spu-Spec` section 8 and charter section
                        // 13.6: the `max_tokens` it carried. A `finish` of
                        // `length` is otherwise explained by a number the
                        // loop sent and no record holds, so a re-feed
                        // cannot reproduce where the cut fell. It rides the
                        // request rather than the measurement because a
                        // bound is an input-side fact, which is the
                        // template identity's own ground.
                        "stop": {
                            "max_tokens": stop.max_tokens,
                            "stop_tokens": stop
                                .stop_tokens
                                .iter()
                                .map(|t| t.0)
                                .collect::<Vec<u32>>(),
                            "terminator": stop.terminator.0,
                        },
                    })
                    .to_string(),
                ) {
                    Ok(raw) => raw,
                    Err(_) => {
                        eprintln!(
                            "{}",
                            serde_json::json!({"decode_fault": "request did not render"})
                        );
                        return Err(());
                    }
                };
                // The canonical parse crosses beside the verbatim, per the
                // tool workflow's opening act: the family's own parser is the
                // bridge. An unrecovered fragment crosses as its block and
                // its report, per Spec section 5 on the operator's ruling of
                // 2026-10-13 (#31), and nothing reaches standard error.
                // The stop that ended the generation, named as the family
                // declared it, so the parse meets a closer that came as that
                // stop and no other, per Spec section 5.
                let ended_by = ended_by(&standing.stop, generated.drawn_stop);
                let (content, unrecovered) =
                    answer_parts(standing.renderer.parse(&emission, ended_by));
                let answer = TokenAnswer::Generated(Generation {
                    emission,
                    finish,
                    content,
                    unrecovered,
                    request,
                    measurement,
                    resident: ran.resident_len() as u64,
                    capacity: ran.capacity() as u64,
                    invalid_utf8,
                    scale: resolved,
                });
                if send_answer(decode, &answer).is_err() {
                    return Err(());
                }
                // A cancel that stopped this generation is its own exchange
                // and closes second: the outstanding append answers with the
                // partial output marked stopped, then the cancel answers at
                // rest, per the contract's section 2.
                if cancel.cancelled && send_answer(decode, &TokenAnswer::AtRest).is_err() {
                    return Err(());
                }
            }

            TokenDirective::ReFeed {
                turn,
                rendered,
                path,
                sampling,
                scale,
            } => {
                // **The re-feed drive**, per `weaver-spu-PRD` section 13.14
                // and `weaver-spu-Spec` section 4.6: the recorded rendered
                // form re-runs and the recorded token appends at every
                // position whatever the recomputed draw said. The permission
                // is admin's member and judged first, the registry's own
                // arm, because a caller without the diagnostic binding's
                // grant has no business exercising the drive at all.
                if !effective.refeed_permission {
                    if send_refusal(decode, &TokenRefusal::RefeedPermissionAbsent).is_err() {
                        return Err(());
                    }
                    continue;
                }
                // An empty path is a malformed exchange rather than a no-op:
                // a recorded generation produced at least one token, so a
                // pathless re-feed is asking to certify nothing, per the
                // registry's second arm.
                if path.is_empty() {
                    if send_refusal(decode, &TokenRefusal::RefeedPathEmpty).is_err() {
                        return Err(());
                    }
                    continue;
                }
                // **The recorded generation's values are judged as a
                // generation's are**, per `weaver-spu-Spec` sections 7.5 and
                // 8, before anything is appended. A re-feed carries no bound:
                // it runs the length of its recorded path.
                if let Err(refusal) =
                    weaver_spu::sampling::judge(&sampling, None, effective.field_depth)
                {
                    if send_refusal(decode, &refusal).is_err() {
                        return Err(());
                    }
                    continue;
                }
                let standing = opened.as_mut().expect("at rest implies an open session");
                let resolved = match standing.lanes.resolve(scale) {
                    Ok(resolved) => resolved,
                    Err(refusal) => {
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                        continue;
                    }
                };
                // A re-feed runs on the context its scale names and never
                // makes one: the replay opens a context with `OpenScale`
                // (SCL-2).
                if standing.lanes.session(resolved).is_none() {
                    let refusal = TokenRefusal::NoScaleContext {
                        scale: resolved.expect("the load's context answers every unnumbered scale"),
                    };
                    if send_refusal(decode, &refusal).is_err() {
                        return Err(());
                    }
                    continue;
                }
                // **The renderer is bypassed**, per the ruling of 2026-08-12
                // carried in the decode contract's sixth exchange: the
                // string is the model.request rendered form recorded at the
                // source generation, opener and all, so rendering it again
                // would put a second renderer between the record and the
                // check. It tokenizes and appends verbatim.
                let delta_tokens = match resident.tokenize(&rendered) {
                    Ok(tokens) => tokens,
                    Err(fault) => {
                        eprintln!("{}", decode_fault_line(&fault));
                        return Err(());
                    }
                };
                let path_tokens: Vec<TokenId> = path.iter().map(|t| TokenId(*t)).collect();
                let mut cancel = SeamCancel {
                    socket: decode,
                    refeed_turn: Some(&turn),
                    cancelled: false,
                    fatal: false,
                    halt: None,
                };
                // The field's intermediate crosses exactly as a generation's
                // does where the election stands, the realized rank being
                // the recorded token's, which is the comparison the reader
                // pass runs.
                let stream_fatal = std::cell::Cell::new(false);
                let mut on_field = |position: u64, ranked: Vec<(u32, f32)>, realized: u32| {
                    if stream_fatal.get() {
                        return;
                    }
                    let frame = TokenAnswer::Field {
                        position,
                        ranked: ranked
                            .into_iter()
                            .map(|(token, probability)| weaver_types::Candidate {
                                token,
                                probability,
                            })
                            .collect(),
                        realized,
                    };
                    if send_answer(decode, &frame).is_err() {
                        stream_fatal.set(true);
                    }
                };
                // **The same ordinal count the generations share**, per
                // `weaver-spu-Spec` sections 8.5 and 4.6: the sequence of
                // calls is the thing a replay reissues, so a re-fed second
                // generation of a turn derives the seed the source's second
                // generation drew, or the recomputed draws prove nothing.
                let generation_in_turn = match &mut standing.turn_generations {
                    Some((held, count)) if *held == turn => {
                        *count += 1;
                        *count
                    }
                    slot => {
                        *slot = Some((turn.clone(), 0));
                        0
                    }
                };
                let generation_seed =
                    weaver_spu::sampling::derived_seed(sampling.seed, &turn, generation_in_turn);
                // **The column message, one per sampled position where the
                // ask stood**, per the decode contract's third intermediate:
                // it carries its position like the field's and closes
                // nothing, and where the ask does not stand the session
                // takes nothing and this closure never runs.
                let mut on_column = |position: u64, layers: Vec<Vec<f32>>| {
                    if stream_fatal.get() {
                        return;
                    }
                    let frame = TokenAnswer::Column { position, layers };
                    if send_answer(decode, &frame).is_err() {
                        stream_fatal.set(true);
                    }
                };
                let generated = match standing
                    .lanes
                    .session_mut(resolved)
                    .expect("the scale's context stands")
                    .refeed(
                        &delta_tokens,
                        &path_tokens,
                        standing.stop.terminator,
                        &mut cancel,
                        PositionedSinks {
                            field: match effective.field_depth {
                                Some(d) => Some((d as usize, &mut on_field as FieldSink)),
                                None => None,
                            },
                            on_column: &mut on_column,
                        },
                        SamplerBuild {
                            seed: generation_seed,
                            sampling,
                        },
                    ) {
                    Ok(generated) => generated,
                    Err(DecodeFault::Overflow {
                        resident,
                        requested,
                        capacity,
                    }) => {
                        let refusal = TokenRefusal::Overflow {
                            resident: resident as u64,
                            requested: requested as u64,
                            capacity: capacity as u64,
                        };
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                        continue;
                    }
                    Err(fault) => {
                        eprintln!("{}", decode_fault_line(&fault));
                        return Err(());
                    }
                };
                if finish_refeed(
                    decode,
                    &turn,
                    standing
                        .lanes
                        .session(resolved)
                        .expect("the scale's context stands"),
                    &generated,
                    &cancel,
                    stream_fatal.get(),
                )? {
                    continue;
                }
                // Only a complete path reaches emission parsing and measured
                // generation construction. A later Cancel answers at rest.
                // The same conversion and mark as a generation's (#493).
                let (emission, invalid_utf8) = match resident.emission(&path_tokens) {
                    Ok(converted) => converted,
                    Err(fault) => {
                        eprintln!("{}", decode_fault_line(&fault));
                        return Err(());
                    }
                };
                let finish = match generated.stopped {
                    Stopped::Complete => Finish::Completed,
                    Stopped::Cancelled | Stopped::CapacityReached => Finish::Stopped,
                    Stopped::LimitReached => Finish::Length,
                };
                let ran = standing
                    .lanes
                    .session(resolved)
                    .expect("the scale's context stands");
                let adapter = adapter_at(resident, resolved);
                let measurement = render_measurement(
                    resident,
                    adapter.as_ref(),
                    ran.blocks(),
                    &delta_tokens,
                    &generated,
                    rendered.len(),
                );
                let measurement = match serde_json::value::RawValue::from_string(measurement) {
                    Ok(raw) => raw,
                    Err(_) => {
                        eprintln!(
                            "{}",
                            serde_json::json!({"decode_fault": "measurement did not render"})
                        );
                        return Err(());
                    }
                };
                // The request block renders on the generation's own rule,
                // the effective values this crate holds, so the re-fed
                // record is checkable against the source record field for
                // field, `generation_seed` included.
                let request = match serde_json::value::RawValue::from_string(
                    serde_json::json!({
                        "rendered": rendered,
                        "template": standing.template,
                        "adapter": request_adapter(adapter.as_ref()).unwrap_or_default(),
                        "sampling": {
                            "temperature": sampling.temperature,
                            "top_k": sampling.top_k,
                            "top_p": sampling.top_p,
                            "repetition_penalty": sampling.repetition_penalty,
                            "repetition_window": sampling.repetition_window,
                            "seed": sampling.seed,
                            "generation_seed": generation_seed,
                        },
                        "stop": {
                            "max_tokens": effective.session.max_tokens_per_turn,
                            "stop_tokens": standing
                                .stop
                                .tokens
                                .iter()
                                .map(|t| t.0)
                                .collect::<Vec<u32>>(),
                            "terminator": standing.stop.terminator.0,
                        },
                    })
                    .to_string(),
                ) {
                    Ok(raw) => raw,
                    Err(_) => {
                        eprintln!(
                            "{}",
                            serde_json::json!({"decode_fault": "request did not render"})
                        );
                        return Err(());
                    }
                };
                // A re-feed's answer carries the parse and its report as a
                // generation's does, per Spec section 5.
                // A re-feed holds no terminator of the source's, so it infers
                // no closer, per Spec section 5 (#144).
                let (content, unrecovered) = answer_parts(standing.renderer.parse(&emission, None));
                // **The answer's own variant**, per `weaver-types-Spec`: a
                // supplied path never wears a sampled path's clothes, so
                // the collapse the diagnostic exists to catch is not
                // representable on the seam.
                let answer = TokenAnswer::ReFed(Generation {
                    emission,
                    finish,
                    content,
                    unrecovered,
                    request,
                    measurement,
                    resident: ran.resident_len() as u64,
                    capacity: ran.capacity() as u64,
                    invalid_utf8,
                    scale: resolved,
                });
                if send_answer(decode, &answer).is_err() {
                    return Err(());
                }
            }

            TokenDirective::Cancel { .. } => {
                // At rest, a cancel answers at rest: a clean close rather
                // than a refusal, the operator's intent satisfied by the
                // state either way.
                if send_answer(decode, &TokenAnswer::AtRest).is_err() {
                    return Err(());
                }
            }

            // **The replay's scale directives**, per the adapter scale
            // amendment SCL-2: `OpenScale` makes the context a recorded
            // `model.context` names and answers its opening, and `CloseScale`
            // closes it. Each judges its number as a generation's scale is
            // judged, and the declared scale is out of order for both.
            TokenDirective::OpenScale { scale } => {
                let standing = opened.as_mut().expect("at rest implies an open session");
                let outcome = standing.lanes.resolve(Some(scale)).and_then(|resolved| {
                    let scale = resolved.expect("a number resolves to a number");
                    standing
                        .lanes
                        .open(scale, |scale| {
                            resident.open_scaled_session(effective.session.context_capacity, scale)
                        })
                        .map_err(|(refusal, fault)| {
                            scale_context_failed(&refusal, fault.as_ref());
                            refusal
                        })
                });
                let sent = match outcome {
                    Ok(opening) => send_answer(decode, &TokenAnswer::ScaleOpened(opening)),
                    Err(refusal) => send_refusal(decode, &refusal),
                };
                if sent.is_err() {
                    return Err(());
                }
            }
            TokenDirective::CloseScale { scale } => {
                let standing = opened.as_mut().expect("at rest implies an open session");
                let outcome = standing.lanes.resolve(Some(scale)).and_then(|resolved| {
                    let scale = resolved.expect("a number resolves to a number");
                    standing.lanes.close(scale).map(|()| scale)
                });
                let sent = match outcome {
                    Ok(scale) => send_answer(decode, &TokenAnswer::ScaleClosed { scale }),
                    Err(refusal) => send_refusal(decode, &refusal),
                };
                if sent.is_err() {
                    return Err(());
                }
            }

            TokenDirective::Flush { keep, scale } => {
                let standing = opened.as_mut().expect("at rest implies an open session");
                let resolved = match standing.lanes.resolve(scale) {
                    Ok(resolved) => resolved,
                    Err(refusal) => {
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                        continue;
                    }
                };
                let (session, on_load) = match standing.lanes.cut(resolved) {
                    Ok(cut) => cut,
                    Err(refusal) => {
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                        continue;
                    }
                };
                let resident_before = session.resident_len() as u64;
                // Saturating, not truncating: a keep past the platform's
                // range must stay large so the session's upper clamp cuts
                // nothing, where a truncation could cut more than asked.
                let keep = usize::try_from(keep).unwrap_or(usize::MAX);
                match session.flush(keep) {
                    Ok(()) => {
                        // Both counts from the one authority, per the decode
                        // contract: the harness authors the record's flush
                        // event from exactly them.
                        let flushed = TokenAnswer::Flushed {
                            resident_before,
                            resident_after: session.resident_len() as u64,
                            scale: resolved,
                        };
                        if send_answer(decode, &flushed).is_err() {
                            return Err(());
                        }
                    }
                    // **A cut that fails on another context closes that
                    // context alone** (SCL-3): its history is gone, and the
                    // load's context and the session stand.
                    Err(fault) if !on_load => {
                        let scale = resolved.expect("another context has a number");
                        eprintln!("{}", decode_fault_line(&fault));
                        let refusal = standing.lanes.cut_failed(scale);
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                    }
                    Err(fault) => {
                        // A failed flush closes the session, and a session
                        // this process cannot restore to its fixed outcome is
                        // a service it stops providing.
                        eprintln!("{}", decode_fault_line(&fault));
                        return Err(());
                    }
                }
            }
            TokenDirective::Elide { from, to, scale } => {
                let standing = opened.as_mut().expect("at rest implies an open session");
                let resolved = match standing.lanes.resolve(scale) {
                    Ok(resolved) => resolved,
                    Err(refusal) => {
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                        continue;
                    }
                };
                let (session, on_load) = match standing.lanes.cut(resolved) {
                    Ok(cut) => cut,
                    Err(refusal) => {
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                        continue;
                    }
                };
                // Saturating for the reason the flush's keep saturates, and
                // in the direction that refuses rather than the one that
                // removes: a bound past the platform's range stays large, so
                // a span naming it fails the resident check instead of
                // wrapping onto a region that exists.
                // **The asked span is kept whole and only the judged copy
                // narrows.** Saturating for the reason the flush's keep
                // saturates, and in the direction that refuses rather than
                // the one that removes: a bound past the platform's range
                // stays large, so a span naming it fails the resident check
                // instead of wrapping onto a region that exists. The refusal
                // below reports `from` and `to` as they arrived, because a
                // loop told its span was `usize::MAX` on a narrow target
                // learns nothing about the span it sent.
                let judged_from = usize::try_from(from).unwrap_or(usize::MAX);
                let judged_to = usize::try_from(to).unwrap_or(usize::MAX);
                match session.elide(judged_from, judged_to) {
                    Ok((resident_before, resident_after)) => {
                        // Both counts from the one authority, and no span:
                        // the harness named it and writes the record's
                        // `elision` event from its own ask, per the decode
                        // contract's rule that each party writes what it is
                        // the authority on.
                        let elided = TokenAnswer::Elided {
                            resident_before: resident_before as u64,
                            resident_after: resident_after as u64,
                            scale: resolved,
                        };
                        if send_answer(decode, &elided).is_err() {
                            return Err(());
                        }
                    }
                    // **An unremovable span is a refusal and the session
                    // stands**, which is where this parts company with the
                    // flush: the ask was answerable and wrong rather than the
                    // session being unwell, and a refusal leaves the session
                    // as the directive found it.
                    Err(DecodeFault::UnremovableSpan {
                        prefix, resident, ..
                    }) => {
                        let refusal = TokenRefusal::UnremovableSpan {
                            from,
                            to,
                            prefix,
                            resident,
                        };
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                    }
                    Err(fault) if !on_load => {
                        let scale = resolved.expect("another context has a number");
                        eprintln!("{}", decode_fault_line(&fault));
                        let refusal = standing.lanes.cut_failed(scale);
                        if send_refusal(decode, &refusal).is_err() {
                            return Err(());
                        }
                    }
                    Err(fault) => {
                        // A re-establish that failed partway leaves the
                        // backend and the session's account disagreeing, and
                        // that session stops being served.
                        eprintln!("{}", decode_fault_line(&fault));
                        return Err(());
                    }
                }
            }
        }
    }
}

/// The admission headroom this process runs with.
///
/// **A host's fact, arriving on argv**, per `weaver-harness-Spec` section 2.2:
/// the room to leave spare on a device is a property of the host and two agents
/// sharing one cannot sensibly disagree about it, so it travels the worker's
/// vector rather than a declaration. A deployment supplying none leaves the
/// compiled default standing, which is what every deployment had before the
/// vector existed.
///
/// **A supplied value that is not a byte count refuses to serve.** The
/// alternative is a process running on a number nobody wrote, and an admission
/// judged against a headroom the deployment did not ask for is worse than a
/// refused start because nothing downstream could tell.
fn headroom_from_arguments() -> Result<u64, String> {
    headroom_from(std::env::args().skip(1))
}

/// **The whole vector is read before anything is returned.** An earlier
/// wording answered on the first parameter it understood, so a vector carrying
/// a misspelled one after it was served the value and never saw the mistake,
/// which is the failure the worker's own parser refuses by name. A parameter
/// stated twice is refused for the same reason: taking the first silently
/// picks for a deployment that plainly meant one of them.
fn headroom_from(arguments: impl Iterator<Item = String>) -> Result<u64, String> {
    let mut arguments = arguments.peekable();
    let mut headroom: Option<u64> = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--headroom-bytes" => {
                let value = arguments
                    .next()
                    .ok_or_else(|| "--headroom-bytes takes a value".to_string())?;
                let parsed = value
                    .parse::<u64>()
                    .map_err(|_| format!("--headroom-bytes wants a byte count, got {value}"))?;
                if headroom.replace(parsed).is_some() {
                    return Err("--headroom-bytes is stated twice".to_string());
                }
            }
            other => return Err(format!("unknown parameter {other}")),
        }
    }
    Ok(headroom.unwrap_or(HEADROOM_BYTES))
}

fn main() -> ExitCode {
    // Entry adopts both ends and performs its two sets before the first read.
    // A refusal here is a refusal to serve: the count check failing means the
    // harness's fork discipline failed upstream, and this process is not the
    // one to continue past it.
    let headroom = match headroom_from_arguments() {
        Ok(headroom) => headroom,
        Err(complaint) => {
            eprintln!(
                "{}",
                serde_json::json!({"refusal": "bad_parameter", "detail": complaint})
            );
            return ExitCode::FAILURE;
        }
    };
    // SAFETY: this executable has only parsed argv since exec. Its fd3/fd4 are
    // the harness's unwrapped inherited ends; no file owner or worker exists yet.
    let inherited = match unsafe { channel::adopt() } {
        Ok(inherited) => inherited,
        Err(fault) => {
            eprintln!("{}", entry_refusal_line(&fault));
            return ExitCode::FAILURE;
        }
    };
    // **The placement observer is a serving fact**, per the adapter binding
    // amendment ADP-2: installed before any backend call, whether or not the
    // binding carries an adapter, keeping lines only inside the placement
    // window and forwarding every line to standard error.
    #[cfg(feature = "gguf")]
    if let Err(detail) =
        weaver_spu::lora::observation::install(weaver_spu::lora::observation::Retention::Window)
    {
        eprintln!(
            "{}",
            serde_json::json!({"refusal": "placement_observer", "detail": detail})
        );
        return ExitCode::FAILURE;
    }
    serve(inherited, headroom)
}

/// The account of an admit refusal that stays on this side of the seam, per
/// Spec section 3: one typed line for the cases whose floor conversion drops
/// what the operator needs, and nothing for the rest. The artifact cases name
/// the path the step failed on, the step, and the identity this process runs
/// under, because the fault admin's root-side look cannot see is a directory
/// this uid is denied.
fn admit_refusal_line(refusal: &weaver_spu::residency::AdmitRefusal) -> Option<String> {
    use weaver_spu::residency::AdmitRefusal;
    let artifact = |name: &str, path: &str, step: &str| {
        serde_json::json!({
            "refusal": name,
            "path": path,
            "step": step,
            // The effective pair, because the kernel judged the lookup on
            // it: a real uid that differs names an identity that was not
            // the one refused.
            "uid": nix::unistd::geteuid().as_raw(),
            "gid": nix::unistd::getegid().as_raw(),
        })
        .to_string()
    };
    match refusal {
        AdmitRefusal::Unresolvable { path, step } => {
            Some(artifact("artifact_unresolvable", path, step))
        }
        AdmitRefusal::Unreadable { path, step } => {
            Some(artifact("artifact_unreadable", path, step))
        }
        AdmitRefusal::LoadFailed { detail } => {
            Some(serde_json::json!({"refusal": "load_failed", "detail": detail}).to_string())
        }
        // **The family the artifact declared and the peer that was asked**,
        // per issue #507: the floor's word for it is `ArtifactUnreadable`,
        // which says nothing about either, and an operator told only that
        // reads it as a corrupt file. The other family refusals predate this
        // arm and none of them has a producer this act built, so widening it
        // to them is orthogonal work with its own branch.
        AdmitRefusal::Family(family::FamilyRefusal::BackendDoesNotServe { family, backend }) => {
            Some(
                serde_json::json!({
                    "refusal": "backend_does_not_serve_family",
                    "family": family.0,
                    "backend": backend,
                })
                .to_string(),
            )
        }
        // **The placement refusals name the binding's ordinals and every
        // figure the judgment read**, per the device pair amendment: the
        // operator meets DeviceCannotAdmit for each, and this line says
        // which device and which condition.
        AdmitRefusal::Mask(refusal) => Some(
            serde_json::json!({
                "refusal": "device_mask",
                "order": refusal.found.order,
                "visible": refusal.found.visible,
                "expected_order": weaver_spu::devices::ORDER_VALUE,
                "expected_visible": refusal.expected,
            })
            .to_string(),
        ),
        AdmitRefusal::DeviceRefused(refusal) => Some(device_refusal_line(refusal)),
        // **The adapter's artifact and the check that refused it**, per the
        // adapter binding amendment ADP-2: the floor answers one of three
        // refusals the base also meets, and this line says it was the
        // adapter, at which stage, and as which identity.
        AdmitRefusal::Adapter(failure) => Some(adapter_refusal_line(failure)),
        _ => None,
    }
}

/// The account of an adapter refusal: its artifact as declared, its LORA-2
/// stage and detail, and the effective pair the checks ran as.
fn adapter_refusal_line(failure: &weaver_spu::lora::Failure) -> String {
    serde_json::json!({
        "refusal": "adapter",
        "path": failure.path.to_string_lossy(),
        "stage": failure.stage,
        "detail": failure.detail,
        "uid": failure.uid,
        "gid": failure.gid,
    })
    .to_string()
}

/// The account of a refusal the driver answered, by binding ordinal.
fn device_refusal_line(refusal: &weaver_spu::devices::DeviceRefusal) -> String {
    use weaver_spu::devices::DeviceRefusal;
    match refusal {
        DeviceRefusal::Unreachable { ordinal } => {
            serde_json::json!({"refusal": "device_unreachable", "ordinal": ordinal})
        }
        DeviceRefusal::NoRoom {
            ordinal,
            free,
            needed,
            total,
        } => serde_json::json!({
            "refusal": "device_no_room",
            "ordinal": ordinal,
            "free": free,
            "needed": needed,
            "total": total,
        }),
        DeviceRefusal::NoPeerAccess { from, to } => {
            serde_json::json!({"refusal": "device_no_peer_access", "from": from, "to": to})
        }
        DeviceRefusal::Mismatched { members } => serde_json::json!({
            "refusal": "device_members_differ",
            "members": members
                .iter()
                .map(|(ordinal, identity)| serde_json::json!({
                    "ordinal": ordinal,
                    "name": identity.name,
                    "compute_capability": [identity.capability.0, identity.capability.1],
                    "total": identity.total,
                }))
                .collect::<Vec<_>>(),
        }),
    }
    .to_string()
}

/// A refusal before any channel is trusted goes to standard error, because the
/// lifecycle channel is exactly what this path could not establish.
fn entry_refusal_line(fault: &EntryFault) -> String {
    match fault {
        EntryFault::DescriptorCountWrong { found } => format!(
            "{{\"refusal\":\"descriptors_unusable\",\"held_beyond_standard_streams\":{found}}}"
        ),
        EntryFault::DescriptorsUnusable => "{\"refusal\":\"descriptors_unusable\"}".to_string(),
        EntryFault::AlreadyAdopted => "{\"refusal\":\"descriptors_already_adopted\"}".to_string(),
        EntryFault::HygieneFailed => "{\"refusal\":\"boundary_unverified\"}".to_string(),
    }
}

/// The one loop. One directive at a time against one resident session.
fn serve(inherited: Inherited, headroom: u64) -> ExitCode {
    let Inherited { lifecycle, decode } = inherited;

    let mut residency = Residency::new();
    let mut position = SeamPosition::BeforeAdmit;
    let mut effective: Option<Effective> = None;

    loop {
        let envelope = match lifecycle.recv() {
            Ok(envelope) => envelope,
            Err(ChannelFault::Closed) => {
                // The harness owns this process's lifetime, so a closed channel
                // is an orderly exit rather than a retry or a failure.
                return ExitCode::SUCCESS;
            }
            Err(fault) => {
                // Truncated or undecodable. Faults are below the exchange
                // layer, per Spec section 9: neither is a message, so neither
                // is answered on an exchange, and a channel this process cannot
                // read faithfully is a channel it stops serving.
                eprintln!("{}", fault_line(&fault));
                return ExitCode::FAILURE;
            }
        };

        let payload = dispatch(
            &mut position,
            &mut residency,
            &envelope,
            &mut effective,
            headroom,
        );
        let admitted_now = matches!(payload, Payload::Answer(LifecycleAnswer::Admitted));
        if answer(&lifecycle, envelope.exchange, payload).is_err() {
            return ExitCode::FAILURE;
        }
        if admitted_now {
            // The residency stands, so the decode phase owns the process
            // until the harness closes its decode end, the session ending
            // with the run. The lifecycle seam is silent between admit and
            // release by both contracts' ordering, and the release arrives
            // here once the phase returns clean.
            let resident = residency.resident().expect("the admit just confirmed");
            let effective = effective.as_ref().expect("the admit resolved them");
            if serve_decode(&decode, resident, effective).is_err() {
                return ExitCode::FAILURE;
            }
        }
    }
}

/// **The parse's two crossings, built at the one site both the generation and
/// the re-feed answer from**, per Spec section 5 on the operator's ruling of
/// 2026-10-13 (#31): the content in emission order, text as `Text`, a
/// recovered call as `ToolCall` and an unrecovered one as `UnrecoveredCall`,
/// and the report, one entry per unrecovered block in the same order, its
/// reason and grammar carried onto the floor's types. Nothing of it reaches
/// standard error, the report's one home being the record.
fn answer_parts(
    parsed: family::Parsed,
) -> (
    Vec<weaver_traits::ContentBlock>,
    Vec<weaver_types::UnrecoveredCall>,
) {
    let content = parsed
        .content
        .into_iter()
        .map(|piece| match piece {
            family::Content::Text(text) => weaver_traits::ContentBlock::Text { text },
            family::Content::Call { name, arguments } => {
                weaver_traits::ContentBlock::ToolCall(weaver_traits::ToolCall {
                    name: name.0,
                    arguments,
                })
            }
            family::Content::Unrecovered { fragment } => {
                weaver_traits::ContentBlock::UnrecoveredCall { fragment }
            }
        })
        .collect();
    let unrecovered = parsed
        .unrecovered
        .into_iter()
        .map(|entry| weaver_types::UnrecoveredCall {
            fragment: entry.fragment,
            reason: match entry.reason {
                family::Reason::Unclosed => weaver_types::UnrecoveredReason::Unclosed,
                family::Reason::Unparsed(detail) => {
                    weaver_types::UnrecoveredReason::Unparsed { detail }
                }
            },
            grammar: weaver_types::CallGrammar {
                family: entry.grammar.family.to_string(),
                open: entry.grammar.open.to_string(),
                close: entry.grammar.close.map(str::to_string),
            },
        })
        .collect();
    (content, unrecovered)
}

/// **The condition the drawn stop names**, as the family declared it, or
/// none where no stop ended the generation or the token names no promoted
/// condition, per Spec section 5: what the parse reads to meet a closer that
/// came as the stop.
fn ended_by(stop: &StopSet, drawn: Option<TokenId>) -> Option<&'static str> {
    let drawn = drawn?;
    stop.named
        .iter()
        .find(|(_, token)| *token == drawn)
        .map(|(condition, _)| *condition)
}

fn fault_line(fault: &ChannelFault) -> String {
    match fault {
        ChannelFault::Truncated { bound } => {
            format!("{{\"fault\":\"truncated\",\"bound\":{bound}}}")
        }
        ChannelFault::Undecodable => "{\"fault\":\"undecodable\"}".to_string(),
        ChannelFault::Closed => "{\"fault\":\"closed\"}".to_string(),
    }
}

fn answer(
    lifecycle: &LifecycleChannel,
    exchange: ExchangeId,
    payload: Payload,
) -> Result<(), ChannelFault> {
    lifecycle.send(&OrganEnvelope {
        exchange,
        position: Position::Close,
        payload,
    })
}

/// **The two exchanges of `weaver-harness-spu-contract`, judged against the
/// seam's recorded position first.**
///
/// The contract's vocabulary clause draws admit and release on the directive,
/// and section 9's state machine says which is in order when. Everything else,
/// including a well-formed directive at the wrong position, a directive that
/// does not open its exchange, and an exchange claiming an opener that is not
/// the harness, refuses as `OutOfOrder` before residency is reached.
///
/// The match carries no wildcard arm, so a case added to loop 0 breaks this
/// crate loudly in the act that edits the floor.
fn dispatch(
    position: &mut SeamPosition,
    residency: &mut Residency,
    envelope: &OrganEnvelope,
    effective: &mut Option<Effective>,
    headroom: u64,
) -> Payload {
    // A directive opens its exchange, and only the harness opens on this
    // channel. Anything else is the peer speaking out of turn.
    if envelope.position != Position::Open || envelope.exchange.opener != Opener::Harness {
        return Payload::Refusal(LifecycleRefusal::OutOfOrder);
    }
    let Payload::Directive(directive) = &envelope.payload else {
        return Payload::Refusal(LifecycleRefusal::OutOfOrder);
    };

    match (*position, directive) {
        (SeamPosition::BeforeAdmit, LifecycleDirective::Admit { instruction }) => {
            // The election arrives beside the binding inside the instruction,
            // per `weaver-harness-spu-contract` section 2, so the judgment
            // receives what the operator declared rather than the placeholder
            // the routeless seam once forced. The judgment itself runs inside
            // admit, at charter step 3, before any device is taken.
            let decoder = &instruction.decoder;
            // **The elections resolve before a device is taken.** A parameter
            // this binary left tunable with nothing supplied, or a count
            // supplied as a fraction or a negative, refuses the load naming the
            // parameter. Refusing here rather than at open keeps a
            // declaration's mistake from costing the admit's device work.
            let resolved = match resolve_effective(&decoder.tunable_values) {
                Ok(resolved) => resolved,
                Err(refusal) => {
                    let knob = match refusal {
                        KnobRefusal::Unsupplied { knob } => knob,
                        KnobRefusal::NotACount { knob, .. } => knob,
                    };
                    // The one admission is spent whatever it answered, this
                    // route included: a declaration refused here has had its
                    // admission and a second attempt is out of order, the same
                    // invariant the artifact refusal below keeps.
                    *position = SeamPosition::AdmitRefused;
                    return Payload::Refusal(LifecycleRefusal::ConfigInvalid {
                        field: Some(weaver_types::FieldName(format!("tunable-values.{knob}"))),
                    });
                }
            };
            // **No sampling value reaches this crate at admit**, per
            // `weaver-spu-Spec` section 8 and `weaver-harness-spu-contract`
            // section 2: the harness takes the six names out of the map
            // before it forwards the instruction, so a name standing here
            // would be a value arriving by two routes. The field's depth is
            // judged at each generation against the `top_k` it carries.
            if let Some(name) = weaver_types::SAMPLING_DEFAULT_NAMES
                .iter()
                .find(|name| decoder.tunable_values.contains_key(**name))
            {
                *position = SeamPosition::AdmitRefused;
                return Payload::Refusal(LifecycleRefusal::ConfigInvalid {
                    field: Some(weaver_types::FieldName(format!("tunable-values.{name}"))),
                });
            }
            match residency.admit(
                &decoder.model_binding,
                Headroom(headroom),
                resolved.session.context_capacity,
                ReadoutElection(decoder.residual_readout_election),
                decoder.surprisal_election,
            ) {
                Ok(_) => {
                    *position = SeamPosition::Admitted;
                    let mut resolved = resolved;
                    resolved.field_depth = decoder.field_election.as_ref().map(|e| e.depth);
                    resolved.refeed_permission = decoder.refeed_permission;
                    resolved.column_permission = decoder.column_permission;
                    resolved.readout_elected = decoder.residual_readout_election;
                    *effective = Some(resolved);
                    Payload::Answer(LifecycleAnswer::Admitted)
                }
                Err(refusal) => {
                    // The account of a refusal dies at the floor conversion,
                    // whose closed set carries no detail field, so it lands
                    // on standard error first, per Spec section 3: an operator
                    // meeting DeviceCannotAdmit for a corrupt artifact should
                    // not be sent to look at a healthy card, and one meeting
                    // ArtifactUnresolvable should read which path and which
                    // uid rather than a sound binding refused for no reason.
                    if let Some(line) = admit_refusal_line(&refusal) {
                        eprintln!("{line}");
                    }
                    // The one admission is spent whatever it answered.
                    *position = SeamPosition::AdmitRefused;
                    Payload::Refusal(refusal.into())
                }
            }
        }
        (SeamPosition::Admitted, LifecycleDirective::Release) => match residency.release() {
            Ok(()) => {
                *position = SeamPosition::Released;
                Payload::Answer(LifecycleAnswer::Released)
            }
            Err(refusal) => Payload::Refusal(refusal),
        },

        // Every other pairing is out of order for the seam's recorded
        // position: a release before any admit, a second admit whatever the
        // first answered, anything after a release, and every directive the
        // contract does not draw. The directive is refused before it reaches
        // residency, which is what not-queued means.
        (
            _,
            LifecycleDirective::Admit { .. }
            | LifecycleDirective::Release
            | LifecycleDirective::Enter { .. }
            | LifecycleDirective::Leave { .. }
            | LifecycleDirective::Stop { .. }
            | LifecycleDirective::Observe
            | LifecycleDirective::Raise { .. }
            | LifecycleDirective::Lower
            | LifecycleDirective::Load { .. }
            | LifecycleDirective::Unload { .. }
            | LifecycleDirective::Validate { .. }
            | LifecycleDirective::Show { .. }
            | LifecycleDirective::SavePoint { .. }
            | LifecycleDirective::SavePointVerb { .. }
            | LifecycleDirective::Restore { .. }
            | LifecycleDirective::PlanUpdate { .. }
            | LifecycleDirective::ForceUnload { .. }
            | LifecycleDirective::JoinLeave { .. }
            | LifecycleDirective::Quiesce,
        ) => Payload::Refusal(LifecycleRefusal::OutOfOrder),
    }
}

#[cfg(test)]
mod tests;
