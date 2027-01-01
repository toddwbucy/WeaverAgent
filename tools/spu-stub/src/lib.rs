//! A stand-in SPU for live contract tests. It speaks the SPU's two seams,
//! `weaver-coordinator-spu-contract` (descriptor 3, the lifecycle channel) and
//! `weaver-coordinator-spu-decode-contract` (descriptor 4, the decode socket),
//! with the floor's own wire types, and reads no model, touches no device and
//! opens no network socket.
//!
//! Each generation's emission is a run of [`PATTERN`] whose length the turn's
//! user text names (`size:<bytes>`), so a test can put a line of a known size
//! into the record. The request can carry a run of the same pattern too
//! (`request:<bytes>`). See the package README for the rules.

use std::os::fd::{AsRawFd, BorrowedFd};

use nix::sys::socket::{MsgFlags, recv, send};
use serde_json::value::RawValue;
use weaver_traits::{ContentBlock, Message, Role, ToolCall};
use weaver_types::{
    DECODE_MESSAGE_BOUND, ExchangeId, Finish, Generation, LifecycleAnswer, LifecycleDirective,
    LifecycleRefusal, MAX_ENVELOPE_BYTES, Opened, Opener, OrganEnvelope, Payload, Position,
    SamplingMember, SegmentPreamble, SessionId, TokenAnswer, TokenDirective, TokenRefusal,
};

/// The 16-byte ASCII pattern. Byte `i` of an emission (or of the request's
/// pad) is `PATTERN[i % 16]`, so a reader regenerates the bytes from the
/// length alone.
pub const PATTERN: &[u8; 16] = b"0123456789abcdef";

/// The emission's length where the turn's user text names none.
pub const DEFAULT_EMISSION_BYTES: usize = 64;

/// Room kept inside the decode message bound for everything in a `Generated`
/// frame except the emission and the request's pad: the turn's rendering, the
/// counts and the JSON around them.
pub const FRAME_MARGIN: usize = 256 * 1024;

/// The emission and the request's pad share this budget:
/// `DECODE_MESSAGE_BOUND - FRAME_MARGIN`, 8,126,464 bytes. The emission is
/// capped at it, and the pad at what the emission leaves.
pub const SIZE_BUDGET: usize = DECODE_MESSAGE_BOUND - FRAME_MARGIN;

/// The context capacity where the admit's `tunable-values` names none.
pub const DEFAULT_CAPACITY: u64 = 32_768;

/// The generation ceiling where the admit's `tunable-values` names none.
pub const DEFAULT_GENERATION_LIMIT: u64 = 4_096;

/// The name the stub gives itself in `template`, `model` and `weights_hash`,
/// so a record it wrote never reads as a real model's.
pub const NAME: &str = "weaver-spu-stub";

/// The fixed token id each output position carries, and the terminator.
const OUTPUT_TOKEN: u32 = 1;
const TERMINATOR: u32 = 2;

/// `len` bytes of the pattern, starting at its first byte.
pub fn pattern(len: usize) -> String {
    let mut out = String::with_capacity(len);
    let whole = std::str::from_utf8(PATTERN).expect("the pattern is ASCII");
    for _ in 0..len / PATTERN.len() {
        out.push_str(whole);
    }
    out.push_str(&whole[..len % PATTERN.len()]);
    out
}

/// The text of the last user message in `messages`: its text blocks joined in
/// order. `None` where no user message stands.
pub fn last_user_text(messages: &[Message]) -> Option<String> {
    let message = messages.iter().rev().find(|m| m.role == Role::User)?;
    let mut text = String::new();
    for block in &message.content {
        if let ContentBlock::Text { text: piece } = block {
            text.push_str(piece);
        }
    }
    Some(text)
}

/// The number `key` names in `text`: the first occurrence of `key` followed
/// by at least one ASCII digit, read as a decimal count. A count past `u64`
/// saturates, so it is capped like any other large one.
pub fn named_count(text: &str, key: &str) -> Option<u64> {
    let mut rest = text;
    while let Some(at) = rest.find(key) {
        let after = &rest[at + key.len()..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            let count = after[..digits].bytes().fold(0u64, |n, d| {
                n.saturating_mul(10).saturating_add(u64::from(d - b'0'))
            });
            return Some(count);
        }
        rest = &rest[at + key.len()..];
    }
    None
}

/// The tool call the delta's last user text asks for: `call:<tool> <arguments>`,
/// the arguments being the rest of the text, handed on as they stand. `None`
/// where no `call:` is followed by a name and a space. A tool round's delta
/// holds no user message, so the turn ends after one call.
pub fn named_call(delta: &[Message]) -> Option<ToolCall> {
    let text = last_user_text(delta)?;
    let (_, rest) = text.split_once("call:")?;
    let (name, arguments) = rest.split_once(' ')?;
    (!name.is_empty()).then(|| ToolCall {
        name: name.to_string(),
        arguments: arguments.to_string(),
    })
}

/// What one generation emits: the emission's length and the request pad's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sizes {
    pub emission: usize,
    pub pad: usize,
}

/// The sizes the delta's last user text names, capped by [`SIZE_BUDGET`]:
/// the emission first, then the pad within what the emission leaves.
pub fn sizes(delta: &[Message]) -> Sizes {
    let text = last_user_text(delta).unwrap_or_default();
    let budget = SIZE_BUDGET as u64;
    let emission = named_count(&text, "size:")
        .map_or(DEFAULT_EMISSION_BYTES as u64, |n| n.min(budget)) as usize;
    let pad =
        named_count(&text, "request:").map_or(0, |n| n.min(budget - emission as u64)) as usize;
    Sizes { emission, pad }
}

/// A message's rendering for the stub's request: `role:` and its text blocks,
/// one line per message. No family template is applied.
pub fn render(messages: &[Message]) -> String {
    let mut out = String::new();
    for message in messages {
        let role = serde_json::to_value(&message.role)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        out.push_str(&role);
        out.push(':');
        for block in &message.content {
            if let ContentBlock::Text { text } = block {
                out.push_str(text);
            }
        }
        out.push('\n');
    }
    out
}

fn raw(value: &serde_json::Value) -> Box<RawValue> {
    RawValue::from_string(value.to_string()).expect("serde_json renders valid JSON")
}

/// The run's facts once admitted.
#[derive(Debug, Clone)]
pub struct Admitted {
    pub capacity: u64,
    pub generation_limit: u64,
}

/// A tunable value as a positive count, or `None`.
fn count_value(values: &std::collections::BTreeMap<String, f64>, name: &str) -> Option<u64> {
    let value = *values.get(name)?;
    (value.is_finite() && value >= 1.0 && value.fract() == 0.0 && value <= u64::MAX as f64)
        .then_some(value as u64)
}

/// The lifecycle seam's recorded position, as the real SPU's
/// (`crates/weaver-spu/src/main.rs`, `SeamPosition`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seam {
    BeforeAdmit,
    Admitted,
    Released,
}

/// One lifecycle directive's answer: `Admit` answers `Admitted` before any
/// admit, `Release` answers `Released` once admitted, and everything else
/// answers `OutOfOrder`, as the real SPU's `dispatch` does.
pub fn lifecycle_answer(
    seam: &mut Seam,
    envelope: &OrganEnvelope,
    admitted: &mut Option<Admitted>,
) -> Payload {
    if envelope.position != Position::Open || envelope.exchange.opener != Opener::Coordinator {
        return Payload::Refusal(LifecycleRefusal::OutOfOrder);
    }
    let Payload::Directive(directive) = &envelope.payload else {
        return Payload::Refusal(LifecycleRefusal::OutOfOrder);
    };
    match (*seam, directive) {
        (Seam::BeforeAdmit, LifecycleDirective::Admit { instruction }) => {
            let values = &instruction.decoder.tunable_values;
            *admitted = Some(Admitted {
                capacity: count_value(values, "context-capacity").unwrap_or(DEFAULT_CAPACITY),
                generation_limit: count_value(values, "max-tokens-per-turn")
                    .unwrap_or(DEFAULT_GENERATION_LIMIT),
            });
            *seam = Seam::Admitted;
            Payload::Answer(LifecycleAnswer::Admitted)
        }
        (Seam::Admitted, LifecycleDirective::Release) => {
            *seam = Seam::Released;
            Payload::Answer(LifecycleAnswer::Released)
        }
        _ => Payload::Refusal(LifecycleRefusal::OutOfOrder),
    }
}

/// The answer to a lifecycle envelope, closing its exchange.
pub fn close(exchange: ExchangeId, payload: Payload) -> OrganEnvelope {
    OrganEnvelope {
        exchange,
        position: Position::Close,
        payload,
    }
}

/// What a decode directive is answered with: one or more frames, each the
/// bytes of a `TokenAnswer` or a bare `TokenRefusal`.
pub type Frames = Vec<Vec<u8>>;

fn answer(answer: &TokenAnswer) -> Vec<u8> {
    serde_json::to_vec(answer).expect("a decode answer renders")
}

fn refusal(refusal: &TokenRefusal) -> Vec<u8> {
    serde_json::to_vec(refusal).expect("a decode refusal renders")
}

/// The decode session: one open, then generations against a resident count
/// that grows by the delta's messages, one output token and the terminator.
#[derive(Debug)]
pub struct Decode {
    admitted: Admitted,
    open: Option<Open>,
}

#[derive(Debug)]
struct Open {
    prefix: u64,
    resident: u64,
}

impl Decode {
    pub fn new(admitted: Admitted) -> Self {
        Decode {
            admitted,
            open: None,
        }
    }

    /// The frames that answer one directive.
    pub fn handle(&mut self, directive: TokenDirective) -> Frames {
        let capacity = self.admitted.capacity;
        let Some(open) = self.open.as_mut() else {
            return match directive {
                TokenDirective::Open {
                    session, messages, ..
                } => self.open(session, &messages),
                _ => vec![refusal(&TokenRefusal::NotOpen)],
            };
        };
        match directive {
            TokenDirective::Open { .. } => vec![refusal(&TokenRefusal::OutOfOrder)],
            TokenDirective::AppendAndGenerate {
                delta,
                sampling,
                max_tokens,
                scale,
                ..
            } => {
                if scale.is_some() {
                    return vec![refusal(&TokenRefusal::ScaleWithoutAdapter)];
                }
                if let Some(member) = sampling.out_of_range() {
                    return vec![refusal(&TokenRefusal::SamplingOutOfRange { member })];
                }
                if max_tokens == 0 || max_tokens > self.admitted.generation_limit {
                    return vec![refusal(&TokenRefusal::SamplingOutOfRange {
                        member: SamplingMember::MaxTokens,
                    })];
                }
                let added = delta.len() as u64 + 2;
                if open.resident + added > capacity {
                    return vec![refusal(&TokenRefusal::Overflow {
                        resident: open.resident,
                        requested: added,
                        capacity,
                    })];
                }
                let input_from = open.resident;
                open.resident += added;
                let sizes = sizes(&delta);
                vec![generated(
                    &delta,
                    &sampling,
                    max_tokens,
                    input_from,
                    open.resident,
                    capacity,
                    sizes,
                )]
            }
            TokenDirective::MeasureDelta {
                keep, delta, scale, ..
            } => {
                if scale.is_some() {
                    return vec![refusal(&TokenRefusal::ScaleWithoutAdapter)];
                }
                let keep = keep.clamp(open.prefix, open.resident);
                vec![answer(&TokenAnswer::DeltaMeasured {
                    resident: open.resident,
                    prefix_tokens: open.prefix,
                    keep,
                    input_tokens: delta.len() as u64 + 1,
                    capacity,
                    scale: None,
                })]
            }
            // No re-feed permission is ever admitted here, the registry's
            // first arm.
            TokenDirective::ReFeed { .. } => vec![refusal(&TokenRefusal::RefeedPermissionAbsent)],
            TokenDirective::Cancel { .. } => vec![answer(&TokenAnswer::AtRest)],
            TokenDirective::Flush { keep, scale } => {
                if scale.is_some() {
                    return vec![refusal(&TokenRefusal::ScaleWithoutAdapter)];
                }
                let before = open.resident;
                open.resident = keep.clamp(open.prefix, open.resident);
                vec![answer(&TokenAnswer::Flushed {
                    resident_before: before,
                    resident_after: open.resident,
                    scale: None,
                })]
            }
            TokenDirective::Elide { from, to, scale } => {
                if scale.is_some() {
                    return vec![refusal(&TokenRefusal::ScaleWithoutAdapter)];
                }
                if from < open.prefix || to > open.resident || from >= to {
                    return vec![refusal(&TokenRefusal::UnremovableSpan {
                        from,
                        to,
                        prefix: open.prefix,
                        resident: open.resident,
                    })];
                }
                let before = open.resident;
                open.resident -= to - from;
                vec![answer(&TokenAnswer::Elided {
                    resident_before: before,
                    resident_after: open.resident,
                    scale: None,
                })]
            }
            TokenDirective::OpenScale { .. } | TokenDirective::CloseScale { .. } => {
                vec![refusal(&TokenRefusal::ScaleWithoutAdapter)]
            }
        }
    }

    /// The open's evidence, shaped to pass the harness's check
    /// (`crates/weaver-coordinator/src/open_evidence.rs`): one prefix token per
    /// identity message, one terminal token, the request's two members, the
    /// measurement's seven, and the one identity block spanning the rendering.
    fn open(&mut self, session: SessionId, messages: &[Message]) -> Frames {
        let capacity = self.admitted.capacity;
        let prefix = messages.len() as u64;
        if prefix > capacity {
            return vec![refusal(&TokenRefusal::Overflow {
                resident: 0,
                requested: prefix,
                capacity,
            })];
        }
        let rendered = render(messages);
        let ids: Vec<u32> = (0..messages.len() as u32).collect();
        let opened = Opened {
            session,
            prefix_tokens: prefix,
            capacity,
            generation_limit: self.admitted.generation_limit,
            terminal_tokens: 1,
            request: raw(&serde_json::json!({ "rendered": rendered, "template": NAME })),
            measurement: raw(&serde_json::json!({
                "model": NAME,
                "weights_hash": NAME,
                "adapter": null,
                "engine": null,
                "device": null,
                "prefix_token_ids": ids,
                "blocks": [{ "label": "identity-prefix", "start": 0, "end": rendered.len() }],
            })),
        };
        self.open = Some(Open {
            prefix,
            resident: prefix,
        });
        vec![answer(&TokenAnswer::Opened(opened))]
    }
}

/// One `Generated` frame, within [`DECODE_MESSAGE_BOUND`] wherever it can be.
/// Where the turn's rendering is so large that the capped sizes would still
/// pass the bound, the pad and then the emission shrink by the overshoot until
/// it fits. **Where both are spent and it still passes**, the frame comes back
/// as it is, and its send faults `Truncated`, this side's fault past the total
/// bound, rather than the frame being built again for ever (CodeRabbit on
/// #844).
fn generated(
    delta: &[Message],
    sampling: &weaver_types::Sampling,
    max_tokens: u64,
    input_from: u64,
    resident: u64,
    capacity: u64,
    mut sizes: Sizes,
) -> Vec<u8> {
    let rendered = render(delta);
    let input: Vec<u64> = (input_from..input_from + delta.len() as u64).collect();
    loop {
        let mut request = serde_json::json!({
            "adapter": null,
            "rendered": rendered,
            "template": NAME,
            "sampling": {
                "temperature": sampling.temperature,
                "top_k": sampling.top_k,
                "top_p": sampling.top_p,
                "repetition_penalty": sampling.repetition_penalty,
                "repetition_window": sampling.repetition_window,
                "seed": sampling.seed,
                "generation_seed": sampling.seed,
            },
            "stop": { "max_tokens": max_tokens, "stop_tokens": [], "terminator": TERMINATOR },
        });
        if sizes.pad > 0 {
            request["pad"] = serde_json::Value::String(pattern(sizes.pad));
        }
        let measurement = serde_json::json!({
            "adapter": null,
            "engine": null,
            "device": null,
            "model": NAME,
            "weights_hash": NAME,
            "input_tokens": input,
            "output_tokens": [OUTPUT_TOKEN],
            // One token, which carries the whole emission.
            "output_token_bytes": [sizes.emission],
            "blocks": [{ "label": "turn-delta", "start": 0, "end": rendered.len() }],
            "timings": { "prefill_ns": "0", "decode_ns": "0" },
        });
        let frame = answer(&TokenAnswer::Generated(Generation {
            emission: pattern(sizes.emission),
            finish: Finish::Completed,
            content: named_call(delta)
                .map(ContentBlock::ToolCall)
                .into_iter()
                .collect(),
            unrecovered: Vec::new(),
            request: raw(&request),
            measurement: raw(&measurement),
            resident,
            capacity,
            scale: None,
            invalid_utf8: Vec::new(),
            difference: None,
        }));
        if frame.len() <= DECODE_MESSAGE_BOUND || sizes.pad == 0 && sizes.emission == 0 {
            return frame;
        }
        let mut over = frame.len() - DECODE_MESSAGE_BOUND;
        let from_pad = over.min(sizes.pad);
        sizes.pad -= from_pad;
        over -= from_pad;
        sizes.emission = sizes.emission.saturating_sub(over);
    }
}

/// A channel fault, as the real SPU's `ChannelFault`.
#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    Truncated,
    Undecodable,
    Closed,
}

/// One datagram, faulting on truncation and reading a zero-length datagram as
/// the peer's close.
pub fn recv_datagram(end: BorrowedFd<'_>) -> Result<Vec<u8>, Fault> {
    let mut buffer = vec![0u8; MAX_ENVELOPE_BYTES];
    let read = loop {
        match recv(end.as_raw_fd(), &mut buffer, MsgFlags::MSG_TRUNC) {
            Ok(read) => break read,
            Err(nix::errno::Errno::EINTR) => continue,
            Err(_) => return Err(Fault::Closed),
        }
    };
    if read > buffer.len() {
        return Err(Fault::Truncated);
    }
    if read == 0 {
        return Err(Fault::Closed);
    }
    buffer.truncate(read);
    Ok(buffer)
}

/// One datagram out.
pub fn send_datagram(end: BorrowedFd<'_>, body: &[u8]) -> Result<(), Fault> {
    loop {
        match send(end.as_raw_fd(), body, MsgFlags::MSG_NOSIGNAL) {
            Ok(_) => return Ok(()),
            Err(nix::errno::Errno::EINTR) => continue,
            Err(_) => return Err(Fault::Closed),
        }
    }
}

/// One decode message in: a datagram, or a segment series reassembled
/// (`weaver-types-Spec` section 4.4), validated as the real SPU validates it.
pub fn recv_message(end: BorrowedFd<'_>) -> Result<Vec<u8>, Fault> {
    let first = recv_datagram(end)?;
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&first) else {
        return Ok(first);
    };
    match value.as_object() {
        Some(object) if !object.contains_key("kind") => {}
        _ => return Ok(first),
    }
    let preamble: SegmentPreamble =
        serde_json::from_slice(&first).map_err(|_| Fault::Undecodable)?;
    let bytes = usize::try_from(preamble.bytes).map_err(|_| Fault::Undecodable)?;
    if bytes <= MAX_ENVELOPE_BYTES
        || bytes > DECODE_MESSAGE_BOUND
        || preamble.segments != bytes.div_ceil(MAX_ENVELOPE_BYTES) as u64
    {
        return Err(Fault::Undecodable);
    }
    let mut whole = Vec::with_capacity(bytes);
    for _ in 0..preamble.segments {
        whole.extend_from_slice(&recv_datagram(end)?);
        if whole.len() > bytes {
            return Err(Fault::Undecodable);
        }
    }
    if whole.len() != bytes {
        return Err(Fault::Undecodable);
    }
    Ok(whole)
}

/// One decode message out: a datagram within the envelope, a preamble and
/// its counted slices past it, and this side's fault past the total bound.
pub fn send_message(end: BorrowedFd<'_>, body: &[u8]) -> Result<(), Fault> {
    if body.len() <= MAX_ENVELOPE_BYTES {
        return send_datagram(end, body);
    }
    if body.len() > DECODE_MESSAGE_BOUND {
        return Err(Fault::Truncated);
    }
    let preamble = serde_json::to_vec(&SegmentPreamble {
        segments: body.len().div_ceil(MAX_ENVELOPE_BYTES) as u64,
        bytes: body.len() as u64,
    })
    .map_err(|_| Fault::Undecodable)?;
    send_datagram(end, &preamble)?;
    for slice in body.chunks(MAX_ENVELOPE_BYTES) {
        send_datagram(end, slice)?;
    }
    Ok(())
}

/// The decode phase: served from the admit until the harness closes its
/// decode end, which is the session ending with the run, as the real SPU's
/// `serve_decode`.
pub fn serve_decode(end: BorrowedFd<'_>, admitted: Admitted) -> Result<(), Fault> {
    let mut decode = Decode::new(admitted);
    loop {
        let frame = match recv_message(end) {
            Ok(frame) => frame,
            Err(Fault::Closed) => return Ok(()),
            Err(fault) => return Err(fault),
        };
        let directive: TokenDirective =
            serde_json::from_slice(&frame).map_err(|_| Fault::Undecodable)?;
        for out in decode.handle(directive) {
            send_message(end, &out)?;
        }
    }
}

/// The one loop: lifecycle directives one at a time, the decode phase entered
/// on the admit, and a clean exit when the harness closes the lifecycle end.
pub fn serve(lifecycle: BorrowedFd<'_>, decode: BorrowedFd<'_>) -> Result<(), Fault> {
    let mut seam = Seam::BeforeAdmit;
    let mut admitted = None;
    loop {
        let body = match recv_datagram(lifecycle) {
            Ok(body) => body,
            Err(Fault::Closed) => return Ok(()),
            Err(fault) => return Err(fault),
        };
        let envelope: OrganEnvelope =
            serde_json::from_slice(&body).map_err(|_| Fault::Undecodable)?;
        let payload = lifecycle_answer(&mut seam, &envelope, &mut admitted);
        let admitted_now = matches!(payload, Payload::Answer(LifecycleAnswer::Admitted));
        let out = serde_json::to_vec(&close(envelope.exchange, payload))
            .map_err(|_| Fault::Undecodable)?;
        if out.len() > MAX_ENVELOPE_BYTES {
            return Err(Fault::Truncated);
        }
        send_datagram(lifecycle, &out)?;
        if admitted_now {
            let facts = admitted.clone().expect("the admit just recorded its facts");
            serve_decode(decode, facts)?;
        }
    }
}

#[cfg(test)]
mod tests;
