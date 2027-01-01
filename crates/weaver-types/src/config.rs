//! conforms: types-config-format-toml
//! conforms: types-config-names-kebab
//! conforms: types-no-default-derive
//! conforms: types-config-parse-total
//!
//! The agent config: the declarative document that defines an agent, per
//! `weaver-types-Spec` section 2. Written by the operator, validated by admin
//! before a process exists, read by the harness for the elections it carries.
//! The format is TOML, elected against the charter's writer-audience criterion,
//! and the parser sits behind the non-default `config` cargo feature: only admin
//! and the harness parse the file, and the wire types below compile with the
//! feature off.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::identity::AccessRule;
use crate::wire::SessionId;

#[cfg(feature = "config")]
mod consults;
mod schema;
mod tables;
pub use schema::{
    AppendBinding, AppendInput, ColumnType, DeclaredColumn, DeclaredTable, FIXED_TABLES,
    FixedColumn, FixedTable, LOOPS_LAID, MAX_DECODES, MAX_DECODES_DEFAULT, NamedAppend, NamedQuery,
    NamedWrite, ParameterType, PartSpelling, QUERIES_BOUND, QUERIES_TABLE, QUERY_FRAME_BOUND,
    QueryParameter, RESERVED_TABLE_NAMES, RESERVED_TABLE_PREFIXES, RULE_MATCH_BOUND, RuleCondition,
    RuleCopy, RuleValue, SCHEMA_APPEND_BOUND, SCHEMA_COLUMN_BOUND, SCHEMA_ELECTION_BOUND,
    SCHEMA_FILE_BOUND, SCHEMA_QUERY_BOUND, SCHEMA_RULE_BOUND, SCHEMA_SQL_BOUND, SCHEMA_TABLE_BOUND,
    SCHEMA_WRITE_BOUND, SEARCH_RESERVED_NAMES, SEARCH_SHADOW_SUFFIXES, SchemaFile, SearchTokenizer,
    StateSchema, TRACE_KINDS, TableAccess, TableKey, TablePart, TableSearch, TraceRule,
    WRITE_FILLED_COLUMNS, WriteAction, WriteFault, approved_at_admitted, approved_by_admitted,
    fixed_table, is_identifier, loop_name_admitted, origin_admitted, part_spelling,
    schema_version_admitted, sha256_admitted, table_name_admitted, table_part, vocabulary_tables,
};
#[cfg(feature = "config")]
pub use schema::{fixed_tables_refusal, parse_schema};

pub use tables::{
    BEHAVIOUR_SIDES, Occasion, RowQuery, SETTING_NAMES, TableRow, TablesCheck, TablesRefused,
    TablesUnderCheck, check_tables, row_queries,
};

/// The declared surface of an agent.
///
/// Absence is a refusal rather than a default: an operator who stated no
/// residual readout has not thereby declined it, and admin refusing the load is
/// how that operator learns the file is incomplete. This is why the type derives
/// no `Default` and [`parse`] returns no partial value. The optional fields
/// are each optional by that rule's own exception, a governing document ruling
/// what absence means, and each names its ruling where it is declared.
///
/// Field names are kebab-case on disk and snake_case here, by explicit election,
/// and `deny_unknown_fields` is the fixed-surface mechanism: a field no organ
/// registered refuses rather than being ignored, so a typo in `tool-set`
/// cannot silently vanish, and the retired `permission-mode` refuses by name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct AgentConfig {
    pub session: SessionId,
    pub spu_instruction: SpuInstruction,
    /// The tools elected, per `weaver-types-Spec` section 2 (#29): only
    /// registered names ([`REGISTERED_TOOLS`]), judged at the parse. Absent
    /// is the empty list, nothing offered and nothing run, the ruled meaning
    /// of the field's absence.
    #[serde(default)]
    pub tool_set: Vec<ToolName>,
    /// **The most bytes of one tool answer the model is given**, per
    /// `weaver-types-Spec` section 2: one number for every elected tool.
    /// Absent, it is the default of [`TOOL_ANSWER_BYTES`], which
    /// [`AgentConfig::resolved_tool_answer_bytes`] answers. Its range is
    /// judged at the parse, and naming it with no tool elected refuses.
    #[serde(default)]
    pub tool_answer_bytes: Option<u64>,
    /// **The most time one turn's tool calls may take together**, in seconds,
    /// per `weaver-types-Spec` section 2. Absent, it is the default of
    /// [`TURN_TOOL_SECONDS`], which
    /// [`AgentConfig::resolved_turn_tool_seconds`] answers. Its range is
    /// judged at the parse, and naming it with no tool elected refuses.
    #[serde(default)]
    pub turn_tool_seconds: Option<u64>,
    /// What this load is for, per `weaver-types-Spec` section 2 and
    /// `weaver-agent-PRD` section 6: absence means serving, the ruled
    /// meaning of the field's absence. Admin resolves the absence at
    /// inventory, the one site, per
    /// `weaver-admin-Spec` section 7.
    #[serde(default)]
    pub binding_kind: Option<BindingKind>,
    /// Optional at the parse and conditional at the inventory: presence
    /// follows the resolved kind, a serving binding requiring it and a
    /// diagnostic binding excluding it, per `weaver-types-Spec` section 2.
    /// The parse checks each field alone, so the cross-field rule is admin's.
    #[serde(default)]
    pub gate_instruction: Option<GateInstruction>,
    /// The laid schema file's binding, per `weaver-types-Spec` section 2.1:
    /// absent until admin's `lay-schema` writes it, which a new agent's
    /// declaration is. A diagnostic declaration carrying it refuses at the
    /// parse, and whether the laid bytes match it is admin's judgment.
    #[serde(default)]
    pub state_schema: Option<StateSchema>,
    /// The store the state member stands on, per `weaver-types-Spec` section
    /// 2 and the ruling of 2026-09-04 that the store is a port: absent means
    /// the embedded engine with the member standing. This parse refuses an
    /// engine this build does not provide, `none` among them.
    #[serde(default)]
    pub state_store: Option<StateStore>,
    /// **The graceful unload's bounds**, per `weaver-types-Spec` section 2 as
    /// of the lifecycle act (2026-10-09): absent, the drain and the wind-down
    /// are unbounded and `force-unload` is the recourse. Admin carries what it
    /// parses here to the harness on the enter.
    #[serde(default)]
    pub lifecycle: Option<Lifecycle>,
    /// **Whether a turn sees the turns before it**, per `weaver-types-Spec`
    /// section 2 (#423, the operator's word of 2026-11-10): absent means
    /// `continuous`, the ruled meaning of the field's absence and what every
    /// load did before the election. Admin resolves the absence at the enter,
    /// so the worker never re-derives it.
    #[serde(default)]
    pub turn_context: Option<TurnContext>,
    /// **shell-con's bounds**, the `[shell-con]` table, per `weaver-types-Spec`
    /// section 2 and `weaver-gate-shell-con-contract` section 4: absent, every
    /// bound is the contract's default. Each key's range is judged at the
    /// parse, and a table where `tool-set` elects neither shell-con tool refuses.
    #[serde(default)]
    pub shell_con: Option<ShellConBounds>,
}

impl AgentConfig {
    /// The answer bound in force: the declared value, or the default of
    /// [`TOOL_ANSWER_BYTES`]. Admin carries it on each tool's grant.
    pub fn resolved_tool_answer_bytes(&self) -> u64 {
        self.tool_answer_bytes.unwrap_or(TOOL_ANSWER_BYTES.0)
    }

    /// The turn's tool time in force, in seconds: the declared value, or the
    /// default of [`TURN_TOOL_SECONDS`]. Admin carries it on the enter's
    /// serving binding.
    pub fn resolved_turn_tool_seconds(&self) -> u64 {
        self.turn_tool_seconds.unwrap_or(TURN_TOOL_SECONDS.0)
    }
}

/// **The turn-context election**, per `weaver-types-Spec` section 2 (#423):
/// `continuous` keeps the session's context accumulating turn by turn, which
/// is what every load did before the election, and `independent` returns the
/// decode context to the identity prefix before every turn, so each turn is
/// answered from the prefix the open seated and its own request alone.
/// Closed at two, and a value outside them refuses at the parse naming
/// `turn-context`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TurnContext {
    /// The absence's meaning.
    #[default]
    Continuous,
    Independent,
}

/// The `[lifecycle]` table: the seconds the drain (the quiesce's wait and the
/// turn's finish together) and the wind-down turn may each take, each optional
/// and held apart from the other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Lifecycle {
    #[serde(default)]
    pub drain_bound: Option<u64>,
    #[serde(default)]
    pub wind_down_bound: Option<u64>,
}

/// The store election, per `weaver-types-Spec` section 2: which port the
/// deployment elects. The service engine's `database` and `role` retired
/// with it (the operator's ruling of 2026-10-02 on #1) and left the grammar
/// on the ruling of 2026-10-08 on #1, so a declaration carrying either
/// refuses at the parse as an unknown field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct StateStore {
    pub engine: StoreEngine,
}

impl Default for StateStore {
    /// The embedded engine, which is what an absent election means.
    fn default() -> Self {
        StateStore {
            engine: StoreEngine::Sqlite,
        }
    }
}

/// The engines the state charter charters, closed at the one this build
/// provides, per `weaver-types-Spec` section 2. **Every agent has a state
/// member, and `none` retires** (the operator's ruling of 2026-12-02): a
/// declaration electing it, or any engine this build does not provide,
/// refuses at the parse `BadValue` naming `state-store.engine`. A further
/// engine is a state act before it is a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StoreEngine {
    Sqlite,
}

/// What a load is for, per `weaver-agent-PRD` section 6 as amended
/// 2026-08-24: a serving binding raises the whole interior and a diagnostic
/// binding raises it without Gate, for the replay apex section 8 places
/// outside the agent.
///
/// Closed at two variants because the apex names exactly two kinds: a third
/// kind is an apex act before it is a variant. Not an election - an election
/// turns an observation on or off inside a load whose shape is settled, and
/// the kind is the shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BindingKind {
    Serving,
    Diagnostic,
}

/// The probability field's election, per `weaver-types-Spec` section 2: how
/// many candidates are ranked and reported at each decode position.
///
/// **The depth has a floor and the floor is the sampling cutoff**, judged
/// by the SPU at admit per `weaver-spu-Spec` section 7.5 rather than here.
/// The sampler truncates before it draws, so top-k puts a real wall in the
/// field where the reported depth is an artifact of the reporting, and
/// telling them apart requires reporting past the wall.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct FieldElection {
    pub depth: u32,
}

/// The operator's election of payload key paths for the state tee, per
/// `weaver-types-Spec` section 2. The resolved default's spelling is fixed
/// there so two resolvers cannot disagree: `all_kinds` true and `keys`
/// empty. The empty list is only the default's spelling: `keys` stays
/// meaningful beside `all_kinds` true, each named kind adding payload
/// paths on top of the envelope every kind already crosses with. When the
/// block is present in the file, both members are required, the
/// required-field discipline resuming inside it.
///
/// **`carried` holds what the operator's rules read**, apart from `keys`
/// (`state-management-spec-16` TF-CARRY): each rule's kind with every payload
/// path its conditions and copies name, resolved by admin at the inventory
/// from the laid schema's rules ([`SchemaFile::carried`]) and never written by
/// the operator. Empty where the schema lays no rule, and where the enter
/// names none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct StateElection {
    pub all_kinds: bool,
    pub keys: Vec<ElectedKindConfig>,
    #[serde(default)]
    pub carried: Vec<ElectedKindConfig>,
}

impl Default for StateElection {
    fn default() -> Self {
        StateElection {
            all_kinds: true,
            keys: Vec::new(),
            carried: Vec::new(),
        }
    }
}

/// One kind's election: the kind as the canonical form spells it, and the
/// payload key paths elected for it, dotted from the payload root.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ElectedKindConfig {
    pub kind: String,
    pub paths: Vec<String>,
}

/// The SPU's section of the declaration, per `weaver-types-Spec` section 2:
/// an organ's fields are named together and cross together, the pattern
/// `gate_instruction` already takes. The operator writes it, admin validates
/// it, the harness carries it uninterpreted, and the SPU consumes it at
/// admit.
///
/// `decoder` names a role rather than a slot. The organ's domain is every
/// semantic operation in the text modality, and the decode role is the one
/// whose seam stands, so an embedder key arrives in the act that builds an
/// embedder rather than being carried empty here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct SpuInstruction {
    pub decoder: DecoderInstruction,
    /// The classify role, the section's second key, per `weaver-types-Spec`
    /// section 2 as of the classifier act: optional by presence, absence
    /// being the operator's declaration that the agent runs no classifier,
    /// per `weaver-spu-PRD` section 15.3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classify: Option<ClassifyInstruction>,
    /// The further models, each under its name, per `weaver-types-Spec`
    /// section 2. The decoder stays the one that talks. Empty writes no key,
    /// so a declaration that names none is the same bytes as one without the
    /// member.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub consults: std::collections::BTreeMap<String, ConsultInstruction>,
}

/// The most further models a declaration names.
pub const CONSULTS_BOUND: usize = 8;

/// One further model's declaration: its binding and its tunable values, both
/// required. The values mean what the decoder's mean and are held to the same
/// rules. The judgments are [`parse`]'s, in `config/consults.rs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ConsultInstruction {
    pub model_binding: ModelBinding,
    pub tunable_values: std::collections::BTreeMap<String, f64>,
}

/// The classify role's declaration: the model binding at the smaller size,
/// per `weaver-types-Spec` section 2. `max-tokens` is the longest text the
/// classifier takes, in the model's own tokens, and the classifier's room on
/// its card is judged by it. Absent, the model's own limit counts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ClassifyInstruction {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u64>,
    pub model_binding: ModelBinding,
}

/// The decode role's declaration: which model serves it and whether the
/// residual readout is elected for the load. Absence of either field refuses
/// the parse at any depth, the no-defaulting rule of `weaver-types-Spec`
/// section 2 surviving the nesting untouched.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct DecoderInstruction {
    pub model_binding: ModelBinding,
    pub residual_readout_election: bool,
    /// The probability field's election, per `weaver-types-Spec` section 2
    /// and `weaver-spu-PRD` section 13.11. Optional because the election is
    /// what makes the field exist and its absence is the ordinary posture
    /// rather than a value withheld, which is why it takes no default and
    /// its absence is not read as one.
    ///
    /// **It stands beside the readout's election and is never merged with
    /// it.** Each diagnostic election stands alone and none is bundled
    /// under a name for a set: a named set drifts as members join it, and
    /// every record already carrying the name becomes a record of
    /// something else without any event saying so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field_election: Option<FieldElection>,
    /// The per-position surprisal's election, per `weaver-types-Spec`
    /// section 2 and `weaver-spu-PRD` section 13.12. A bare boolean beside
    /// the field's option because a per-position reading has no size to
    /// declare: the vector exists at every position or at none.
    ///
    /// **This election runs the other way from the two above it.** They
    /// elect an observation into existence, so unelected there is nothing.
    /// This one elects a reading out: the vector was unconditional until
    /// 2026-08-21 and the default posture is now the smaller record, with
    /// the generation's perplexity standing in its place. `default` is
    /// therefore `false` and means the vector is not produced, which is
    /// what omitting the field says.
    #[serde(default)]
    pub surprisal_election: bool,
    /// The re-feed drive's permission, per `weaver-spu-PRD` section 13.14:
    /// admin's member and never the declaration's. It parses with `default`
    /// because one type serves the declaration and the seam, so a parse
    /// that refused the member would also refuse the instruction admin
    /// authored at the next seam, per `weaver-types-Spec` section 2 as
    /// corrected 2026-08-31. The declaration's refusal is admin's at the
    /// inventory, which refuses a granted permission naming this field,
    /// and admin's construction overwrites the member from the resolved
    /// kind, so a written `false` is inert and indistinguishable from
    /// absence, per `weaver-admin-Spec` section 7.
    #[serde(default)]
    pub refeed_permission: bool,
    /// The column stream's permission, per `weaver-spu-PRD` section 13.7:
    /// admin's member on exactly `refeed_permission`'s terms - parsed with
    /// `default` because one type serves the declaration and the seam,
    /// refused at admin's inventory where a declaration grants it, and
    /// written from the resolved binding kind at admin's construction, per
    /// `weaver-admin-Spec` section 7.
    #[serde(default)]
    pub column_permission: bool,
    /// Values for whatever parameters this deployment's SPU left tunable, per
    /// `weaver-types-Spec` section 2 and `weaver-spu-Spec` section 8. This is
    /// the route `Disposition::OperatorTunable` names, keyed by the
    /// parameter's name.
    ///
    /// **A map rather than a field per parameter**, because which parameters a
    /// binary leaves tunable is that binary's election and moves with a
    /// recompile: a floor type enumerating them would move with every
    /// deployment that changed its mind. Required like every field and may be
    /// empty, an empty map being a declaration that supplies nothing. A name
    /// this binary froze is ignored where it appears, frozen meaning compiled
    /// in and never carried, so a declaration cannot move what a deployment
    /// locked.
    pub tunable_values: std::collections::BTreeMap<String, f64>,
}

/// The six sampling defaults' names in `tunable_values`, per
/// `weaver-types-Spec` section 2: the harness loop's, never the SPU's.
pub const SAMPLING_DEFAULT_NAMES: [&str; 6] = [
    "temperature",
    "top-k",
    "top-p",
    "repetition-penalty",
    "repetition-window",
    "seed",
];

impl DecoderInstruction {
    /// The harness loop's sampling defaults, read from `tunable_values` and
    /// judged, per `weaver-coordinator-Spec` section 6.1.
    ///
    /// **A missing name, a count that is not one, or a value outside its range
    /// refuses naming `tunable-values.<name>`.** Nothing is defaulted. A count
    /// is judged before its cast, because a float cast to an integer answers
    /// for every input. The ranges are [`crate::Sampling::out_of_range`]'s, the
    /// rule the SPU judges every carried set by.
    ///
    /// **A real is judged as written, then narrowed.** The narrowing to `f32`
    /// rounds, so `top-p = 1.00000001` would become `1.0` and pass, and a
    /// `temperature` of `1e-50` would become `0.0`, which the engines read as
    /// greedy decoding. So the declared value must be in range itself, and a
    /// nonzero value must stay nonzero once narrowed. The narrowed set is then
    /// judged by the same rule, which refuses a value that narrowed past
    /// `f32`'s range to infinity, so `temperature = 1e39` never reaches the
    /// carried set.
    pub fn sampling_defaults(&self) -> Result<crate::Sampling, FieldName> {
        sampling_from(&self.tunable_values)
    }

    /// Take the six sampling defaults out of `tunable_values`, so no sampling
    /// value reaches the SPU at admit (`weaver-coordinator-spu-contract` section
    /// 2). The session parameters stay.
    pub fn without_sampling_defaults(&self) -> DecoderInstruction {
        let mut forwarded = self.clone();
        forwarded
            .tunable_values
            .retain(|name, _| !SAMPLING_DEFAULT_NAMES.contains(&name.as_str()));
        forwarded
    }
}

/// The six sampling defaults read from a map of tunable values and judged, a
/// refusal naming `tunable-values.<name>`. The rule is
/// [`DecoderInstruction::sampling_defaults`]'s, held by the decoder's map and
/// each consult's.
fn sampling_from(
    values: &std::collections::BTreeMap<String, f64>,
) -> Result<crate::Sampling, FieldName> {
    let named = |name: &str| FieldName(format!("tunable-values.{name}"));
    let value = |name: &str| values.get(name).copied().ok_or_else(|| named(name));
    let count = |name: &str, ceiling: f64| -> Result<f64, FieldName> {
        let v = value(name)?;
        if v.fract() != 0.0 || v < 0.0 || v >= ceiling {
            return Err(named(name));
        }
        Ok(v)
    };
    let real = |name: &str, in_range: fn(f64) -> bool| -> Result<f32, FieldName> {
        let v = value(name)?;
        let narrowed = v as f32;
        if !in_range(v) || (v != 0.0 && narrowed == 0.0) {
            return Err(named(name));
        }
        Ok(narrowed)
    };
    let sampling = crate::Sampling {
        temperature: real("temperature", crate::Sampling::temperature_in_range)?,
        top_k: count("top-k", 2f64.powi(32))? as u32,
        top_p: real("top-p", crate::Sampling::top_p_in_range)?,
        repetition_penalty: real(
            "repetition-penalty",
            crate::Sampling::repetition_penalty_in_range,
        )?,
        repetition_window: count("repetition-window", 2f64.powi(32))? as u32,
        seed: count("seed", 2f64.powi(64))? as u64,
    };
    if let Some(member) = sampling.out_of_range() {
        let name = match member {
            crate::SamplingMember::Temperature => "temperature",
            crate::SamplingMember::TopK => "top-k",
            crate::SamplingMember::TopP => "top-p",
            crate::SamplingMember::RepetitionPenalty => "repetition-penalty",
            crate::SamplingMember::RepetitionWindow => "repetition-window",
            crate::SamplingMember::MaxTokens => "max-tokens-per-turn",
            // The sampling values hold no scale, so their judgment never
            // names it. The adapter's scale is judged by `check_adapter`.
            crate::SamplingMember::Scale => "model-binding.adapter.scale",
        };
        return Err(named(name));
    }
    Ok(sampling)
}

crate::strict::closed_object! {
    /// The model artifact and the devices it is assigned to.
    ///
    /// The vector is ordered and the order is the shard order. An empty set is a
    /// parse error rather than a default, because a binding assigning no device is a
    /// declaration the operator did not finish, and defaulting it to device zero is
    /// the placement decision this crate exists not to make. Whether the devices
    /// exist and can shard is admission's; this crate answers well-formed only.
    ///
    /// **The adapter is optional and its absence is an omitted key**, per the
    /// adapter binding amendment ADP-1: absent, the load is base-only.
    /// Serialized, an absent adapter writes no `adapter` key, and a reader
    /// meeting `"adapter": null` refuses, since the record uses `null` for a
    /// stated absence and the binding does not. The table is boxed so a
    /// binding stays the size it was, since it rides inside the organ
    /// channel's payload enums.
    ///
    /// **`sha256` and `file-type` declare the base's bytes and precision**, on
    /// the operator's ruling of 2026-12-09 (`weaver-types-Spec` section 2):
    /// required on the serving decode binding, optional on the diagnostic one
    /// and refused on the classify and STE100 bindings, all judged at the
    /// parse (`check_base_members`). Absent, neither writes a key. The harness
    /// and the SPU carry both unjudged, and admin's `check-model` confirms them
    /// against the artifact.
    #[derive(Debug, Clone, PartialEq, Serialize)]
    #[serde(rename_all = "kebab-case")]
    pub struct ModelBinding {
        pub artifact: ArtifactRef,
        pub devices: Vec<DeviceOrdinal>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub sha256: Option<BaseDigest>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub file_type: Option<FileType>,
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            deserialize_with = "present_adapter"
        )]
        pub adapter: Option<Box<AdapterBinding>>,
    }
}

crate::strict::closed_object! {
    /// One LoRA adapter declared beside the base, per ADP-1: the four members
    /// LORA-1 names for the fixture request, in the declaration's grammar.
    ///
    /// The table is closed and every member is required: a present table with
    /// a member missing is a parse error, never a base-only fallback. The
    /// digests are the declaration's claims, which the SPU checks at
    /// admission. The shape is judged at the parse (`check_adapter`): each
    /// digest is 64 lowercase hexadecimal characters and the scale is finite.
    #[derive(Debug, Clone, PartialEq, Serialize)]
    #[serde(rename_all = "kebab-case")]
    pub struct AdapterBinding {
        /// One GGUF LoRA file, named explicitly, in the base's grammar.
        pub artifact: ArtifactRef,
        /// The adapter file's complete-bytes SHA-256.
        pub sha256: String,
        /// The base's SPU Spec 3 BLAKE3 identity the adapter was converted
        /// against.
        pub base_blake3: String,
        /// Read from a TOML float or integer and stored as f32. No default.
        pub scale: f32,
    }
}

/// **The base's SHA-256**, per `weaver-types-Spec` section 2: one digest where
/// the artifact is one file, and a list where it is several, one per shard in
/// split order or one per regular file in the canonical walk's order. Each is
/// 64 lowercase hexadecimal characters, judged at the parse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BaseDigest {
    File(String),
    Shards(Vec<String>),
}

impl BaseDigest {
    /// The digests in their declared order: one for a file, the list's
    /// otherwise.
    pub fn digests(&self) -> Vec<&str> {
        match self {
            BaseDigest::File(one) => vec![one.as_str()],
            BaseDigest::Shards(list) => list.iter().map(String::as_str).collect(),
        }
    }
}

/// **The precision the operator chose**, from a closed list, per
/// `weaver-types-Spec` section 2. Each name stands for one value of the GGUF
/// key `general.file_type` and, where it has one, one safetensors tensor type.
/// The list grows by addition, one row in the act that brings a precision into
/// the suite's support.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileType {
    #[serde(rename = "bf16")]
    Bf16,
    #[serde(rename = "f16")]
    F16,
    #[serde(rename = "q8_0")]
    Q8_0,
}

impl FileType {
    /// Every name, in the table's order.
    pub const ALL: [FileType; 3] = [FileType::Bf16, FileType::F16, FileType::Q8_0];

    /// The name as the declaration writes it.
    pub fn name(self) -> &'static str {
        match self {
            FileType::Bf16 => "bf16",
            FileType::F16 => "f16",
            FileType::Q8_0 => "q8_0",
        }
    }

    /// The name's value of the GGUF key `general.file_type`, the engine's
    /// `llama_ftype`.
    pub fn gguf_file_type(self) -> u64 {
        match self {
            FileType::Bf16 => 32,
            FileType::F16 => 1,
            FileType::Q8_0 => 7,
        }
    }

    /// The name's safetensors `dtype`, where it has one.
    pub fn safetensors_dtype(self) -> Option<&'static str> {
        match self {
            FileType::Bf16 => Some("BF16"),
            FileType::F16 | FileType::Q8_0 => None,
        }
    }

    /// The name a declaration writes, or nothing outside the list.
    pub fn from_name(name: &str) -> Option<FileType> {
        FileType::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// **A present `adapter` is an adapter and never `null`**, per ADP-1: the
/// table deserializes as itself, so a `null` meets the closed object's
/// refusal rather than reading as absence. Absence is the omitted key, which
/// the field's `default` answers.
fn present_adapter<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Box<AdapterBinding>>, D::Error> {
    <AdapterBinding as serde::Deserialize>::deserialize(deserializer)
        .map(|table| Some(Box::new(table)))
}

/// The instruction the gate resolves and never interprets beyond its fields.
///
/// The operator writes it, admin validates it, the harness carries it
/// uninterpreted, and the gate consumes it beside the socket the raise
/// directive carries, per `weaver-gate-Spec` section 3.
///
/// **The socket is not here, and that is the ruling of 2026-08-15.** Where a
/// door stands is the program's and only who may pass is the operator's, per
/// `weaver-gate-PRD` section 2. A pathname the operator wrote could sit
/// outside the unit's runtime directory, where it outlives its worker and
/// refuses the next bind, so the program places it inside and the hazard
/// becomes unreachable rather than checked for.
///
/// The group survives with one field rather than collapsing to a bare rule,
/// on the pattern `spu_instruction` takes, so a field the gate workflow adds
/// later has somewhere to land.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct GateInstruction {
    pub access_rule: AccessRule,
}

/// What an operator writes to name a model artifact. Resolution and readability
/// are the SPU's at admission, under the agent's identity, admin asking only that
/// it is named, per `weaver-admin-PRD` section 4.3. This crate answers well-formed
/// only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtifactRef(pub String);

/// An unsigned device number, so a negative one is a parse error rather than a
/// check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceOrdinal(pub u32);

/// A tool's name. It stays a name: the family parse mints one from every
/// emission, and the declaration's `tool-set` is judged against
/// [`REGISTERED_TOOLS`] at the parse, per `weaver-types-Spec` section 2.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolName(pub String);

/// **The shell's name**, `sh` (the operator's ruling of 2026-10-16 on #29):
/// the one source the parse, the gate and the harness each read.
pub const SHELL_TOOL: &str = "sh";

/// **shell-con's two tools** (`weaver-gate-shell-con-contract` section 2): the
/// one source the parse, the gate and the harness each read.
pub const RUN_PYTHON_TOOL: &str = "run_python";
pub const WRITE_FILE_TOOL: &str = "write_file";
/// The tools shell-con answers, either of which a `[shell-con]` table bounds.
pub const SHELL_CON_TOOLS: [&str; 2] = [RUN_PYTHON_TOOL, WRITE_FILE_TOOL];

/// **The tools a declaration may elect** (#29, the operator's rulings of
/// 2026-10-15 and 2026-10-16, and `weaver-types-Spec` section 2 for the
/// shell-con's two): the shell, `sh`, and shell-con's `run_python` and
/// `write_file`. A name outside this list refuses `BadValue` naming
/// `tool-set` at the parse.
pub const REGISTERED_TOOLS: [&str; 3] = [SHELL_TOOL, RUN_PYTHON_TOOL, WRITE_FILE_TOOL];

/// **`tool-answer-bytes`**, per `weaver-types-Spec` section 2, on the
/// operator's approval of 2026-12-25: its default and its range, both ends
/// inclusive, as (default, low, high), the order [`shell_con_bound`] answers in.
/// The one source the declaration's parse, its resolution and both grants'
/// parses read.
pub const TOOL_ANSWER_BYTES: (u64, u64, u64) = (16_384, 1_024, 61_440);

/// **`turn-tool-seconds`**, per `weaver-types-Spec` section 2, on the
/// operator's approval of 2026-12-25: its default and its range, both ends
/// inclusive, as (default, low, high). The default is under the shortest
/// connector wait the consumer states for a whole turn, 240 s. The one source
/// the declaration's parse, its resolution and the enter's parse read.
pub const TURN_TOOL_SECONDS: (u64, u64, u64) = (180, 1, 3_600);

/// **The `[shell-con]` table's keys**, per `weaver-types-Spec` section 2: each
/// key's name as the operator spells it, its default and its range, both ends
/// inclusive (`weaver-gate-shell-con-contract` section 4). The one source the
/// parse's range check and [`ShellConBounds::resolve`] read.
pub const SHELL_CON_BOUNDS: [(&str, u64, u64, u64); 7] = [
    ("clock-max-seconds", 240, 1, 3_600),
    ("tmp-bytes", 1_073_741_824, 67_108_864, 34_359_738_368),
    ("shm-bytes", 1_073_741_824, 67_108_864, 34_359_738_368),
    ("folder-bytes", 4_294_967_296, 67_108_864, 68_719_476_736),
    ("folder-files", 100_000, 1_000, 1_000_000),
    ("store-bytes", 17_179_869_184, 67_108_864, 1_099_511_627_776),
    (
        "memory-bytes",
        8_589_934_592,
        1_073_741_824,
        137_438_953_472,
    ),
];

/// **What `memory-bytes` holds beside the folder and the two temporaries**, 1
/// GiB: the room of the programs themselves and of shell-con.
pub const SHELL_CON_MEMORY_ROOM: u64 = 1_073_741_824;

/// **The `[shell-con.python]` table's keys**, `run_python`'s own limits, as
/// [`SHELL_CON_BOUNDS`] holds shell-con's. They stood in `[shell-con]` until
/// the config had a table of its own, so the parse also reads this to say
/// where such a key stands now.
pub const SHELL_CON_PYTHON_BOUNDS: [(&str, u64, u64, u64); 4] = [
    (
        "address-space-bytes",
        4_294_967_296,
        268_435_456,
        68_719_476_736,
    ),
    ("processes", 1_024, 16, 4_096),
    ("open-files", 1_024, 64, 65_536),
    ("file-size-bytes", 1_073_741_824, 1_048_576, 17_179_869_184),
];

/// **One key's row of [`SHELL_CON_BOUNDS`] or [`SHELL_CON_PYTHON_BOUNDS`]**, as
/// (default, low, high), read at compile time where a constant is derived from
/// a table. A key neither names fails the build.
pub const fn shell_con_bound(key: &str) -> (u64, u64, u64) {
    let mut at = 0;
    while at < SHELL_CON_BOUNDS.len() + SHELL_CON_PYTHON_BOUNDS.len() {
        let (name, default, low, high) = if at < SHELL_CON_BOUNDS.len() {
            SHELL_CON_BOUNDS[at]
        } else {
            SHELL_CON_PYTHON_BOUNDS[at - SHELL_CON_BOUNDS.len()]
        };
        if name.len() == key.len() {
            let (a, b) = (name.as_bytes(), key.as_bytes());
            let mut i = 0;
            while i < a.len() && a[i] == b[i] {
                i += 1;
            }
            if i == a.len() {
                return (default, low, high);
            }
        }
        at += 1;
    }
    panic!("the key is not a [shell-con] key")
}

/// The existing gate ceiling, shared by declaration and wire validation.
pub const SHELL_MAX_CLOCK_MS: u64 = 60_000;

/// **A shell-con tool's ceiling where no declaration is read**: the top of the
/// `[shell-con]` table's `clock-max-seconds` range, in milliseconds
/// (`weaver-types-Spec` section 2), derived from [`crate::SHELL_CON_BOUNDS`] so
/// the two cannot drift. The declaration's own bound, `clock-max-seconds`
/// times 1000, is judged at the parse, which reads the table; structural
/// validation reads none and holds the range's top.
pub const SHELL_CON_MAX_CLOCK_MS: u64 = shell_con_bound("clock-max-seconds").2 * 1000;

/// **The `[shell-con]` table as declared**, per `weaver-types-Spec` section 2:
/// every key optional, its absence the contract's default, and a key the
/// table does not name refusing as an unknown field. The contract's fixed and
/// derived bounds are not keys. Each config's own limits stand in its table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ShellConBounds {
    #[serde(default)]
    pub clock_max_seconds: Option<u64>,
    #[serde(default)]
    pub tmp_bytes: Option<u64>,
    #[serde(default)]
    pub shm_bytes: Option<u64>,
    #[serde(default)]
    pub folder_bytes: Option<u64>,
    #[serde(default)]
    pub folder_files: Option<u64>,
    /// The most the store of the saved folder may hold, at least
    /// `folder-bytes`.
    #[serde(default)]
    pub store_bytes: Option<u64>,
    /// The most memory shell-con and its programs may hold together, at least
    /// `folder-bytes`, `tmp-bytes`, `shm-bytes` and
    /// [`SHELL_CON_MEMORY_ROOM`] together.
    #[serde(default)]
    pub memory_bytes: Option<u64>,
    /// The `[shell-con.python]` table, which stands only where `tool-set`
    /// elects `run_python`.
    #[serde(default)]
    pub python: Option<PythonBounds>,
}

/// **The `[shell-con.python]` table as declared**: `run_python`'s limits, as
/// [`ShellConBounds`] holds shell-con's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct PythonBounds {
    #[serde(default)]
    pub address_space_bytes: Option<u64>,
    #[serde(default)]
    pub processes: Option<u64>,
    #[serde(default)]
    pub open_files: Option<u64>,
    #[serde(default)]
    pub file_size_bytes: Option<u64>,
}

/// **shell-con's bounds in force**: each declared value, or the contract's
/// default where the key is absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedShellConBounds {
    pub clock_max_seconds: u64,
    pub tmp_bytes: u64,
    pub shm_bytes: u64,
    pub folder_bytes: u64,
    pub folder_files: u64,
    pub store_bytes: u64,
    pub memory_bytes: u64,
}

/// **`run_python`'s limits in force**, as [`ResolvedShellConBounds`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedPythonBounds {
    pub address_space_bytes: u64,
    pub processes: u64,
    pub open_files: u64,
    pub file_size_bytes: u64,
}

/// The declared value, or `key`'s default.
fn or_default(value: Option<u64>, key: &str) -> u64 {
    value.unwrap_or_else(|| shell_con_bound(key).0)
}

impl ShellConBounds {
    /// The bounds in force: each key's declared value, or its default from
    /// [`SHELL_CON_BOUNDS`]. An absent table resolves as an empty one.
    pub fn resolve(table: Option<&Self>) -> ResolvedShellConBounds {
        let declared = table.cloned().unwrap_or_default();
        ResolvedShellConBounds {
            clock_max_seconds: or_default(declared.clock_max_seconds, "clock-max-seconds"),
            tmp_bytes: or_default(declared.tmp_bytes, "tmp-bytes"),
            shm_bytes: or_default(declared.shm_bytes, "shm-bytes"),
            folder_bytes: or_default(declared.folder_bytes, "folder-bytes"),
            folder_files: or_default(declared.folder_files, "folder-files"),
            store_bytes: or_default(declared.store_bytes, "store-bytes"),
            memory_bytes: or_default(declared.memory_bytes, "memory-bytes"),
        }
    }

    /// `run_python`'s limits in force, from this table's `python` table, an
    /// absent one of either resolving as an empty one.
    pub fn resolve_python(table: Option<&Self>) -> ResolvedPythonBounds {
        let declared = table
            .and_then(|table| table.python.clone())
            .unwrap_or_default();
        ResolvedPythonBounds {
            address_space_bytes: or_default(declared.address_space_bytes, "address-space-bytes"),
            processes: or_default(declared.processes, "processes"),
            open_files: or_default(declared.open_files, "open-files"),
            file_size_bytes: or_default(declared.file_size_bytes, "file-size-bytes"),
        }
    }
}

/// **shell-con's grant**, per `weaver-types-Spec` section 2: built by admin at
/// inventory and the start step where `tool-set` elects `run_python` or
/// `write_file`, and carried on the enter's serving binding and the gate's
/// raise beside the shell's grant (`weaver-gate-shell-con-contract` section 9,
/// `weaver-gate-Spec` section 8.2). Its presence is the operator's election,
/// and admin authors its members: the shell-con tools `tool-set` elects,
/// which the gate refuses any other name by (the operator's approval
/// of 2026-12-21); shell-con's socket in the run directory's
/// `shell-con/`; the uid of the account `weaver-<agent>-shellcon`; where
/// `run_python` is elected, and only there, `python`; the
/// declared clock maximum, in seconds, which the coordinator loop clocks shell-con's
/// calls by (the operator's approval of 2026-12-24, `weaver-coordinator-Spec`
/// section 6); and `answer_bytes`, the most of one answer the model is given,
/// which shell-con builds its answer to, the gate judges it by and the coordinator loop
/// states. The gate uses neither `python`, which is admin's and the record's,
/// nor the clock maximum, which is the coordinator loop's. Every member but `python`
/// is required: a grant that lacks one does not parse.
///
/// **Every number is judged at the parse, wherever the grant is read** (the
/// review of 2026-12-24): each bound within its key's range in
/// [`SHELL_CON_BOUNDS`], both ends inclusive - `clock_max_seconds` 1 to 3600 -
/// `answer_bytes` within
/// [`TOOL_ANSWER_BYTES`], and `uid` never 0, root's. So the harness
/// and the gate each compute from a number a declaration could carry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ShellConGrant {
    pub tools: Vec<ToolName>,
    pub socket: PathBuf,
    #[serde(deserialize_with = "granted_uid")]
    pub uid: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub python: Option<PythonGrant>,
    #[serde(deserialize_with = "granted_clock_max_seconds")]
    pub clock_max_seconds: u64,
    #[serde(deserialize_with = "granted_answer_bytes")]
    pub answer_bytes: u64,
}

/// **What the grant says of `run_python`'s config**: the pinned interpreter's
/// path and the sha256 of its tree's manifest, which the load event names, and
/// the config's four limits as admin resolves them, which its start step
/// renders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct PythonGrant {
    pub interpreter: PathBuf,
    pub tree_sha256: String,
    #[serde(deserialize_with = "granted_address_space_bytes")]
    pub address_space_bytes: u64,
    #[serde(deserialize_with = "granted_processes")]
    pub processes: u64,
    #[serde(deserialize_with = "granted_open_files")]
    pub open_files: u64,
    #[serde(deserialize_with = "granted_file_size_bytes")]
    pub file_size_bytes: u64,
}

fn granted_address_space_bytes<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    granted_bound(d, "address-space-bytes")
}

fn granted_processes<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    granted_bound(d, "processes")
}

fn granted_open_files<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    granted_bound(d, "open-files")
}

fn granted_file_size_bytes<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    granted_bound(d, "file-size-bytes")
}

/// One of the grant's bounds, refused outside `key`'s range of
/// [`shell_con_bound`], the table the declaration's own check reads.
fn granted_bound<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
    key: &str,
) -> Result<u64, D::Error> {
    let value = u64::deserialize(deserializer)?;
    let (_, low, high) = shell_con_bound(key);
    if (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(serde::de::Error::custom(format!(
            "shell-con's grant carries {key} {value}, outside {low} to {high}"
        )))
    }
}

fn granted_clock_max_seconds<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    granted_bound(d, "clock-max-seconds")
}

/// A grant's answer bound, the shell's or shell-con's, refused outside
/// [`TOOL_ANSWER_BYTES`], the range the declaration's own check reads.
fn granted_answer_bytes<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    let value = u64::deserialize(d)?;
    let (_, low, high) = TOOL_ANSWER_BYTES;
    if (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(serde::de::Error::custom(format!(
            "a tool's grant carries answer-bytes {value}, outside {low} to {high}"
        )))
    }
}

/// The serving binding's tool time for a turn, refused outside
/// [`TURN_TOOL_SECONDS`], the range the declaration's own check reads.
pub(crate) fn bound_turn_tool_seconds<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<u64, D::Error> {
    let value = u64::deserialize(d)?;
    let (_, low, high) = TURN_TOOL_SECONDS;
    if (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(serde::de::Error::custom(format!(
            "the serving binding carries turn_tool_seconds {value}, outside {low} to {high}"
        )))
    }
}

/// shell-con's uid, refused where it is root's: admin refuses an account of
/// uid 0 (`weaver-admin-Spec` section 9), and the gate trusts the peer whose
/// uid this is.
fn granted_uid<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    match u32::deserialize(d)? {
        0 => Err(serde::de::Error::custom(
            "shell-con's grant carries uid 0, which is root's",
        )),
        uid => Ok(uid),
    }
}

impl ShellConGrant {
    /// Whether `tool` is among the shell-con tools this grant names.
    pub fn grants(&self, tool: &str) -> bool {
        self.tools.iter().any(|name| name.0 == tool)
    }

    /// **`tools` is one or two of [`SHELL_CON_TOOLS`], each once**: the shape
    /// the gate's raise refuses otherwise.
    pub fn tools_in_shape(&self) -> bool {
        !self.tools.is_empty()
            && self.tools.iter().enumerate().all(|(at, name)| {
                SHELL_CON_TOOLS.contains(&name.0.as_str()) && !self.tools[..at].contains(name)
            })
    }
}

/// **The shell's grant**, per `weaver-types-Spec` section 2 (#29): built by
/// admin at inventory and the start step where `tool-set` elects `sh`, and
/// carried on the enter's serving binding and the gate's raise beside the
/// instruction, never inside it. Its presence is the operator's election and
/// its two paths are deployment facts admin authors: the static busybox the
/// gate grants execute on, and the run directory's `commands/`, which the
/// gate sets `PATH` to. The gate reads no admin root, so the paths reach it
/// here or nowhere. **`answer_bytes` is the declaration's `tool-answer-bytes`
/// as admin resolves it**, the number shell-con's grant carries too: the
/// gate cuts the shell's answer to it and the harness states it in the
/// shell's schema. It is required, and judged at the parse as shell-con's
/// numbers are.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ShellGrant {
    pub binary: PathBuf,
    pub commands: PathBuf,
    #[serde(deserialize_with = "granted_answer_bytes")]
    pub answer_bytes: u64,
}

/// A config field's name, as the operator spells it, kebab-case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldName(pub String);

/// A refused parse, typed: the field it names where one names itself, and what
/// went wrong.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigError {
    pub field: Option<FieldName>,
    pub kind: ConfigErrorKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigErrorKind {
    Malformed,
    MissingField,
    UnknownField,
    BadValue,
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = match self.kind {
            ConfigErrorKind::Malformed => "malformed document",
            ConfigErrorKind::MissingField => "missing required field",
            ConfigErrorKind::UnknownField => "unknown field",
            ConfigErrorKind::BadValue => "bad value",
        };
        match &self.field {
            // The table of an earlier time, whose text says what it is now.
            Some(FieldName(name))
                if self.kind == ConfigErrorKind::UnknownField && name == "runner" =>
            {
                write!(f, "{kind}: {name}, the table is now [shell-con]")
            }
            // A config's limit, which stood in shell-con's own table.
            Some(FieldName(name))
                if self.kind == ConfigErrorKind::UnknownField && moved_to_python(name) =>
            {
                write!(
                    f,
                    "{kind}: {name}, the key stands in [shell-con.python] now"
                )
            }
            Some(FieldName(name)) => write!(f, "{kind}: {name}"),
            None => write!(f, "{kind}"),
        }
    }
}

impl std::error::Error for ConfigError {}

/// Whether `field` is `shell-con.<key>` for a key of
/// [`SHELL_CON_PYTHON_BOUNDS`].
fn moved_to_python(field: &str) -> bool {
    field.strip_prefix("shell-con.").is_some_and(|key| {
        SHELL_CON_PYTHON_BOUNDS
            .iter()
            .any(|(name, ..)| *name == key)
    })
}

/// A total parse into a typed value: the whole config or a typed refusal, and
/// nothing partial, so a half-valid config is unrepresentable rather than
/// merely refused.
///
/// The signature is the pin (`types-config-parse-total`): the crate exposes
/// this and no builder and no field-by-field accessor.
///
/// ```
/// let _: fn(&str) -> Result<weaver_types::AgentConfig, weaver_types::ConfigError> =
///     weaver_types::parse;
/// ```
#[cfg(feature = "config")]
pub fn parse(source: &str) -> Result<AgentConfig, ConfigError> {
    check_declared_tables(source)?;
    check_provided_engine(source)?;
    check_lifecycle_bounds(source)?;
    check_shell_con_bounds(source)?;
    check_tool_bounds(source)?;
    check_turn_context(source)?;
    check_base_members(source)?;
    schema::check_state_schema(source)?;
    let config: AgentConfig =
        toml::from_str(source).map_err(|e| classify_toml_error(e.message()))?;
    if config
        .spu_instruction
        .decoder
        .model_binding
        .devices
        .is_empty()
    {
        return Err(ConfigError {
            field: Some(FieldName("model-binding".to_string())),
            kind: ConfigErrorKind::BadValue,
        });
    }
    check_classify_limit(&config.spu_instruction)?;
    check_adapters(&config.spu_instruction)?;
    check_tunable_values(&config.spu_instruction.decoder.tunable_values)?;
    check_declared_paths(&config.spu_instruction)?;
    consults::check(&config.spu_instruction, config.binding_kind.as_ref())?;
    check_tool_set(&config)?;
    check_gate_gids(&config)?;
    Ok(config)
}

/// The declaration's tables, a parent before its children; `*` is each name
/// under `consults`.
#[cfg(feature = "config")]
const DECLARED_TABLES: [&str; 19] = [
    "spu-instruction",
    "spu-instruction.decoder",
    "spu-instruction.decoder.model-binding",
    "spu-instruction.decoder.model-binding.adapter",
    "spu-instruction.decoder.tunable-values",
    "spu-instruction.decoder.field-election",
    "spu-instruction.classify",
    "spu-instruction.classify.model-binding",
    "spu-instruction.consults",
    "spu-instruction.consults.*",
    "spu-instruction.consults.*.model-binding",
    "spu-instruction.consults.*.tunable-values",
    "gate-instruction",
    "gate-instruction.access-rule",
    "lifecycle",
    "state-store",
    "state-schema",
    "shell-con",
    "shell-con.python",
];

/// **Only a table stands where a table belongs**, per `weaver-types-Spec`
/// section 2, refusing `BadValue` naming the table. The deserializer takes an
/// array for a struct's members in their order, while the checks below read
/// the members by their keys, so an array would pass every range they hold.
/// A consult's table is named `spu-instruction.consults`, since a name that
/// the operator wrote is not echoed before it is judged. A source that does
/// not read as TOML is left to the parse, which names its own fault.
#[cfg(feature = "config")]
fn check_declared_tables(source: &str) -> Result<(), ConfigError> {
    fn stands(table: &toml::Table, path: &[&str]) -> bool {
        let Some((name, below)) = path.split_first() else {
            return true;
        };
        table
            .iter()
            .filter(|(key, _)| *name == "*" || key == name)
            .all(|(_, value)| value.as_table().is_some_and(|inner| stands(inner, below)))
    }
    let Ok(table) = source.parse::<toml::Table>() else {
        return Ok(());
    };
    let wrong = DECLARED_TABLES
        .into_iter()
        .find(|path| !stands(&table, &path.split('.').collect::<Vec<_>>()));
    match wrong {
        None => Ok(()),
        Some(path) => Err(ConfigError {
            field: Some(FieldName(
                path.split(".*").next().unwrap_or(path).to_string(),
            )),
            kind: ConfigErrorKind::BadValue,
        }),
    }
}

/// **A path in a declaration carries no control character**, per
/// `weaver-types-Spec` section 2 and the operator's ruling of 2026-09-28:
/// every reader in the suite, this parser, the deploy script's shell and the
/// experiment harness, must agree on what a path is, and a control character
/// is where they part, a shell's command substitution dropping a trailing
/// newline this parser keeps. The declaration's paths are the model
/// bindings' artifacts, the decoder's base and adapter, the classifier's
/// base and each consult's, each refused `BadValue` by its own name. The
/// consults' are judged with their other rules, in `config/consults.rs`.
#[cfg(feature = "config")]
fn check_declared_paths(spu: &SpuInstruction) -> Result<(), ConfigError> {
    let decoder = &spu.decoder.model_binding;
    let mut paths = vec![(
        "spu-instruction.decoder.model-binding.artifact",
        &decoder.artifact,
    )];
    if let Some(adapter) = &decoder.adapter {
        paths.push((
            "spu-instruction.decoder.model-binding.adapter.artifact",
            &adapter.artifact,
        ));
    }
    if let Some(classify) = &spu.classify {
        paths.push((
            "spu-instruction.classify.model-binding.artifact",
            &classify.model_binding.artifact,
        ));
    }
    for (field, artifact) in paths {
        if artifact.0.chars().any(char::is_control) {
            return Err(ConfigError {
                field: Some(FieldName(field.to_string())),
                kind: ConfigErrorKind::BadValue,
            });
        }
    }
    Ok(())
}

/// **The gate's rule names at most 16 gids** (`weaver-types-Spec` section
/// 3), on the operator's ruling of 2026-12-17 that a frame's `dialer_groups`
/// holds at most [`crate::GROUP_ROUTES_BOUND`] whatever the rule's source:
/// until the rule is derived from `routes`, the declaration's
/// `allowed-gids` refuses `BadValue` naming
/// `gate-instruction.access-rule.allowed-gids` past it, so no admitted line
/// of the bound frames past the organ envelope. The list is never cut.
#[cfg(feature = "config")]
fn check_gate_gids(config: &AgentConfig) -> Result<(), ConfigError> {
    let named = config
        .gate_instruction
        .as_ref()
        .map_or(0, |gate| gate.access_rule.allowed_gids.len());
    if named > crate::GROUP_ROUTES_BOUND {
        return Err(ConfigError {
            field: Some(FieldName(
                "gate-instruction.access-rule.allowed-gids".to_string(),
            )),
            kind: ConfigErrorKind::BadValue,
        });
    }
    Ok(())
}

/// **`tool-set` elects registered tools only** (#29, `weaver-types-Spec`
/// section 2): a name outside [`REGISTERED_TOOLS`] refuses `BadValue` naming
/// `tool-set`, so a typo or a tool this build holds none of refuses at
/// `validate` rather than offering the model nothing silently. A diagnostic
/// binding electing `sh` refuses the same way: it raises no gate, so the
/// shell elected there would be a declaration that says nothing true.
#[cfg(feature = "config")]
fn check_tool_set(config: &AgentConfig) -> Result<(), ConfigError> {
    let refused = || ConfigError {
        field: Some(FieldName("tool-set".to_string())),
        kind: ConfigErrorKind::BadValue,
    };
    if config
        .tool_set
        .iter()
        .any(|ToolName(name)| !REGISTERED_TOOLS.contains(&name.as_str()))
    {
        return Err(refused());
    }
    // **Each tool once** (`weaver-types-Spec` section 2): a name elected
    // twice says nothing the first did not, and shell-con's grant names
    // each of its tools once.
    if config
        .tool_set
        .iter()
        .enumerate()
        .any(|(at, name)| config.tool_set[..at].contains(name))
    {
        return Err(refused());
    }
    if matches!(config.binding_kind, Some(BindingKind::Diagnostic)) && !config.tool_set.is_empty() {
        return Err(refused());
    }
    // **A config's table where `tool-set` does not elect its tool refuses**,
    // naming the table, before shell-con's own is judged.
    let python_declared = config
        .shell_con
        .as_ref()
        .is_some_and(|table| table.python.is_some());
    if python_declared && !config.tool_set.iter().any(|t| t.0 == RUN_PYTHON_TOOL) {
        return Err(ConfigError {
            field: Some(FieldName("shell-con.python".to_string())),
            kind: ConfigErrorKind::BadValue,
        });
    }
    // **A `[shell-con]` table where `tool-set` elects neither shell-con tool
    // refuses** (`weaver-types-Spec` section 2): a bound declared for a tool
    // nothing offers is a declaration that says nothing true.
    let shell_con_elected = config
        .tool_set
        .iter()
        .any(|ToolName(name)| SHELL_CON_TOOLS.contains(&name.as_str()));
    if config.shell_con.is_some() && !shell_con_elected {
        return Err(ConfigError {
            field: Some(FieldName("shell-con".to_string())),
            kind: ConfigErrorKind::BadValue,
        });
    }
    // **`tool-answer-bytes` and `turn-tool-seconds` with no tool elected
    // refuse** the same way: each bounds what nothing can do.
    for (key, named) in [
        ("tool-answer-bytes", config.tool_answer_bytes.is_some()),
        ("turn-tool-seconds", config.turn_tool_seconds.is_some()),
    ] {
        if named && config.tool_set.is_empty() {
            return Err(ConfigError {
                field: Some(FieldName(key.to_string())),
                kind: ConfigErrorKind::BadValue,
            });
        }
    }
    Ok(())
}

/// **`tool-answer-bytes` and `turn-tool-seconds` within their ranges**
/// (`weaver-types-Spec` section 2): a value that is not an integer, or one
/// outside [`TOOL_ANSWER_BYTES`] or [`TURN_TOOL_SECONDS`], refuses `BadValue`
/// naming the key. Read off the raw table, as the `[shell-con]` keys are, so a
/// negative value or a string is named by its key.
#[cfg(feature = "config")]
fn check_tool_bounds(source: &str) -> Result<(), ConfigError> {
    let Ok(table) = source.parse::<toml::Table>() else {
        return Ok(());
    };
    for (key, (_, low, high)) in [
        ("tool-answer-bytes", TOOL_ANSWER_BYTES),
        ("turn-tool-seconds", TURN_TOOL_SECONDS),
    ] {
        let Some(value) = table.get(key) else {
            continue;
        };
        let within = value
            .as_integer()
            .and_then(|n| u64::try_from(n).ok())
            .is_some_and(|n| (low..=high).contains(&n));
        if !within {
            return Err(ConfigError {
                field: Some(FieldName(key.to_string())),
                kind: ConfigErrorKind::BadValue,
            });
        }
    }
    Ok(())
}

/// **Each `[shell-con]` and `[shell-con.python]` key within its range**
/// (`weaver-types-Spec` section 2, `weaver-gate-shell-con-contract` section 4):
/// a value that is not an integer, or one outside its range, refuses `BadValue`
/// naming the table and the key. Read off the raw table, as the lifecycle's
/// bounds are, so a negative or a fractional value is named by its key rather
/// than refused unnamed by the deserializer. A config's key in `[shell-con]`
/// itself refuses as an unknown field, whatever its value. Any other key the
/// table does not name is left to the parse, which refuses it as an unknown
/// field. A source that does not read as TOML, or a `shell-con` that is not a
/// table, is left to the parse too.
#[cfg(feature = "config")]
fn check_shell_con_bounds(source: &str) -> Result<(), ConfigError> {
    let Ok(table) = source.parse::<toml::Table>() else {
        return Ok(());
    };
    let Some(shell_con) = table.get("shell-con").and_then(|value| value.as_table()) else {
        return Ok(());
    };
    for (key, ..) in SHELL_CON_PYTHON_BOUNDS {
        if shell_con.contains_key(key) {
            return Err(ConfigError {
                field: Some(FieldName(format!("shell-con.{key}"))),
                kind: ConfigErrorKind::UnknownField,
            });
        }
    }
    let python = shell_con.get("python").and_then(|value| value.as_table());
    for (prefix, held, bounds) in [
        ("shell-con", Some(shell_con), &SHELL_CON_BOUNDS[..]),
        ("shell-con.python", python, &SHELL_CON_PYTHON_BOUNDS[..]),
    ] {
        for (key, _, low, high) in bounds {
            let Some(value) = held.and_then(|held| held.get(*key)) else {
                continue;
            };
            let within = value
                .as_integer()
                .and_then(|n| u64::try_from(n).ok())
                .is_some_and(|n| (*low..=*high).contains(&n));
            if !within {
                return Err(ConfigError {
                    field: Some(FieldName(format!("{prefix}.{key}"))),
                    kind: ConfigErrorKind::BadValue,
                });
            }
        }
    }
    // **A store smaller than the folder could not hold one save of it**, so
    // the two are judged together, defaults included.
    let held = |key: &str| {
        shell_con
            .get(key)
            .and_then(|value| value.as_integer())
            .and_then(|n| u64::try_from(n).ok())
            .unwrap_or_else(|| shell_con_bound(key).0)
    };
    if held("store-bytes") < held("folder-bytes") {
        return Err(ConfigError {
            field: Some(FieldName("shell-con.store-bytes".to_string())),
            kind: ConfigErrorKind::BadValue,
        });
    }
    // **The pages of the folder and of the two temporaries count against the
    // limit, and stay counted after a program has ended**, so the limit holds
    // all three full and leaves room to run in. Each is within its range by
    // here, and the sum saturates whatever the ranges become.
    let needed = ["folder-bytes", "tmp-bytes", "shm-bytes"]
        .into_iter()
        .fold(SHELL_CON_MEMORY_ROOM, |sum, key| {
            sum.saturating_add(held(key))
        });
    if held("memory-bytes") < needed {
        return Err(ConfigError {
            field: Some(FieldName("shell-con.memory-bytes".to_string())),
            kind: ConfigErrorKind::BadValue,
        });
    }
    Ok(())
}

/// **An engine this build does not provide refuses naming the field**, per
/// `weaver-types-Spec` section 2 and the operator's ruling of 2026-10-05
/// (#86): a declaration electing any engine but `sqlite` refuses `BadValue`
/// naming `state-store.engine`, rather than the unnamed refusal an unknown
/// variant would draw from the deserializer, `none` included since the
/// operator's ruling of 2026-12-02 retired it. A source that does not read as TOML, or an engine that is
/// not a string, is left to the parse, which names its own fault.
#[cfg(feature = "config")]
fn check_provided_engine(source: &str) -> Result<(), ConfigError> {
    let Ok(table) = source.parse::<toml::Table>() else {
        return Ok(());
    };
    let elected = table
        .get("state-store")
        .and_then(|store| store.get("engine"))
        .and_then(|engine| engine.as_str());
    if elected.is_some_and(|engine| engine != "sqlite") {
        return Err(ConfigError {
            field: Some(FieldName("state-store.engine".to_string())),
            kind: ConfigErrorKind::BadValue,
        });
    }
    Ok(())
}

/// **Each `[lifecycle]` bound is a whole number of seconds above zero**, per
/// `weaver-types-Spec` section 2, refusing `BadValue` naming
/// `lifecycle.drain-bound` or `lifecycle.wind-down-bound` otherwise. Read off
/// the raw table, so a non-integer is refused by its own name rather than as
/// the deserializer's unnamed type error. An unknown key is left to the
/// parse, which refuses it as every table's.
#[cfg(feature = "config")]
fn check_lifecycle_bounds(source: &str) -> Result<(), ConfigError> {
    let Ok(table) = source.parse::<toml::Table>() else {
        return Ok(());
    };
    let Some(lifecycle) = table.get("lifecycle").and_then(|value| value.as_table()) else {
        return Ok(());
    };
    for key in ["drain-bound", "wind-down-bound"] {
        let Some(value) = lifecycle.get(key) else {
            continue;
        };
        if value.as_integer().is_none_or(|seconds| seconds <= 0) {
            return Err(ConfigError {
                field: Some(FieldName(format!("lifecycle.{key}"))),
                kind: ConfigErrorKind::BadValue,
            });
        }
    }
    Ok(())
}

/// **`turn-context` is `continuous` or `independent`**, per
/// `weaver-types-Spec` section 2 (#423), refusing `BadValue` naming
/// `turn-context` otherwise. Read off the raw table, so a third value or a
/// value that is not a string is refused by the key's own name rather than as
/// the deserializer's unnamed refusal. A source that does not read as TOML is
/// left to the parse, which names its own fault.
#[cfg(feature = "config")]
fn check_turn_context(source: &str) -> Result<(), ConfigError> {
    let Ok(table) = source.parse::<toml::Table>() else {
        return Ok(());
    };
    let Some(value) = table.get("turn-context") else {
        return Ok(());
    };
    if !value
        .as_str()
        .is_some_and(|elected| matches!(elected, "continuous" | "independent"))
    {
        return Err(ConfigError {
            field: Some(FieldName("turn-context".to_string())),
            kind: ConfigErrorKind::BadValue,
        });
    }
    Ok(())
}

/// The two members that declare a base, in the order a refusal names them.
#[cfg(feature = "config")]
const BASE_MEMBERS: [&str; 2] = ["sha256", "file-type"];

/// **The decode binding declares its base's bytes and precision**, per
/// `weaver-types-Spec` section 2, judged on the source so a refusal names the
/// member's whole path: on the serving decode binding both are required, a
/// missing one refusing `MissingField` naming
/// `spu-instruction.decoder.model-binding.<member>`, and on the diagnostic one
/// both are optional. A present member of another shape refuses `BadValue`
/// naming it: a digest that is not 64 lowercase hexadecimal characters, a list
/// that is empty, or a name outside [`FileType`]'s list. Nothing
/// defaults. **The classify binding carries neither** until the classify act,
/// either refusing `BadValue` naming `classify.model-binding.<member>`. **Each
/// consult's binding requires both**, judged with its name in
/// `config/consults.rs`.
#[cfg(feature = "config")]
fn check_base_members(source: &str) -> Result<(), ConfigError> {
    let Ok(table) = source.parse::<toml::Table>() else {
        return Ok(());
    };
    let refused = |field: String, kind: ConfigErrorKind| ConfigError {
        field: Some(FieldName(field)),
        kind,
    };
    let diagnostic = table.get("binding-kind").and_then(toml::Value::as_str) == Some("diagnostic");
    let spu = table.get("spu-instruction").and_then(toml::Value::as_table);
    let binding_of = |role: &str| {
        spu.and_then(|spu| spu.get(role))
            .and_then(toml::Value::as_table)
            .and_then(|role| role.get("model-binding"))
            .and_then(toml::Value::as_table)
    };
    if let Some(binding) = binding_of("decoder") {
        for member in BASE_MEMBERS {
            let path = format!("spu-instruction.decoder.model-binding.{member}");
            match binding.get(member) {
                None if diagnostic => {}
                None => return Err(refused(path, ConfigErrorKind::MissingField)),
                Some(value) if !base_member_shaped(member, value) => {
                    return Err(refused(path, ConfigErrorKind::BadValue));
                }
                Some(_) => {}
            }
        }
    }
    if let Some(binding) = binding_of("classify")
        && let Some(member) = BASE_MEMBERS
            .into_iter()
            .find(|member| binding.contains_key(*member))
    {
        return Err(refused(
            format!("classify.model-binding.{member}"),
            ConfigErrorKind::BadValue,
        ));
    }
    if let Some(spu) = spu {
        consults::check_source(spu)?;
    }
    Ok(())
}

/// Whether a present base member has its shape: `sha256` one digest or a
/// non-empty list of them, `file-type` a name on the list.
#[cfg(feature = "config")]
fn base_member_shaped(member: &str, value: &toml::Value) -> bool {
    // The one digest rule, so no two readers drift.
    let digest = |value: &toml::Value| {
        value
            .as_str()
            .is_some_and(|text| crate::strict::Digest::new(text).is_ok())
    };
    if member == "sha256" {
        digest(value)
            || value
                .as_array()
                .is_some_and(|list| !list.is_empty() && list.iter().all(digest))
    } else {
        value.as_str().and_then(FileType::from_name).is_some()
    }
}

/// **A classifier that takes no text is no classifier**, so a `max-tokens` of
/// 0 refuses `BadValue` by its name. Whether the model reaches so far is the
/// load's to judge, which reads the model.
#[cfg(feature = "config")]
fn check_classify_limit(spu: &SpuInstruction) -> Result<(), ConfigError> {
    match &spu.classify {
        Some(classify) if classify.max_tokens == Some(0) => Err(ConfigError {
            field: Some(FieldName("classify.max-tokens".to_string())),
            kind: ConfigErrorKind::BadValue,
        }),
        _ => Ok(()),
    }
}

/// **An adapter is the decoder's alone**, per the adapter binding amendment
/// ADP-0, which serves decode and leaves the classifier as an adapter role
/// open (ADP-7): the classify binding is the same type, so a table declared
/// there would parse and then load nothing, a declaration that says something
/// untrue. It refuses `BadValue` naming `classify.model-binding.adapter`, on
/// the ground `check_tool_set` refuses a shell a diagnostic binding elects.
#[cfg(feature = "config")]
fn check_adapters(spu: &SpuInstruction) -> Result<(), ConfigError> {
    if let Some(adapter) = &spu.decoder.model_binding.adapter {
        check_adapter(adapter)?;
    }
    if spu
        .classify
        .as_ref()
        .is_some_and(|classify| classify.model_binding.adapter.is_some())
    {
        return Err(ConfigError {
            field: Some(FieldName("classify.model-binding.adapter".to_string())),
            kind: ConfigErrorKind::BadValue,
        });
    }
    Ok(())
}

/// **The adapter table's shape is the parse's**, per ADP-1: each digest is 64
/// lowercase hexadecimal characters and the scale is finite and at least 0,
/// refusing `BadValue` naming the member otherwise. A non-finite scale
/// includes a value TOML wrote as `nan` or `inf` and a float past f32's
/// range, which narrows to an infinity. A negative scale is refused as a
/// per-call one is (the adapter scale amendment SCL-1), so the declared
/// scale, which a loop's `null` names, is never one the loop may not name.
#[cfg(feature = "config")]
fn check_adapter(adapter: &AdapterBinding) -> Result<(), ConfigError> {
    let refused = |member: &str| ConfigError {
        field: Some(FieldName(format!("model-binding.adapter.{member}"))),
        kind: ConfigErrorKind::BadValue,
    };
    // The one digest rule, so no two readers drift.
    let digest = |value: &str| crate::strict::Digest::new(value).is_ok();
    if !digest(&adapter.sha256) {
        return Err(refused("sha256"));
    }
    if !digest(&adapter.base_blake3) {
        return Err(refused("base-blake3"));
    }
    if !crate::scale_admitted(adapter.scale) {
        return Err(refused("scale"));
    }
    Ok(())
}

/// conforms: types-identity-role-is-system
///
/// **The identity door's four rules**, per `weaver-types-Spec` section 5: every
/// message `role: system`, every block one the role is licensed for, no message
/// carrying nothing, no text block carrying no text. No declaration reaches
/// them since the operator's ruling of 2026-10-06 that the system prompt is
/// state, so the harness's identity door applies them where a prefix is
/// written, a `Seeding` run's prompt, and the watches below call this check over
/// messages directly.
#[cfg(feature = "config")]
pub fn check_identity_roles(identity: &[weaver_traits::Message]) -> Result<(), ConfigError> {
    for (at, message) in identity.iter().enumerate() {
        if !matches!(message.role, weaver_traits::Role::System) {
            return Err(ConfigError {
                field: Some(FieldName(format!("identity.{at}.role"))),
                kind: ConfigErrorKind::BadValue,
            });
        }
        // **An identity message carries something.** An empty content list
        // parses as a message and renders as an empty turn - `[INST][/INST]`
        // on mistral, a bare user turn on gemma - seated into every session
        // for the life of the agent. The argument for judging here rather
        // than at the door is that the operator meets it as a refusal to load
        // instead of as a fault in a running agent, and this case belongs to
        // that argument as much as the role does. An empty `identity` list is
        // a different thing and stays lawful: an agent with no prefix.
        if message.content.is_empty() {
            return Err(ConfigError {
                field: Some(FieldName(format!("identity.{at}.content"))),
                kind: ConfigErrorKind::BadValue,
            });
        }
        // **The block is judged beside the role**, the door refusing both.
        // `weaver-traits-Spec` section 3 licenses a `System` message to carry
        // `Text` and nothing else, so a declaration naming the right role with
        // a `tool_call` in it once parsed cleanly and was refused at the SPU's
        // `Open` - leaving the operator to meet in a running agent what this
        // check exists to answer first.
        for (block_at, block) in message.content.iter().enumerate() {
            match block {
                // **A block carrying no text is an empty turn by another
                // route.** The list is non-empty and the block is licensed,
                // so both checks above pass, and what reaches the model is
                // the same seated nothing an empty list would have given it.
                weaver_traits::ContentBlock::Text { text } if text.is_empty() => {
                    return Err(ConfigError {
                        field: Some(FieldName(format!("identity.{at}.content.{block_at}.text"))),
                        kind: ConfigErrorKind::BadValue,
                    });
                }
                weaver_traits::ContentBlock::Text { .. } => {}
                _ => {
                    return Err(ConfigError {
                        field: Some(FieldName(format!("identity.{at}.content.{block_at}"))),
                        kind: ConfigErrorKind::BadValue,
                    });
                }
            }
        }
    }
    Ok(())
}

/// **Finiteness is the whole of what this crate can judge about a tunable
/// value, and the boundary is deliberate.** A `NaN` compares false against
/// every bound and an infinity is one no filter clamps, and neither is
/// specific to which parameter carried it, so the check belongs here.
///
/// Whether a value suits its parameter is not this crate's to say. Which names
/// are counts and which are reals is the SPU's election, held in its
/// dispositions and moving with its recompile, so a list of them here would be
/// the same fact in two places with no authority named, which G5 files as a
/// defect rather than resolves. The SPU judges that at resolve, before any
/// device work, per `weaver-spu-Spec` section 8.
#[cfg(feature = "config")]
fn check_tunable_values(
    values: &std::collections::BTreeMap<String, f64>,
) -> Result<(), ConfigError> {
    for (name, value) in values {
        if !value.is_finite() {
            return Err(ConfigError {
                field: Some(FieldName(format!("tunable-values.{name}"))),
                kind: ConfigErrorKind::BadValue,
            });
        }
    }
    Ok(())
}

/// Sorts a toml error's message into the typed kinds. The message is taken
/// without the source excerpt the error's display adds, so a backtick in the
/// operator's own text cannot be read as a field name. Where serde raised it,
/// its shapes are stable across the 1.x derive: `missing field `name``,
/// `unknown field `name``, `invalid type`, `unknown variant`. A syntax error is
/// toml's own and sorts as malformed.
#[cfg(feature = "config")]
fn classify_toml_error(message: &str) -> ConfigError {
    fn backticked(message: &str, after: &str) -> Option<FieldName> {
        let rest = message.split(after).nth(1)?;
        let name = rest.split('`').nth(1)?;
        Some(FieldName(name.to_string()))
    }
    if message.contains("missing field") {
        ConfigError {
            field: backticked(message, "missing field"),
            kind: ConfigErrorKind::MissingField,
        }
    } else if message.contains("unknown field") {
        ConfigError {
            field: backticked(message, "unknown field"),
            kind: ConfigErrorKind::UnknownField,
        }
    } else if message.contains("invalid type")
        || message.contains("invalid value")
        || message.contains("unknown variant")
    {
        ConfigError {
            field: None,
            kind: ConfigErrorKind::BadValue,
        }
    } else {
        ConfigError {
            field: None,
            kind: ConfigErrorKind::Malformed,
        }
    }
}

/// **The identity door's four rules, watched on the messages directly**, per
/// `weaver-types-Spec` section 5: since 2026-10-06 no declaration carries an
/// identity, so each watch calls `check_identity_roles` over the messages it
/// names.
#[cfg(all(test, feature = "config"))]
mod identity_tests;
