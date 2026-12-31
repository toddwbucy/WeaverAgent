//! Placement facts on the existing decode owner, under SPU-RENDER,
//! SPU-OPEN and SPU-MEASURE. The serial dispatcher carries these facts on the
//! existing decode wire without retaining a proposal or changing the session.

use weaver_spu::decoder::backend::{DecodeFault, TokenId};
use weaver_spu::decoder::scales::Lanes;
use weaver_spu::decoder::session::Session;
use weaver_spu::family::{self, Family, Rendered};
use weaver_spu::residency::{Resident, StopSet};
use weaver_spu::sampling::EffectiveSessionParameters;
use weaver_traits::Message;
use weaver_types::{Opened, SessionId, TokenRefusal, TurnKey};

/// The same owner the decode loop establishes after a successful Open. The
/// resident borrowed by its session also supplies its renderer and tokenizer.
pub(super) struct OpenedSession<'r> {
    /// The session's contexts, one per scale (the adapter scale amendment
    /// SCL-3): the load's, which every caller without a scale reaches, and at
    /// most one more.
    pub(super) lanes: Lanes<'r>,
    resident: &'r Resident,
    pub(super) renderer: &'static dyn Family,
    /// The declared template carried in the request record; rendering itself
    /// belongs to the selected family.
    pub(super) template: &'static str,
    generation_opener: &'static str,
    parameters: EffectiveSessionParameters,
    /// Counted from zero within a turn and reset when the turn changes. A
    /// placement query must not advance this seed-derivation ordinal.
    pub(super) turn_generations: Option<(TurnKey, u64)>,
    /// Promoted once at open against this artifact's vocabulary.
    pub(super) stop: StopSet,
}

#[derive(Debug, PartialEq)]
pub(super) enum PlacementFailure {
    Render(TokenRefusal),
    Decode(DecodeFault),
}

#[derive(Debug, PartialEq)]
pub(super) struct PreparedDelta {
    pub(super) rendered: String,
    pub(super) tokens: Vec<TokenId>,
}

/// The one identity render and the exact vector passed to prefix prefill.
pub(super) struct PreparedIdentity {
    pub(super) rendered: String,
    pub(super) tokens: Vec<TokenId>,
}

// The dispatcher renders these private facts into the shared wire shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct OpenFacts {
    pub(super) prefix_tokens: u64,
    pub(super) capacity: u64,
    pub(super) generation_limit: u64,
    pub(super) terminal_tokens: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DeltaMeasured {
    pub(super) resident: u64,
    pub(super) prefix_tokens: u64,
    pub(super) keep: u64,
    pub(super) input_tokens: u64,
    pub(super) capacity: u64,
}

impl<'r> OpenedSession<'r> {
    /// The identity as the prefix's tokens, which touches no context. **Every
    /// refusal of an open is met here**, so a reopen learns it while the old
    /// session still stands.
    pub(super) fn prepare(
        resident: &'r Resident,
        messages: &[Message],
    ) -> Result<PreparedIdentity, PlacementFailure> {
        let renderer = (resident.declaration.renderer)();
        prepare_identity(renderer, messages, |text| resident.tokenize(text))
    }

    /// Return evidence only after the exact prepared prefix has been seated.
    /// No temporary render, token vector or evidence is retained in the owner.
    pub(super) fn seat(
        resident: &'r Resident,
        parameters: EffectiveSessionParameters,
        prepared: &PreparedIdentity,
        column_ask: bool,
        session_id: SessionId,
    ) -> Result<(Self, Opened), DecodeFault> {
        let renderer = (resident.declaration.renderer)();
        let mut session = resident.open_session(parameters.context_capacity)?;
        session.open(&prepared.tokens)?;
        let stop = resident.stop_set(renderer)?;
        if column_ask {
            session.ask_columns();
        }
        let standing = Self::from_open(
            session,
            &prepared.tokens,
            column_ask,
            resident,
            parameters,
            stop,
        );
        let facts = standing.open_facts()?;
        let session_blocks = standing.lanes.load().blocks();
        let evidence = open_evidence(
            session_id,
            facts,
            resident.declaration.template,
            &resident.artifact.display().to_string(),
            &resident.weights_hash.0,
            resident.adapter(),
            session_blocks,
            prepared,
        )?;
        Ok((standing, evidence))
    }

    pub(super) fn from_open(
        session: Session<'r>,
        prefix: &[TokenId],
        column_ask: bool,
        resident: &'r Resident,
        parameters: EffectiveSessionParameters,
        stop: StopSet,
    ) -> Self {
        let declared = resident.adapter().map(|adapter| adapter.scale);
        Self {
            lanes: Lanes::new(session, declared, prefix.to_vec(), column_ask),
            resident,
            renderer: (resident.declaration.renderer)(),
            template: resident.declaration.template,
            generation_opener: resident.declaration.generation_opener,
            parameters,
            turn_generations: None,
            stop,
        }
    }

    /// Render the whole generation input once and tokenize it, its outside
    /// text as plain text. The caller owns this temporary; measurement returns
    /// only its count and retains nothing.
    pub(super) fn prepare_delta(
        &self,
        delta: &[Message],
        tool_schemas: &[String],
    ) -> Result<PreparedDelta, PlacementFailure> {
        prepare_generation(
            self.renderer,
            self.generation_opener,
            delta,
            tool_schemas,
            |rendered| self.resident.tokenize_rendered(rendered),
        )
    }

    /// The load's context, which a caller naming no scale reaches.
    #[cfg(all(test, feature = "cuda"))]
    pub(super) fn session(&self) -> &Session<'r> {
        self.lanes.load()
    }

    /// The load's context, to drive.
    #[cfg(all(test, feature = "cuda"))]
    pub(super) fn session_mut(&mut self) -> &mut Session<'r> {
        self.lanes.load_mut()
    }

    /// **The measurement at a resolved scale**, read through
    /// [`Lanes::measure`] (SCL-2).
    pub(super) fn measure_delta(
        &self,
        keep: u64,
        delta: &[Message],
        tool_schemas: &[String],
        resolved: weaver_spu::decoder::scales::Resolved,
    ) -> Result<DeltaMeasured, PlacementFailure> {
        let position = self
            .lanes
            .measure(resolved, keep)
            .map_err(PlacementFailure::Render)?
            .map_err(PlacementFailure::Decode)?;
        let prepared = self.prepare_delta(delta, tool_schemas)?;
        let input_tokens = count(prepared.tokens.len()).map_err(PlacementFailure::Decode)?;
        Ok(DeltaMeasured {
            resident: position.resident,
            prefix_tokens: position.prefix_tokens,
            keep: position.keep,
            input_tokens,
            capacity: position.capacity,
        })
    }

    pub(super) fn open_facts(&self) -> Result<OpenFacts, DecodeFault> {
        let position = self.lanes.load().placement_position(0)?;
        Ok(OpenFacts {
            prefix_tokens: position.prefix_tokens,
            capacity: position.capacity,
            generation_limit: count(self.parameters.max_tokens_per_turn)?,
            terminal_tokens: 1,
        })
    }
}

/// **What stands is dropped before its successor is made**, since one card may
/// not hold two contexts (`weaver-spu-Spec` section 4.2). A maker that fails
/// leaves nothing standing.
pub(super) fn replace<T, V, E>(
    standing: &mut Option<T>,
    make: impl FnOnce() -> Result<(T, V), E>,
) -> Result<V, E> {
    drop(standing.take());
    let (made, evidence) = make()?;
    *standing = Some(made);
    Ok(evidence)
}

/// The seated identity is the operator's own words, so it is tokenized as one
/// text with every marker in it read as a marker, per SPU-OPEN.
pub(super) fn prepare_identity(
    renderer: &dyn Family,
    messages: &[Message],
    tokenize: impl FnOnce(&str) -> Result<Vec<TokenId>, DecodeFault>,
) -> Result<PreparedIdentity, PlacementFailure> {
    let rendered = renderer
        .render_identity(messages)
        .map_err(|refusal| PlacementFailure::Render(refusal.into()))?;
    let tokens = tokenize(&rendered).map_err(PlacementFailure::Decode)?;
    Ok(PreparedIdentity { rendered, tokens })
}

// Each argument after the counts is one member of the two boxes, taken in
// the order they are written, so a bundle would only rename the list.
#[allow(clippy::too_many_arguments)]
pub(super) fn open_evidence(
    session: SessionId,
    facts: OpenFacts,
    template: &str,
    model: &str,
    weights_hash: &str,
    adapter: Option<&weaver_spu::lora::RecordedAdapter>,
    blocks: Option<&weaver_spu::decoder::backend::Blocks>,
    prepared: &PreparedIdentity,
) -> Result<Opened, DecodeFault> {
    if facts.prefix_tokens != count(prepared.tokens.len())? {
        return Err(DecodeFault::Engine {
            detail: "Open prefix count disagrees with prefill input".into(),
        });
    }
    let encoding = |error: serde_json::Error| DecodeFault::Engine {
        detail: format!("Open evidence encoding failed: {error}"),
    };
    // Write the organ-owned shape in its declared field order. serde_json
    // escapes each string and writes numeric u32/u64 values without a second
    // token vector or a floor mirror of the SPU's evidence vocabulary.
    let mut request = b"{\"rendered\":".to_vec();
    serde_json::to_writer(&mut request, &prepared.rendered).map_err(encoding)?;
    request.extend_from_slice(b",\"template\":");
    serde_json::to_writer(&mut request, template).map_err(encoding)?;
    request.push(b'}');

    let mut measurement = b"{\"model\":".to_vec();
    serde_json::to_writer(&mut measurement, model).map_err(encoding)?;
    measurement.extend_from_slice(b",\"weights_hash\":");
    serde_json::to_writer(&mut measurement, weights_hash).map_err(encoding)?;
    // ADP-3: the adapter identity beside the base's, always present.
    measurement.extend_from_slice(b",\"adapter\":");
    weaver_spu::lora::RecordedAdapter::write_member(adapter, &mut measurement).map_err(encoding)?;
    // SPU-OPEN: the residency's engine and device blocks, the same bytes every
    // generation of the session carries (Spec sections 3.1 and 6).
    weaver_spu::decoder::backend::Blocks::write_members(blocks, &mut measurement);
    measurement.extend_from_slice(b",\"prefix_token_ids\":[");
    for (index, token) in prepared.tokens.iter().enumerate() {
        if index != 0 {
            measurement.push(b',');
        }
        serde_json::to_writer(&mut measurement, &token.0).map_err(encoding)?;
    }
    measurement
        .extend_from_slice(b"],\"blocks\":[{\"label\":\"identity-prefix\",\"start\":0,\"end\":");
    serde_json::to_writer(&mut measurement, &count(prepared.rendered.len())?).map_err(encoding)?;
    measurement.extend_from_slice(b"}]}");
    let raw = |bytes| {
        let text = String::from_utf8(bytes).map_err(|error| DecodeFault::Engine {
            detail: format!("Open evidence encoding is not UTF-8: {error}"),
        })?;
        serde_json::value::RawValue::from_string(text).map_err(encoding)
    };
    let request = raw(request)?;
    let measurement = raw(measurement)?;
    Ok(Opened {
        session,
        prefix_tokens: facts.prefix_tokens,
        capacity: facts.capacity,
        generation_limit: facts.generation_limit,
        terminal_tokens: facts.terminal_tokens,
        request,
        measurement,
    })
}

fn count(value: usize) -> Result<u64, DecodeFault> {
    u64::try_from(value).map_err(|_| DecodeFault::Engine {
        detail: "token count does not fit the placement contract".into(),
    })
}

/// This private sequencing seam also lets the host instrument observe the
/// single tokenizer call over the complete render without fabricating a
/// Resident.
pub(super) fn prepare_generation(
    renderer: &dyn Family,
    generation_opener: &str,
    delta: &[Message],
    tool_schemas: &[String],
    tokenize: impl FnOnce(&Rendered) -> Result<Vec<TokenId>, DecodeFault>,
) -> Result<PreparedDelta, PlacementFailure> {
    let rendered = family::render_generation(renderer, delta, tool_schemas, generation_opener)
        .map_err(|refusal| PlacementFailure::Render(refusal.into()))?;
    let tokens = tokenize(&rendered).map_err(PlacementFailure::Decode)?;
    Ok(PreparedDelta {
        rendered: rendered.into_text(),
        tokens,
    })
}
