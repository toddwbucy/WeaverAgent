# weaver-types - Spec

**Status:** MERGED. Cut 2026-08-01 with `weaver-traits-Spec` as the floor pass of phase
one's Spec pass. Code is written against it under the gates of Working Process section
6.

**Date filed:** 2026-08-01
**Document ID:** `weaver-types-Spec`
**Parent:** `weaver-types-PRD`
**Editorial:** Per the Working Rules.
**Landing PR:** #533

---

## 0. What this document is

Build instructions for `weaver-types`: the module layout, the item signatures, the file
format the operator writes, the wire encoding the organ channels carry, and the
elections a builder would otherwise invent. It is derived from `weaver-types-PRD` and
from every contract that draws this crate, which is seven: the coordination agreement,
the residency agreement with its decode and classify siblings, the gate agreement, and
the two outward boundaries, `weaver-admin-operator-contract` drawing the refusal and the
answer, and `weaver-gate-world-contract` drawing the identity pair with the gate
instruction, `weaver-admin-systemd-contract` having retired with systemd on 2026-10-03
(#50). **The trace agreement is not among them and an earlier wording counted it.** Its
vocabulary clause answers `weaver-types` with nothing in as many words, so the count
stood at six while naming a contract that draws none of this crate and omitting three
that do, and the identity pair it credited to the operator boundary left that clause on
2026-08-05.

Level discipline. The charter says what the crate holds and why. This document
says how it is represented, which for this crate means two representation
questions the corpus deliberately left here: what shape the agent config takes on
disk, and what octets the organ wire vocabulary becomes on the wire. Where this
document and the charter disagree the charter yields nothing.

**This document declares its crate's assertion records, and one edge that is
another crate's,** per Document Format sections 3 and 4 as of the notation of
2026-08-03. The exception is the shared tagging test of section 4.3: one claim
is one node with an `asserts` edge per crate bound by it, the node lives at the
statement both floor Specs share, and `weaver-traits`' edge is therefore
declared here beside it. **`weaver-traits-Spec` declares its own assertion
records except that edge,** and says so, which is the other half of the same
rule: without both halves the traits act either redeclares an edge already
declared here, which is the duplicate the format forbids, or drops part of its
crate's assertion set with nothing recording where it went. The charter
stays the source of the crate node, the `agent-config` artifact, its eight
`holds` edges, and the vocabulary definitions. What this document
sources is the claims code must conform to, declared at the clauses that argue
them rather than gathered in one place, per that format's section 6, and
`asserts` runs from the crate rather than from this document, which is why the
document needs no node of its own.

## 1. The crate

**Layout.** The modules of `src/`, their submodules in folders of their own names.

    src/lib.rs            module roots, re-exports and the compile pins
    src/config.rs         the agent config and the schema file, section 2
    src/tool_text.rs      the granted tools' terms and their text, section 2.2
    src/identity.rs       peer identity and the authorization predicate, section 3
    src/wire.rs           the organ wire vocabulary and the envelope, section 4
    src/admin_act.rs      one admin act's record
    src/conversation.rs   a channel's conversation and a held turn's answer
    src/laid_loop.rs      several loops, by name
    src/replay_stream.rs  the stream of a replay from a page, and its one judgment
    src/write_grammar.rs  the loop's write grammar
    src/state_flow/       the vocabulary of the state-management amendments

**Edition and toolchain.** Edition 2024 on the pinned nightly, no nightly feature
used, for the reason `weaver-traits-Spec` section 1 gives: a nightly requirement
on the floor is a nightly requirement everywhere.

**The dependency set is four crates, one of them optional, and each is argued.**
`weaver-traits`, the one internal dependency, declared as the `floor-link` the charter
carries and required because the wire's message types and the config's identity check
are that crate's vocabulary (`Message`, `ContentBlock`, `Role`). The permission mode that
once also elected from it is retired (#29). `serde` with `derive`, for the config and the wire types both.
`serde_json` for the wire encoding, per section 4.3, with its `raw_value` feature on,
because section 4.4's measurement is spliced JSON and the splicing type is what that
feature gates. A TOML implementation for the config file, per the election of section 2,
**behind a non-default `config` cargo feature**. Nothing else, and specifically no
socket crate, no async runtime, and no logging: this crate defines what crosses a
boundary and crossing it is somebody else's crate, per charter section 3.

```graph
node: types-one-floor-link
kind: assertion
tag: manifest

edge: asserts
from: weaver-types
to: types-one-floor-link

edge: grounds
from: types-one-floor-link
to: axiom-floor-is-vocabulary-behavior-is-socket

node: types-no-socket-no-runtime-no-io
kind: assertion
tag: manifest

edge: asserts
from: weaver-types
to: types-no-socket-no-runtime-no-io

edge: grounds
from: types-no-socket-no-runtime-no-io
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**The feature gate is thinness applied where the floor is widest.** Every crate in the
program links this one, and only admin and the coordinator loop parse the config file,
per charter section 2.1. Without the gate the gate crate and the SPU carry a config
parser they never call, into processes whose whole argument is that they hold little.
`weaver-traits-PRD` section 5 states the doctrine this follows: thin is the point, and a
floor that accumulates stops meaning anything. The wire types and the identity pair are
unconditional, because more than one crate draws each.

**Two format crates rather than one is a deliberate cost.** The config is written
by a human and the wire is written by a program, and the two audiences want
different things, per the elections below. A single format for both would be one
dependency lighter and would make one audience worse off, which is the wrong trade
on a file an operator hand-edits under load.

## 2. The agent config

The declarative document that defines an agent, per charter section 2.1: written
by the operator, validated by admin before a process exists, read by the coordinator
loop for the elections it carries.

**The format is TOML, on the operator's ruling of 2026-09-28, which reverses the YAML
election that stood here on a ground that election did not weigh.** `weaver-types-PRD`
section 2.1 states the criterion, as amended on the same ruling: the file's reader is a
human writing it, so the format answers to a writer rather than a parser, carries the
declaration's nesting, and survives an operator's comments, and the parser's surface in
the binary that runs as root is part of the criterion, ceremony accepted where that
safety is bought. TOML meets it: it is a writer's format, its `#` comments survive every
edit an operator makes, and it carries the nesting the declaration uses, at the cost of
ceremony on the deeper tables, a section header where YAML would indent. The ground the
YAML election did not weigh is its parser. `serde_yaml_ng` sits on `unsafe-libyaml`, the
C library `libyaml` translated into Rust under `unsafe`, compiled into the binary that
runs as root for one purpose, parsing a declaration, and the shipped-dependency audit of
pull request #725 measured it at six crates compiled for every binary that links this
crate under the deploy's unified build. The `toml` crate, Cargo's own format, is safe
Rust, and five crates compiled where the YAML parser was six. **Declarations are written
in the TOML 1.0 grammar**, the subset every reader in the suite shares: admin's `toml`
crate reads TOML 1.1, the deploy script and the experiment harness read with Python's
`tomllib`, which reads 1.0, and a declaration only one of them can read is one the
others refuse. Admin's parser is the authority on what a declaration says, and syntax
only 1.1 has, a multiline inline table or a `\e` escape among it, is outside what the
program guarantees. **A path in a declaration carries no control character**, on the
operator's ruling of 2026-09-28: a path is refused by name where one does, because
admin's parser, the deploy script and the coordinator loop must agree on what a path is.
`loop-file` is retired on the operator's ruling of 2026-10-20 (#180), and a
configuration carrying it refuses as an unknown field, naming the key. JSON stays
rejected on the criterion's comments clause: it has none, and a trailing-comma error at
three in the morning on a file that gates a load is a bad way to learn about JSON.

```graph
node: types-config-format-toml
kind: assertion
tag: review

edge: asserts
from: weaver-types
to: types-config-format-toml
```

**What this election must survive is the implementation's maintenance**, so the
implementation is a maintained one and the Spec names that as a requirement rather than
a preference. A builder confirms maintenance status at the moment of writing the
manifest, and the `toml` crate being the one Cargo itself reads is why the requirement
is expected to hold.

**The session is declared and the run is minted.** `session` joins the
declaration because a session spans runs and an agent outlives a session, per
`weaver-admin-PRD` section 4.4, so the grouping is one only the operator can
draw and the same agent serves many of them by editing one field. The run is
the other half and does not appear here: `RunId` is minted at each load by the
party that performs it, and a declared run would be a value the operator had to
change before every load or watch collide. What the floor fixes is that both
are identifiers rather than numbers, which is what lets a run reference carry a
stamp that distinguishes without anything being remembered between invocations,
per the identity ruling of 2026-08-14.

**One declaration per agent, in the agent's territory, on the operator's ruling of
2026-10-07 (#1), and the system prompt is not in it**, on the operator's ruling of
2026-10-06 (#1). Admin resolves an agent's declaration as `agent.toml` in the territory
the agent's root names as its `territory`,
`/var/lib/weaver-agent/<agent>/weaver-<agent>/` as the deploy scripts lay it out, per
`weaver-admin-Spec` section 9. It is root's, which the operator edits with `sudoedit`
and the access group reads, and never readable by the agent: it is
`root:weaver-<agent>-admin 0640`, and no uid of the agent holds the access
group, the state member passing the territory by its state group alone. **The declaration says how the agent is built; state says who it is**:
the system prompt is an entry in state management, entered through admin's
`install-state` verb on the operator's ruling of 2026-12-02 and carried by the agent's
save points, per `weaver-admin-Spec` and `weaver-coordinator-Spec` section 6.1:
`install-state` reads it on standard input while the agent is unloaded, admin-con reaching the verb through
`weaver-admin-operator-contract` version 4's `install_prompt` ask, and no load reads
it from the territory or from any file. The directory's place stays operator
provisioning, outside what
this program governs, per `weaver-admin-PRD` section 1. Admin resolves an agent name to
exactly one declaration
and refuses a load where it resolves to none. **The keys that name the programs admin
starts stay in the root**, root-owned, and never in this directory, per
`weaver-admin-Spec` section 9: the declaration is data the operator edits, and which
binary runs under the agent's identity is placed where the admission is.

```rust
pub struct AgentConfig {
    pub session: SessionId,
    pub spu_instruction: SpuInstruction,
    #[serde(default)]
    pub tool_set: Vec<ToolName>,
    pub tool_answer_bytes: Option<u64>,
    pub turn_tool_seconds: Option<u64>,
    pub binding_kind: Option<BindingKind>,
    pub gate_instruction: Option<GateInstruction>,
    
    pub state_schema: Option<StateSchema>,
    pub state_store: Option<StateStore>,
    pub lifecycle: Option<Lifecycle>,
    pub turn_context: Option<TurnContext>,
    pub shell_con: Option<ShellConBounds>,
}

pub struct Lifecycle {
    pub drain_bound: Option<u64>,
    pub wind_down_bound: Option<u64>,
}

pub enum TurnContext {
    Continuous,
    Independent,
}
```

The one member is the published name or the digest, per the paragraph above.

```rust

pub struct StateStore {
    pub engine: StoreEngine,
}

pub enum StoreEngine {
    Sqlite,
}

pub struct StateElection {
    pub all_kinds: bool,
    pub keys: Vec<ElectedKindConfig>,
    #[serde(default)]
    pub carried: Vec<ElectedKindConfig>,
}

pub struct ElectedKindConfig {
    pub kind: String,
    pub paths: Vec<String>,
}

pub enum BindingKind {
    Serving,
    Diagnostic,
}

pub struct SpuInstruction {
    pub decoder: DecoderInstruction,
    pub classify: Option<ClassifyInstruction>,
    pub consults: BTreeMap<String, ConsultInstruction>,
}

pub struct ClassifyInstruction {
    pub max_tokens: Option<u64>,
    pub model_binding: ModelBinding,
}

pub struct ConsultInstruction {
    pub model_binding: ModelBinding,
    pub tunable_values: BTreeMap<String, f64>,
}

pub struct DecoderInstruction {
    pub model_binding: ModelBinding,
    pub residual_readout_election: bool,
    pub field_election: Option<FieldElection>,
    pub surprisal_election: bool,
    pub column_permission: bool,
    pub refeed_permission: bool,
    pub tunable_values: BTreeMap<String, f64>,
}

pub struct FieldElection {
    pub depth: u32,
}



pub fn parse(source: &str) -> Result<AgentConfig, ConfigError>

pub struct ConfigError {
    pub field: Option<FieldName>,
    pub kind: ConfigErrorKind,
}

pub enum ConfigErrorKind {
    Malformed,
    MissingField,
    UnknownField,
    BadValue,
}
```

**The identity is the state member's to serve at every load**, on the operator's
ruling of 2026-10-06 (#1), which supersedes the ruling of 2026-10-02 on #58's fifth
question that the prompt file was authoritative: the declaration carries no identity,
the enter carries none, and the open seats what the member answers to the `identity`
ask of `weaver-coordinator-state-contract` section 2, the turnless `message.system` events
of the newest run the holdings carry, which a save point carries across loads. The
store keeps the history of what the loads seated and decides none of them, per
`weaver-state-PRD` section 4.

**`[state-management]` is the declaration's table for the loop's settings**,
and its grammar is this crate's, on the operator's ruling of 2026-10-02 on #58's sixth
question, and its meaning is `weaver-coordinator-Spec`'s, with the loop. It is an optional
top-level table: absent, every setting stands at its compiled default. Its members
arrive with the act that gives the loop its settings, each a typed key this section then names,
and until then the table carries no key, so any member refuses `UnknownField` under the
unknown-key rule below, as every key no organ registered does.

**The declaration carries no identity**, on the operator's ruling of 2026-10-06 (#1).
The decoder's section carries neither the inline `[[spu-instruction.decoder.identity]]`
table of before 2026-10-02 nor the `identity-file` key of #57, and each is a key no
organ registers, refusing `UnknownField` by name under the unknown-key rule below, so a
declaration written under either form fails its parse at the first load rather than
seating a prefix that state does not hold. The system prompt was a string inside the
declaration, then a file the declaration named; both were a reading of the prompt as
configuration, and it is state: the prompt enters state management through admin's
`install-state` verb, on the operator's ruling of 2026-12-02, as the turnless
`message.system` of a run under the `Seeding` binding, per `weaver-admin-Spec` and
`weaver-coordinator-Spec` section 6.1, and from then on it is held and served by the state member and carried by the agent's save points, the declaration
saying how the agent is built and state saying who it is. **The mechanism holds no
opinion about the prompt's content**, on the operator's rulings of 2026-10-02: the
operator is assumed competent, and the trace's `message.system` event of the `Seeding`
run shows, byte for byte, what the model was given. `DecoderInstruction` loses its
`identity` member with this ruling, per section 4, the open's prefix being the state
member's answer under every binding.

**A diagnostic declaration carries no identity either**, the ruling of 2026-10-02 on
this act's sixth question being unchanged in substance: the replay's identity is the
preloaded record's own, a diagnostic replay always standing a member preloaded from the
record, so the open seats the record's own `message.system` events, in order and with
their boundaries, byte for byte, and certification is unaffected.

**The name is a bare file name, resolved in the declaration's own directory and
nowhere else.** It carries no `/`, is not `.` or `..`, is not empty and carries no
control character, and anything else refuses `BadValue` naming the field. A relative
path that could climb, or an absolute one, would send admin's read out of the
directory `weaver-admin-Spec` section 9 judges, and a judgment of one directory is
worth only as much as the reads that stay inside it. The name is the operator's, and
`system-prompt.md` is the convention the deploy scripts write.

**The parse stays total and reads nothing.** This crate holds no I/O, per section 5's
manifest clause, so the read is the caller's: `parse` takes the declaration's text
alone, on the operator's ruling of 2026-10-06 (#1): no reader, no file, the whole
`AgentConfig` or a typed error. The shape the enter carries is the resolved one, the
same pattern the state election takes, admin filling at inventory what the worker never
re-derives.

**Both earlier forms of the identity refuse by name, and the grammar's own rules
decide it.** The `[[spu-instruction.decoder.identity]]` table of before 2026-10-02 and
the `identity-file` key of #57 are each a key no organ registers, so each refuses
`UnknownField` naming it under the unknown-key rule below, and a declaration written
under either fails its parse by name at the first load rather than seating a prefix
state does not hold. The remedy is `install-state`: the key or the table is removed,
and the prompt's text enters state through admin's `install-state` verb while the agent
is unloaded, per `weaver-admin-Spec` and `weaver-coordinator-Spec` section 6.1, on the
operator's ruling of 2026-12-02.

**`surprisal_election` is a bare `bool` and `field_election` is an
`Option`, which is a difference in what each has to say rather than an
inconsistency.** A field that is elected carries a depth, so the option
holds the value and its absence is the whole of an unelected field. A
surprisal has no size: the vector exists per decode position or it does
not, so the flag is the whole of it either way. **False is not the same as
absent here**, per `weaver-trace-Spec` section 3: a declaration written
before this election existed omits the member, and serde fills the default,
so the two states a reader must keep apart are kept apart in the record
this crate feeds rather than in this struct.

**`tunable_values` holds the values of two readers.** It is keyed by the
parameter's name and carries a number. The session parameters,
`context-capacity` and `max-tokens-per-turn`, are the SPU's. The SPU elects per
parameter at its composition root whether a value is compiled in or supplied,
and this map is where a supplied one arrives, the route
`Disposition::OperatorTunable` names. The six sampling defaults, `temperature`,
`top-k`, `top-p`, `repetition-penalty`, `repetition-window` and `seed`, are the
coordinator loop's. The loop sends them with every generation, beside a default
bound that is the session's ceiling as Open states it (`weaver-spu-Spec` section
8, on the operator's ruling of 2026-11-11). The coordinator loop takes the six out of
the map before it forwards the instruction to the SPU. The grammar did not move with
the readers: the keys, the map and this section's checks are as they were.

**It is a map rather than a field per parameter, and the reason is which side
owns the list.** Which session parameters a binary leaves tunable is that
binary's election and changes with a recompile, so a floor type enumerating them
would have to move whenever a deployment changed its mind, and a declaration
naming a session parameter this binary froze is a fact with no effect rather
than an error. The map is present always and may be empty, the no-defaulting
rule reaching the field and not its contents: an empty map is a declaration that
supplies nothing, and a binary with a tunable parameter and nothing supplied for
it refuses the load naming the parameter. **A serving declaration names all six
sampling defaults**, or the coordinator loop's reader refuses the load naming the one it
lacks (`weaver-coordinator-Spec` section 6.1). A diagnostic declaration needs none
of the six, because its replay carries each recorded generation's values, and
the coordinator loop takes out any it names and uses none of them.

**A value is judged against what the parameter is before the session opens.**
The map carries `f64` because a configuration's numbers are, and most of what it
feeds is not a real: `top-k`, the repetition window, the context capacity and
the per-turn ceiling are counts. So a value bound for a count must be integral,
non-negative, and inside the range its type can hold, and a value bound for a
real must be finite. A `NaN` reaching a sampler is a temperature that compares
false against every bound and an infinity is one no filter clamps. The SPU
judges the session parameters at resolve. The coordinator loop's reader judges the
sampling defaults at load, by the same rules and against the ranges of
`weaver-spu-Spec` section 8.

**A bad count is worse than either, and the reason is that the conversion never
fails.** A float cast to an integer in Rust answers for every input: it
truncates toward zero, so `3.7` becomes `3`, it maps `NaN` to zero, and it
saturates at the target's bounds, so `-1.0` becomes `0` and `1e20` becomes
`u32::MAX`. Measured on this workspace's toolchain rather than recalled. So a
fractional count is silently rounded, a negative one silently becomes zero, and
an oversized one silently becomes four billion, and none of the three reaches
the operator as an error. The truncating case and the saturating case are
different failures and the check refuses both, because a capacity of
`u32::MAX` would fail later at allocation with nothing pointing back to the
declaration that asked for it.

**The refusal is the load's, not the turn's.** A bad value is `BadValue` naming
its field, refused where the declaration is read and before any device work,
which is the same shape every other malformed field in this section takes. The
earlier home for this check was the token seam, where the map used to travel and
where the refusal was `MalformedDelta`, and it moved here with the map rather
than being invented. A value a generation carries is judged again by the SPU,
against its range, as `SamplingOutOfRange` (section 4.4).

**A value here never overrides a frozen session parameter.** Frozen means
compiled in and not carried on the wire, so a name the binary froze is ignored
where it appears, and the record still reports the effective value whichever
side set it. That is what keeps a deployment's lock a lock rather than a default.

**The SPU's fields arrive as one section, and the gate's already did.** Charter section
2.1 rules that an organ's fields are named together and cross together, and
`spu-instruction` is that rule's first application: one declaration admin validates, the
coordinator loop carries uninterpreted but for the six sampling defaults its loop takes,
and the SPU consumes. **`decoder` names a role rather than a slot, and `classify` is the
second role, arriving 2026-08-19 with the act that builds it.** The organ's chartered
domain is every semantic operation in the text modality, per `weaver-spu-PRD` section 8,
and the decode role is the one whose seam stood first,
`weaver-coordinator-spu-decode-contract`, so each key names something built, with a
reader today. The `classify` subsection carries the model binding at the smaller size
and is optional by presence, per `weaver-spu-PRD` section 15.3: its absence is the
operator declaring the agent runs no classifier, a declaration rather than a default, so
the no-defaulting rule below is untouched by it. **`max-tokens` in that subsection is
the longest text the classifier takes, in the model's own tokens** (the operator's
approval of 2026-12-30): the classifier's room on its card is judged by it
(`weaver-spu-Spec` section 11), and absent, the model's own limit counts. A 0, a
negative or a fractional number refuses `BadValue`. Whether the model reaches so far is
judged at the load, which reads the model. An embedder key arrives in the act that
builds an embedder, named here as absent rather than carried empty, which is the near
side of apex section 9. The no-defaulting argument below survives the nesting untouched:
every field of a present section is required but those that the shape marks optional,
absence of a required field refuses the load, and the depth at which a field sits
changes nothing about what its absence means.

**A declaration may name further models beside the decoder**, on the operator's
approval of 2026-12-30: the optional table `consults`, each entry a model under a name.
The decoder stays the one that talks. An absent table names none, and an empty one is
written as no key, so a declaration and a line that name none are the bytes they were.
An entry requires `model-binding` and `tunable-values`, and takes no other key. Its
values mean what the decoder's mean: the context, the token limit and the six sampling
values. A serving load starts one SPU process for each (`weaver-coordinator-Spec`
section 3). The operator's loop asks one by its name (`weaver-coordinator-loop-contract`
section 2.2).

```toml
[spu-instruction.consults.second.model-binding]
artifact = "<GGUF>"
devices = [1]
sha256 = "<64 lowercase hex>"
file-type = "q8_0"

[spu-instruction.consults.second.tunable-values]
context-capacity = 8192
max-tokens-per-turn = 1024
temperature = 0.5
top-k = 20
top-p = 0.9
repetition-penalty = 1.1
repetition-window = 64
seed = 7
```

**The parse does not ask for `context-capacity` or `max-tokens-per-turn`**, as it does
not for the decoder. Without either, that model's SPU refuses its admission and the load
is refused `ConsultRefused`.

The parse judges the table, and the serving grammar by the same judgments. In the
refusals below `<c>` is `spu-instruction.consults.<name>`, and each is `BadValue` but
where the row says otherwise.

| The declaration | Field named |
| --- | --- |
| a name that is not 1 to 32 of `a-z`, `0-9` and `-`, beginning with a letter | `spu-instruction.consults`, the name not echoed |
| more than 8 entries (`CONSULTS_BOUND`) | `spu-instruction.consults` |
| a diagnostic binding with any entry | `spu-instruction.consults` |
| an empty `devices` | `<c>.model-binding.devices` |
| an `adapter` | `<c>.model-binding.adapter` |
| no `sha256` or no `file-type` (`MissingField`) | `<c>.model-binding.<member>` |
| a `sha256` or `file-type` out of its shape, as the decoder's | `<c>.model-binding.<member>` |
| an empty `artifact`, or one with a control character | `<c>.model-binding.artifact` |
| a tunable value that is not finite | `<c>.tunable-values.<key>` |
| a sampling value missing or out of its range, by the decoder's rules | `<c>.tunable-values.<key>` |
| a card shared as below | `<c>.model-binding.devices` |

**A card is shared only after a GGUF with no adapter.** Where an entry and the decoder
name one device, the decoder declares no `adapter` and its artifact's name ends in
`.gguf`. Such a decoder is the one that takes no more of the card after its load. Any
other would make the room judged for the second model at its admission wrong. The
entries load after the decoder in the order of their names, so where two share a card
the name of the first one's artifact ends in `.gguf` too, and the refusal names the
second.

**`check-model` confirms the decoder's binding alone.** An entry's `sha256` and
`file-type` are judged here for shape and not confirmed against its artifact for now.

**The identity is state, and no declaration carries it**, on the operator's rulings of
2026-10-06 (#1) and 2026-12-02. The operator enters the prompt through admin's
`install-state` verb, the state member holds it, the coordinator loop seats what the
member answers at every load and carries it uninterpreted, and the SPU consumes it at
the session's open. An agent not yet seeded opens with no prefix and is a legitimate
agent. The messages are `weaver-traits`' `Message`, drawn rather than restated.

**An identity message holds to four rules**: its role is `system`, each of its blocks is
one `weaver-traits-Spec` section 3 licenses for that role, it carries at least one block,
and no text block of it is empty. A prefix that broke one would stand in the decode
context where the record cannot show it, the condition `weaver-coordinator-PRD` section 5's
fifth case exists to report, filed from the field as issue #369.

**The coordinator loop's identity door judges them where the prompt is written**, in the
`Seeding` run, and writes `message.system` or refuses (`weaver-coordinator-Spec` section
6, `harness-identity-door-writes-system-only`). A load writes no identity message and
judges none again: it seats what the member answers, and the member answers what that
door wrote. The parse judges nothing of it, since no declaration reaches it. This crate
keeps the same four rules as `check_identity_roles`, which names the message and the
block at fault. Its tests alone call it.

```graph
node: types-identity-role-is-system
kind: assertion
tag: perturbation

edge: asserts
from: weaver-types
to: types-identity-role-is-system
```

**Field names are kebab-case on disk and snake_case in Rust, which takes an explicit
election rather than a convention.** `#[serde(rename_all = "kebab-case",
deny_unknown_fields)]` on the struct, so the operator writes `model-binding` and
`gate-instruction` as the charter's vocabulary names them and the Rust field names stay
idiomatic. The `deny_unknown_fields` half is the fixed-surface mechanism of section 2
and stands until the spec round `weaver-types-PRD` section 2.1 names. Without the rename
the two spellings diverge, which is the collision Document Format section 5 rules
against for graph identifiers and which reads the same way on a page.

```graph
node: types-config-names-kebab
kind: assertion
tag: perturbation

edge: asserts
from: weaver-types
to: types-config-names-kebab
```

**Every field of the declared surface is required and absence is a refusal, with the
temptation named.** The surface is the union of what the organs register, per
`weaver-types-PRD` section 2.1, so what is required is a per-binary fact rather than one
struct's field list, and the refusal is against that surface rather than against a fixed
type. The property below is unchanged by that and is why the rule exists. Charter
section 5 rules that absence is never read as a default unless the charter says a field
is optional and says what its absence means. The fields optional by exactly that rule's
own terms are named below, each with what its absence means, and two more are options at
the parse for a different reason, named after them. **The tee's election is the schema's
and not the declaration's**, on the operator's ruling of 2026-12-11 that the tee's
filter is part of the schema (section 2.1): `[state-election]` retires from the
declaration, and a declaration carrying it refuses `UnknownField` naming
`state-election` under the unknown-key rule below, as `[restore]` does. The election is
the schema file's `[election]`, in the grammar `[state-election]` had, and that table
may be absent because `weaver-state-PRD` section 4 rules what absence means, the default
election, the envelope of every kind and nothing more, so a schema that elects nothing
still holds the session's shape by the charter's sentence rather than by a parser's
guess. The resolved spelling of that default is fixed here so two resolvers cannot
disagree: `all_kinds` true and `keys` empty, which is the meaning of a schema file with
no `[election]`. The empty list is only the default's spelling, not a constraint on the
pair: `keys` stays meaningful beside `all_kinds` true, each named kind adding payload
paths on top of the envelope every kind already crosses with. **Every kind means every
kind but the save-point kinds**, which no election matches, per
`weaver-coordinator-state-contract` section 3 on the rulings of 2026-10-02 on #58.
`EnterPayload` carries the election resolved, admin resolving it at inventory from the
laid file it judged against the declaration's digest and filling that ruled default
where the file has no `[election]` and for a diagnostic declaration, which names no
schema, so the worker never re-derives an absence. When `[election]` is present, both
its members are required, the required-field discipline resuming inside it.
`state_store` may be absent because `weaver-state-PRD` section 4 rules what absence
means, the embedded engine with the state member standing. Present, its `engine` names
which port the deployment elects, as of 2026-09-04: `sqlite` the embedded engine.
**Every agent has a state member, and `none` retires** (the operator's ruling of
2026-12-02): an agent's system prompt is state, state is never a flat file, so every
agent stands a member, and the member stands the agent's schema however little of it the
loop reads. `none` is not in the grammar, so a declaration electing it refuses
`BadValue` naming `state-store.engine`, as `[restore]` refuses by name (section 2). **An
engine this build does not provide refuses at the parse**, `BadValue` naming
`state-store.engine`, which admin answers `ConfigInvalid`, so a declaration electing one
fails naming the field rather than as an unnamed unknown value. No engine is refused by
its own name: on the operator's ruling of 2026-10-05 (#86) another deployment may
provide another engine behind the same contract, and the service engine, postgres, is
simply not provided here since the ruling of 2026-10-02 on #1. Its `database` and `role`
left the grammar on the operator's ruling of 2026-10-08 on #1, so a declaration carrying
either refuses at the parse as an unknown field, named by its key. The three are the
binding's members: they change only across the load boundary, they ride the enter
directive resolved, and the load event records them, per `weaver-trace-PRD` section 3.1.
The enum closes at one, the embedded engine, once `none` leaves it, and a further engine
is a state act before it is a variant. `binding_kind` may be absent because
`weaver-types-PRD` section 2.1 rules what absence means, a serving binding, on the same
footing as `state_store` above. The enum is closed at two cases because
`weaver-agent-PRD` section 6 names exactly two kinds, and a third kind is an apex act
before it is a variant. `gate_instruction` is an `Option` for a reason the three above
do not share: presence follows the resolved kind rather than standing alone, a serving
binding requiring it and a diagnostic binding excluding it, per the contract's shape
rule of 2026-08-24. The parse cannot see a cross-field rule, checking each field alone,
so it parses as an option and the rule is admin's at inventory, before a process exists,
per `weaver-admin-Spec` section 4. **`state_schema` may be absent because no schema is
laid yet**: a new agent's declaration carries none, and admin writes `[state-schema]`
into it when it lays the schema file (section 2.1). So the parse takes a serving
declaration without it, and admin's inventory refuses a serving agent's `validate`,
`load`, `restore` and `install-state` naming `state-schema` until a schema is laid
(`weaver-admin-Spec` section 4). Its one rule at the parse is by the kind, as the decode
binding's `sha256` is: a diagnostic declaration carrying it refuses `BadValue` naming
`state-schema`. So the schema's judgment is the serving and `Seeding` inventories'
alone: a diagnostic inventory skips it, and a diagnostic enter names no schema, so a
diagnostic member stands no declared table, the preload door's opener carrying no schema
in this act (`weaver-state-Spec` section 4). **`trace-sink` retires from the
declaration**, on the operator's approval of 2026-12-17: the trace streams to Weaver Web
through the weaver-admin service, every run's record alike, and no declaration names
where it lands (`weaver-admin-Spec` section 5). A declaration that still carries
`trace-sink` refuses `UnknownField` naming `trace-sink` under the unknown-key rule
below, as a retired `[restore]` does, which admin answers `ConfigInvalid` naming the
key. **`tool_set` may be absent** because section 2's tool paragraph rules what absence
means, no tool offered (#29): it defaults to an empty list (`#[serde(default)]` above),
so an absent field and an empty list are one declaration, and the parse never reads an
absence as anything wider. Every other field is required. The residual-readout election
is what a builder will reach to default, to off, and it is exactly the one that must
not: an operator who stated no readout has not thereby declined it, and admin refusing
the load is how that operator learns the file is incomplete rather than discovering it
in a record with no reductions in it. This is why `AgentConfig` derives no `Default` and
`parse` returns no partial value. **`restore` retires from the declaration**, on the
operator's answer of 2026-12-02 to the survey's sixth choice: a previous state is loaded
through admin-con, by a listing of the loadable save points and a restore by name
(`weaver-admin-operator-contract` section 8.12). A declaration carrying `[restore]`
refuses `UnknownField` naming `restore` under the unknown-key rule below, as the retired
identity keys do, so a key left behind never names state. A load restores the manifest's
latest, the highest ordinal of admin's manifest whose file stands and whose digest
matches, per `weaver-admin-Spec` sections 4 and 6, and the `restore` verb makes a named
save point the latest; with none, state is rebuilt from the trace offline. A save point
the operator built offline from a record names that record and cut inside itself, so a
branch from a record is the builder's act. **`lifecycle` bounds the graceful unload, and
its absence leaves it unbounded**, on the operator's ruling of 2026-10-09 recorded on
#1. The drain and the wind-down of `weaver-admin-Spec` section 3's graceful unload (S4
and S5) are unbounded by default, `force-unload` being the recourse (I3). An agent may
declare either in an optional `[lifecycle]` table: `drain-bound`, the seconds the drain
may take from the leave's arrival, the quiesce's wait and the turn's finish together,
and `wind-down-bound`, the seconds the wind-down turn may take, each a whole number of
seconds above zero, refusing `BadValue` naming `lifecycle.drain-bound` or
`lifecycle.wind-down-bound` otherwise, an unknown key refusing as every table's does.
Past a declared bound the coordinator loop turns the leave forced, with no `forced_by`,
the leave's `cause` staying the graceful caller's. Admin's wait for `Left` follows: with
both declared it is their sum and the leave's bound (section 4, `leave_bound_ms`), and
with either absent it has no
deadline, the phase it would cover being unbounded, per `weaver-admin-Spec` section 3's
bounds. **The bounds cross to the coordinator loop on the enter**: admin alone parses
the declaration, and the coordinator loop, which times the drain and the wind-down,
holds no declaration, so `EnterPayload` carries the two as admin resolved them,
`drain_bound` and `wind_down_bound`, each absent where the declaration is silent and
absence meaning unbounded, not a default for an older writer. The coordinator loop reads
them from the enter, its only source, and answers them back on `Observe` (`LoadFacts`,
section 4.2), from which admin's unload reads its own deadline, so the two sides agree
by construction. The table changes no elected behaviour beyond the two bounds and joins
no other member; the parser's change and the enter's two members are the code act's.

**`turn-context` retires**, on the operator's ruling of 2026-12-02: "That's context
management. And context within the rules of context management is KV cache management.
That is a loops concern." Whether a turn sees the turns before it is the loop's to
decide, by asking the flush port when it chooses (`weaver-coordinator-loop-contract` section
2.2), and no declaration elects it. A later code act removes the key from the grammar,
so a declaration carrying it refuses `UnknownField` naming `turn-context`, as
`[restore]` does. Until that act it still parses, `continuous` or `independent`, a value
outside the two or one that is not a string refusing `BadValue` naming `turn-context`;
admin still resolves it onto the enter, `continuous` where the declaration is silent,
and the `load` event still names it (`weaver-trace-Spec` section 3). One behaviour
of the coordinator loop still follows from it: where it reads `independent`, every
context is cut before the wind-down's turn (`weaver-coordinator-Spec` section 6).

```graph
node: types-required-field-refuses
kind: assertion
tag: perturbation

edge: asserts
from: weaver-types
to: types-required-field-refuses

node: types-no-default-derive
kind: assertion
tag: review

edge: asserts
from: weaver-types
to: types-no-default-derive
```

**This Spec is authoritative for the tee's election's declared shape, and a second
spelling of it exists on purpose.** What the term means on the state seam is
`weaver-coordinator-state-contract`'s, which defines it there as that seam's vocabulary, so
the two authorities answer different questions rather than one question twice.
`weaver-trace` holds its own `Election` of the same shape because that crate depends on
nothing, not even this floor, and cannot spell a type it does not link. From 2026-08-25
the record carries that second form on the `load` event, per `weaver-trace-Spec` section
3, which makes four representations of one fact: the schema file's `[election]`, the
enter payload, the tee's own, and the record's. **Field spellings are each renderer's
and are not shape**: the schema file renames for the file its writers read and the
record renders `all_kinds`, which `weaver-trace-Spec` section 3 argues cannot be renamed
without moving a live seam. This side renames for a file rather than a seam, per the
kebab-case election above. **A divergence of shape among them is a defect against this
section** rather than a choice a reader makes, per G5, and unifying the types is not
owed: it would cost `weaver-trace` a no-dependency property that is load bearing for its
own reasons in order to buy a name.

**`ModelBinding` carries the artifact and the devices it is assigned to, and
the devices are a set.**

```rust
pub struct ModelBinding {
    pub artifact: ArtifactRef,
    pub devices: Vec<DeviceOrdinal>,
    pub sha256: Option<BaseDigest>,
    pub file_type: Option<FileType>,
    pub adapter: Option<Box<AdapterBinding>>,
}

#[serde(untagged)]
pub enum BaseDigest {
    File(String),
    Shards(Vec<String>),
}

pub enum FileType {
    #[serde(rename = "bf16")] Bf16,
    #[serde(rename = "f16")] F16,
    #[serde(rename = "q8_0")] Q8_0,
}

pub struct AdapterBinding {
    pub artifact: ArtifactRef,
    pub sha256: String,
    pub base_blake3: String,
    pub scale: f32,
}
```

Per charter section 2.1 as the ruling of 2026-08-03 states it. The vector is
ordered and the order is the shard order, so a two-device assignment says which
device holds which half rather than leaving a builder to pick, and a set of one
is the ordinary case with no special shape. **An empty set is a parse error
rather than a default**, because a binding assigning no device is a
declaration the operator did not finish, and defaulting it to device zero is
the placement decision this crate exists not to make. Whether the devices
exist, whether they can reach each other, and whether the backend can shard
across that many are all admission's, per `weaver-spu-Spec` section 3, and
this crate answers well-formed and nothing more.

**The decode binding declares its base's bytes and its precision**, on the operator's
ruling of 2026-12-09: "the binding gains a sha256 for the base and an explicit expected
file type, so the check compares data, not a filename." `sha256` is the SHA-256 of the
artifact's bytes, 64 lowercase hexadecimal characters. It is one digest where the
artifact is one file, and a list where it is several: one digest per shard in split
order for a split, or one per regular file in the canonical walk's order for a
directory, the orders the weights hash reads them in (`weaver-spu-Spec` section 3).
Where Hugging Face publishes a file's SHA-256, as it does for a file kept in large-file
storage, that is the value. Every other file of the artifact, a directory's small
sidecars among them, whose published identifier is a git object id and not a SHA-256, is
digested by the operator over its bytes. Where the operator builds the file, as a
locally converted base is built, the operator digests it once when it is built.
`file-type` is the precision the operator chose, a name from a closed list. Each name
stands for one value of the GGUF key `general.file_type`, the engine's `llama_ftype`,
and, where it has one, one safetensors tensor type:

| `file-type` | `general.file_type` | safetensors `dtype` |
| --- | --- | --- |
| `bf16` | 32 | `BF16` |
| `f16` | 1 | none |
| `q8_0` | 7 | none |

A safetensors artifact is served by the native engine, which computes in BF16
(`weaver-spu-Spec` section 3.1.5), so `bf16` is the one name it takes. That is the
engine's capability, not a rule about which precision an operator may choose.

A decode binding at 16 bits, on one file across two devices, reads:

```toml
[spu-instruction.decoder.model-binding]
artifact = "<base GGUF>"
devices = [0, 1]
sha256 = "<64 lowercase hex>"
file-type = "bf16"
```

The list grows by addition, one row in the act that brings a precision into WeaverTools'
support. **Precision is the operator's choice, and this crate carries no rule about
it**, on the operator's word of 2026-12-08 that it "doesn't have anything to do with
Weaver Agent or Weaver Tools itself". The members state which bytes and which precision
the operator chose, so that a check compares data. Both members are required on the
serving decode binding. **On the diagnostic binding they are optional**: WeaverAnalysis
derives that declaration from the record, which carries the BLAKE3 weights hash and no
SHA-256, no pairing stands a diagnostic load, and the replay's input identity already
holds the artifact to the record's weights hash (`diagnostic-replay-loop` section 3). A
missing member refuses `MissingField` naming it, as
`spu-instruction.decoder.model-binding.sha256` or
`spu-instruction.decoder.model-binding.file-type`, and a digest of another shape, an
empty list or a name outside the list refuses `BadValue` naming the member. Nothing
defaults. The two are the operator's claims, judged here for shape alone. Admin's
`check-model` confirms both against the artifact as root, at pairing or from a root
shell on a stack no console pairs, on the operator's ruling of 2026-12-09
(`weaver-admin-Spec` section 4), and the SPU carries them unjudged (`weaver-spu-Spec`
section 3). **The classify binding carries neither for now.** The ruling's subject is
the model the agent decodes with, and the classify act decides whether its binding is
confirmed the same way, so either member there refuses `BadValue` naming
`classify.model-binding.<member>` until that act. **`state-management.ste100` carries
no binding**: its election is retired (`state-management-spec-15` section 11), so a
declaration carrying `[state-management.ste100]`, a `model-binding` member under it
included, refuses `UnknownField` naming `state-management.ste100` under the unknown-key
rule below, as `[restore]` does.
**A serving declaration written before the members carries neither, and refuses**, on
the operator's ruling of 2026-10-08 that no old layout is carried forward, and the
agent's declaration takes the two members by `sudoedit`. A load that restores a save
point reads the current declaration (`weaver-admin-Spec` section 4), so the edit is all
such a save point needs. Where a save point binds the declaration it was published
under, as the state-management foundation's format does
(`state-management-foundation-Spec`, PERSIST-FORMAT), that bound declaration predates
the members and refuses, and its holdings are rebuilt from the trace. The instruments
are the parse's tests, each perturbation-verified: a serving decode binding missing each
member, a diagnostic binding missing both and parsing, a digest of 63 characters and one
in upper case, an empty list, a name outside the list, each member on the classify
binding, and a declaration carrying `[state-management.ste100]`.

**The binding may carry one LoRA adapter**, per the weaver-spu adapter binding
amendment ADP-1: the optional table `[spu-instruction.decoder.model-binding.adapter]`
with exactly four members. `artifact` names one GGUF LoRA file in the base's
`ArtifactRef` grammar. `sha256` is the adapter file's SHA-256 and `base-blake3` the
base's weaver-spu Spec section 3 BLAKE3 identity, each 64 lowercase hexadecimal
characters. `scale` is a finite number at least 0, a TOML float or integer (`1` reads
as 1.0), stored as f32, with no default. It is the declared scale, the default a loop's
`null` decodes at, so it obeys the rule a per-call scale does
(`weaver-spu-adapter-scale-Spec-amendment`, SCL-1). The table is closed: an unknown
key, a missing member, a digest of another shape, a non-finite scale or a negative
scale is a parse error, `BadValue` naming `model-binding.adapter.<member>` for a value
and the usual refusal for a key, and a present table never falls back to a base-only
binding. A declared negative scale is `BadValue` naming `model-binding.adapter.scale`.
**Absence is omission**: an
absent adapter serializes as no `adapter` key, and a reader refuses `"adapter": null`
in a binding, the record's convention (ADP-3) being the other one. The adapter serves
decode only, so an adapter on the classify binding refuses `BadValue` naming
`classify.model-binding.adapter`. The digests are the operator's claims, judged here
for shape alone. The SPU checks them at admission (ADP-2). The table is boxed so a
binding keeps its size inside the organ channel's payload enums, and the box is not
visible on the wire.

**From the loop seam's version 7 the declaration carries no access rule**, on the
operator's ruling of 2026-12-16 at about 17:25 UTC that every source is declared to a
loop: the coordinator loop derives the rule from the `routes` table at load and the
raise carries it (`weaver-coordinator-gate-contract` section 2,
`state-management-spec-15` VB-ROUTE). The code act that derives it retires the
declaration's rule, and from then a declaration that still names it refuses
`ConfigInvalid` naming the member, as a retired `[restore]` does. Until that act the
paragraph below holds.

**`GateInstruction` carries the access rule and not the socket, ruled
2026-08-15.** Where a socket sits is the program's and only who may pass it is
the operator's, per `weaver-gate-PRD` section 2, so the instruction the
operator writes carries the rule alone and the raise directive carries the
socket beside it as a second field. **Two fields because two authors**, and a
single one would put the operator's name on a value they do not choose. The
grouping survives the loss: `gate_instruction` stays a named group rather than
collapsing to a bare rule, on the same pattern `spu_instruction` takes, so a
field the gate workflow adds later has somewhere to land.

**`tool-set` elects registered tools, and `sh`, `run_python` and `write_file` are the
registered names** (#29, the operator's rulings of 2026-10-15;
`weaver-gate-shell-con-contract` section 2 for the two shell-con tools). The parse
refuses a name it does not register, and a name elected twice, `BadValue` naming the
field, so a typo or a tool this build holds none of refuses at `validate` rather than
offering the model nothing silently. **Absent or empty is no tool**: nothing is offered
to the model and nothing runs, the default being `[]`. Electing `sh` offers the shell of
`weaver-gate-Spec` section 8, confined by its section 8.1. **The shell has no network
and the declaration elects none** (#29): no compiled applet reaches the network and ash
opens no socket, so a port election would be a capability declared and consumed by
nothing. A later act may elect TCP together with a TCP-capable applet, at the bar
`weaver-gate-Spec` section 8.1 names. **`permission-mode` is retired** (#29): the
elected tool set and, for the shell, its compiled command list (`weaver-gate-Spec`
section 8.1) are the permission, and a mode that read as a control where the kernel is
the control was the thing `weaver-coordinator-PRD` section 2 warned against. A
declaration still carrying it refuses as an unknown field, by the derive below, the
operator's ruling of 2026-10-08 on #1 carrying no old layout forward.

**A changed tool set makes a new agent, as a changed schema does** (section 2.1), on the
operator's approval of 2026-12-24. The tools are chosen when the agent is made:
`deploy/create-agent.sh --tools` writes `tool-set`, and an agent made without it holds
`[]`. To change them, the agent is taken down and made again with the tools it should
have. Editing `tool-set` in a standing agent's declaration is not a way to change them.
**Nothing enforces this rule today.** The parse and admin's inventory judge `tool-set`
as the declaration states it, and no verb compares it with the set the agent was made
with, so an agent whose `tool-set` was edited loads where its tools' own checks pass.
**The order of the names carries no meaning**, and `create-agent.sh` writes the elected
names in the registered order above, so one set has one text.

**`tool-answer-bytes` is the most bytes of one tool answer the model is given**, one
number for every elected tool, on the operator's approval of 2026-12-25. It is a
top-level key beside `tool-set`: an integer of bytes, optional, its default 16384 and
its range 1024 to 61440, both ends inclusive. A value outside the range, or one that is
not an integer, refuses `BadValue` naming the key. **So does the key where `tool-set`
elects no tool**, since it would bound an answer nothing can give. One constant,
`TOOL_ANSWER_BYTES`, holds the default and the range, and the parse, the resolution
admin reads and both grants' parses read it. The gate cuts the shell's answer to the
number and shell-con builds its own to it (`weaver-gate-Spec` sections 8 and 8.2), and
`weaver-coordinator-gate-contract` section 2 states what it counts.

- **The default** is 4,000 to 5,000 tokens at three to four bytes a token, about 7
  percent of a context of 70,000 tokens, so a turn can hold ten full answers beside its
  prompt. It holds a traceback and a test run's summary whole.
- **The top** keeps an answer at the bound a value a loop may write to state whole
  (`STATE_WRITE_VALUE_BOUND`, `weaver-trace-Spec` section 3), and inside one message of
  the gate seam.
- **The unit is bytes** because neither the gate nor the coordinator loop holds a
  tokenizer.
- **Its longer-lived home** is the per-tool table `[state-management.tools.<tool>]` of
  `state-management-spec-05`'s TOOL-CLOCK, into which a per-tool `answer-bytes` would
  retire this key.

**`turn-tool-seconds` is the most time one turn's tool calls may take together**, on the
operator's approval of 2026-12-25. It is a top-level key beside `tool-answer-bytes`: an
integer of seconds, optional, its default 180 and its range 1 to 3600, both ends
inclusive. A value outside the range, or one that is not an integer, refuses `BadValue`
naming the key, and so does the key where `tool-set` elects no tool. One constant,
`TURN_TOOL_SECONDS`, holds the default and the range, and the parse, the resolution
admin reads and the enter's parse read it. The coordinator loop holds each turn to the
number (`weaver-coordinator-Spec` section 6, which states what it counts).

- **The name** says whose time it is, the turn's, then what is counted, and carries its
  unit as `clock-max-seconds` does. A name that began with `tool` would read as one
  call's clock.
- **The default** is under the shortest wait the consumer states for a whole turn, 240
  seconds (`weaver-coordinator-gate-contract` section 2), and leaves 60 of them for the
  model's own generations.
- **The top** is `clock-max-seconds`'s, so a turn can always hold the longest single
  call a declaration may allow. **The bottom** is the least clock the coordinator loop
  sends a call with, so every number a declaration may name lets a call run.
- **It may be below a call's own clock, and nothing warns.** A call is sent on the
  lesser of its own clock and what is left of the turn's time. At the defaults it is
  below: `run_python`'s clock is 240 seconds, so no call reaches it. **An operator who
  wants long calls raises both** `turn-tool-seconds` and the `[shell-con]` table's
  `clock-max-seconds`. A warning would be given for every declaration that names
  neither.

**The shell's grant crosses beside the gate instruction, not inside it.** Admin builds
it at inventory and the start step, and the enter's serving binding and the gate's raise
carry it as their own field, `shell: Option<ShellGrant>` (section 4.2), present exactly
where `tool-set` elects `sh`:

```rust
pub struct ShellGrant {
    pub binary: PathBuf,
    pub commands: PathBuf,
    pub answer_bytes: u64,
}
```

**Two authors, as the socket and the access rule are.** The grant's presence is the
operator's election, `tool-set`. `binary` and `commands` are deployment facts admin
authors: the root's `shell-binary`, the static
busybox the gate grants execute on, and the run directory's `commands/` the start step
builds, which the gate sets `PATH` to (`weaver-admin-Spec` sections 4, 6 and 9,
`weaver-gate-Spec` section 8.1). The gate reads no admin root, so the paths reach it
here or nowhere. **`answer_bytes` is `tool-answer-bytes` as admin resolves it**, the
declared value or the default. The gate cuts the shell's answer to it and the
coordinator loop states it in the shell's schema. It is required, and a value outside
the key's range does not parse, as shell-con's grant's numbers do not (below). **A
diagnostic binding with `tool-set` electing `sh` refuses at the parse**, `BadValue`
naming `tool-set`: a diagnostic binding raises no gate, so a shell
elected there would be a declaration that says nothing true.

**shell-con's grant crosses beside the shell's**, `shell_con: Option<ShellConGrant>` in
the enter's serving binding and the gate's raise (section 4.2), present exactly where
`tool-set` elects `run_python` or `write_file` (`weaver-gate-shell-con-contract` section
9, `weaver-gate-Spec` section 8.2):

```rust
pub struct ShellConGrant {
    pub tools: Vec<ToolName>,
    pub socket: PathBuf,
    pub uid: u32,
    pub python: Option<PythonGrant>,
    pub clock_max_seconds: u64,
    pub answer_bytes: u64,
}

pub struct PythonGrant {
    pub interpreter: PathBuf,
    pub tree_sha256: String,
    pub address_space_bytes: u64,
    pub processes: u64,
    pub open_files: u64,
    pub file_size_bytes: u64,
}
```

The grant's presence is the operator's election, `tool-set`, and **its `tools` names
which of the two `tool-set` elects** (the operator's approval of 2026-12-21):
one or two of `run_python` and `write_file`, each once, so the gate refuses a name the
grant leaves out by its own knowledge (`weaver-gate-Spec` section 8.2). `grants` and
`tools_in_shape` are the floor's two readings of it. The other members are
facts admin authors at inventory and the start step: shell-con's socket in
the run directory's `shell-con/` (`weaver-gate-shell-con-contract` section 1), the uid
of the account `weaver-<agent>-shellcon`, `python`, `clock_max_seconds` as the
declaration resolves it, and `answer_bytes`, the shell's grant's number (above), which
shell-con builds its answers to, the gate judges them by and the tools' text states.
**`python` is there exactly where `tool-set` elects `run_python`**, absent rather than
null otherwise, and holds what that config adds: the pinned interpreter's path,
`tree_sha256`, the lowercase hex sha256 of the interpreter's tree's manifest
(`weaver-shell-con-Spec` section 3), and the four limits of `[shell-con.python]` as the
declaration resolves them. **The coordinator loop clocks the shell-con's calls by
`clock_max_seconds`** (the operator's approval of 2026-12-24, `weaver-coordinator-Spec`
sections 5 and 6): the coordinator loop reads no declaration, and the grant is what it
is handed. The gate does not use it. **Every member but `python` is required, and every
member of `python`**: both types deny an unknown member and default none, so a grant
without `clock-max-seconds` refuses at the parse, and admin, the worker and the gate
change together. **Every number of the grant is judged at the parse, wherever the grant
is read**: `clock-max-seconds` refuses outside 1 to 3600, both ends inclusive,
`answer-bytes` outside `tool-answer-bytes`'s, and `uid` refuses 0, which is root's and
never shell-con's account's (`weaver-admin-Spec` section 9). Each of `python`'s four
limits refuses outside its key's range. The declaration's own check and this one read
the same ranges, `SHELL_CON_BOUNDS`, `SHELL_CON_PYTHON_BOUNDS` and `TOOL_ANSWER_BYTES`.
A grant that refuses leaves its envelope undecodable, as a missing member does, so the
enter or the raise carrying it is never acted on, and no reader of a parsed grant meets
a number no declaration could carry. **The gate reads nothing of `python`**: its
interpreter and tree are the record's, so a score names the programs it ran on, and a
config added later adds nothing to the gate. The gate authors no trace event
(`weaver-coordinator-gate-contract` section 6), so the coordinator loop, which carries
the grant to the raise, records it with the raise, and the record names the interpreter
and the tree every `run_python` call of the run ran under. Contract section 9 places
them in the grant. **A diagnostic binding with `tool-set` electing either refuses at the
parse**, `BadValue` naming `tool-set`, as `sh` does.

**shell-con's bounds are the declaration's `[shell-con]` table and, for each config, a
table of its own** (`weaver-gate-shell-con-contract` sections 4 and 8). Each key is
optional, its default the contract's, and a value outside its range refuses `BadValue`
naming the key:

| Key of `[shell-con]` | Default | Range |
| --- | --- | --- |
| `clock-max-seconds` | 240 | 1 to 3600 |
| `tmp-bytes` | 1073741824 (1 GiB) | 67108864 to 34359738368 |
| `shm-bytes` | 1073741824 (1 GiB) | 67108864 to 34359738368 |
| `folder-bytes` | 4294967296 (4 GiB) | 67108864 to 68719476736 |
| `folder-files` | 100000 | 1000 to 1000000 |
| `store-bytes` | 17179869184 (16 GiB) | 67108864 to 1099511627776 |
| `memory-bytes` | 8589934592 (8 GiB) | 1073741824 to 137438953472 |

| Key of `[shell-con.python]` | Default | Range |
| --- | --- | --- |
| `address-space-bytes` | 4294967296 (4 GiB) | 268435456 to 68719476736 |
| `processes` | 1024 | 16 to 4096 |
| `open-files` | 1024 | 64 to 65536 |
| `file-size-bytes` | 1073741824 (1 GiB) | 1048576 to 17179869184 |

**`store-bytes` is at least `folder-bytes`**, each as resolved: a declaration whose
store is smaller than its folder refuses `BadValue` naming `shell-con.store-bytes`.
**`memory-bytes` is at least `folder-bytes`, `tmp-bytes`, `shm-bytes` and 1 GiB
together**, each as resolved, since the pages of the three count against it and stay
counted after a program has ended: a smaller one refuses `BadValue` naming
`shell-con.memory-bytes`. So the low end of its range parses at no value of the other
three.

A value of the second table refuses naming `shell-con.python.<key>`. **Each of its four
keys in `[shell-con]` refuses as an unknown field**, `UnknownField` naming
`shell-con.<key>`, in a text that says it stands in `[shell-con.python]` now. **A
`[shell-con.python]` table where `tool-set` does not elect `run_python` refuses**,
`BadValue` naming `shell-con.python`.

The contract's fixed bounds (the containment bound, no core, the request line) and its
derived bound (the answer line) are not keys: a key for a fixed bound would be a control
nothing reads, and a derived one could disagree with what it derives from. **A
`[shell-con]` table where `tool-set` elects neither tool refuses**, `BadValue` naming
`shell-con`, a bound declared for a tool nothing offers being a declaration that says
nothing true. A key the table does not name refuses as an unknown field, by the derive
below. A `[runner]` table, shell-con's under its earlier name, refuses `UnknownField`
naming `runner`, in a text that says `[shell-con]`.

**Specified, not yet built:** `bash` joins the registered names while `sh` leaves them,
with a `[shell-con.bash]` table of its own (`weaver-shell-con-amendment` SHC-1 and
SHC-8).

**`SpuInstruction` and `GateInstruction` are defined here and are the same types the
wire carries, and the feature gate never reaches them.** The `config` feature gates the
parser and the `parse` surface alone, and never a type: the two are wire types the loop
0 directives carry, so they compile with the feature off, which the coordinator loop's
featureless link constructs directives against, per `weaver-coordinator-Spec` section 1. A
build with the feature off holds every type of this crate and no config-format
dependency, which is section 1's unconditional-wire sentence stated as the gate's
mechanical scope. Both travel two paths, into the config from the operator and across a
seam inside a directive, and one type for both is what keeps admin from re-encoding what
it validated. `ToolName` stays a name: the family parse mints one from every emission,
and the config's `tool-set` is judged against the registered names at the parse.

**Validation is a total parse into a typed value, and admin performs it.** The
crate exposes `parse` and nothing partial: no builder, no field-by-field accessor
over a half-read document. A partially valid config is the shape that lets a load
proceed on half a declaration, and the type system is where that is prevented
rather than in admin remembering to check.

```graph
node: types-config-parse-total
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-types
to: types-config-parse-total
```

What admin adds beyond the parse is existence where admin holds custody, that the model
artifact is named, the weaver-admin service's socket stands for the record's intake, and
the boundary is as the operator wrote it, per `weaver-admin-PRD` section 4.3, whether
the artifact resolves being the SPU's to answer at admission under the agent's identity.
The parse answers well-formed and the checks answer real, and this crate owns the first
only.

**A field no organ registered refuses rather than being ignored.** Unknown is measured
against the declared surface, per `weaver-types-PRD` section 2.1. **The derive this
crate carries denies unknown fields against one fixed type, which is the mechanism for a
fixed surface, and it is what holds the property today.** It stands until the spec round
that charter section names, and what survives that round is the property rather than the
derive. The three sites below that name the derive say the same and are qualified rather
than rewritten, because the representation is that round's to change and not this act's.
An ignored field is an operator's declaration silently discarded, and a typo in
`tool-set` that parses as an unknown field and vanishes is the failure this
rejection exists to prevent.

```graph
node: types-unknown-key-refuses
kind: assertion
tag: perturbation

edge: asserts
from: weaver-types
to: types-unknown-key-refuses
```

### 2.1 The schema file

**The agent owns its schema, and nothing on the agent's side changes it**, on the
operator's ruling of 2026-12-11: "the agent owns it own schema. HOWEVER that schema is
created by weaverweb and is stored in weaver web as a versioned number file that can be
reused for other agents ... we do not allow the agent to edit its own schema". Weaver
Web writes the file, admin lays it in the agent's territory once, and no verb replaces
it. **A changed schema is a new agent**, on the operator's ruling of the same date ("a
changed schema makes a new agent"): no schema migrates in place, and a fork is
always a new agent, with the schema and the state brought into it. **The tee's filter
is part of the schema**, on the operator's ruling of the same date ("changing what the
tee filters are is a change to the schema, so yeah, a new agent"), so the election is
the file's `[election]` and not the declaration's (section 2). The loop supplies no part
of the schema: it supplies no table and no SQL, and its `write` and `read` land where
`weaver-coordinator-loop-contract` section 2.2 lands them.

**The declaration binds the file by digest, and admin writes the binding.** Weaver Web
writes no agent file, on the planning seat's note of 2026-12-11 on a measurement of
Weaver Web: it hands over the file's bytes and names their sha256, version and origin.
So the declaration's `[state-schema]` is written on the agent's side, and admin is its
one writer: `lay-schema` writes both the laid file and the table, or refuses
(`weaver-admin-Spec` section 4, the schema, laid). A new agent's declaration carries no
table, and its absence means no schema is laid yet (section 2). The table is
`StateSchema`, closed at three members, every one required where the table stands:

```rust
pub struct StateSchema {
    pub sha256: String,
    pub version: u64,
    pub origin: String,
}
```

`sha256` is the SHA-256 of the file's bytes as laid, 64 lowercase hexadecimal
characters. **There is no canonical form**: no party reformats, re-renders or
normalizes the file before digesting it, so Weaver Web digests the bytes it wrote and
admin digests the bytes it reads, and the two agree exactly where the bytes do (Weaver
Web's seventh ask). `version` is Weaver Web's number for the file, an integer from 1 to
2^63 - 1, the largest TOML holds, recorded and never ordered by the agent. `origin`
names the producer's template, a string of 1 to 255 bytes, each a printable ASCII byte
(0x20 to 0x7E), recorded and never resolved: Weaver Web's identity for a template with
its numbered version is one such string, so an agent's declaration names the template
its schema came from and a fork can find it (Weaver Web's sixth ask). The lay's frame
carries the three under the same rules (`weaver-admin-operator-contract` section 8.16),
and admin writes them as the frame names them. A key outside the three refuses
`UnknownField` naming `state-schema.<key>`, a missing member refuses `MissingField`
naming `state-schema.<member>`, and a value outside its rule refuses `BadValue` naming
`state-schema.<member>` as well. A serving declaration may carry the table or not, and a diagnostic one
carrying it refuses (section 2). This crate holds no digest (section 1), so whether the
laid bytes match `sha256` is admin's judgment, made at the lay and at every serving and
`Seeding` inventory (`weaver-admin-Spec` section 4), and the `load` event names the
three members (`weaver-trace-Spec` section 3).

**The file is `schema.toml`: TOML in the declaration's 1.0 grammar, UTF-8, at most 65536
bytes.** Its parse takes the bytes, so the bound and the encoding are judged before the
grammar is, and returns the whole file or a typed error, as `parse` does:

```rust
pub fn parse_schema(source: &[u8]) -> Result<SchemaFile, ConfigError>

pub const TRACE_KINDS: [&str; 36];

impl SchemaFile {
    pub fn carried(&self) -> Vec<ElectedKindConfig>;
    pub fn access(&self, name: &str) -> TableAccess;
}

pub struct SchemaFile {
    pub about: Option<String>,
    #[serde(default)]
    pub table: Vec<DeclaredTable>,
    pub election: Option<StateElection>,
    #[serde(default)]
    pub query: Vec<NamedQuery>,
    #[serde(default)]
    pub append: Vec<NamedAppend>,
    #[serde(default)]
    pub write: Vec<NamedWrite>,
    #[serde(default)]
    pub rule: Vec<TraceRule>,
}

pub struct DeclaredTable {
    pub name: String,
    pub about: Option<String>,
    pub key: TableKey,
    pub column: Vec<DeclaredColumn>,
    pub search: Option<TableSearch>,
    #[serde(default)]
    pub access: Option<TableAccess>,
}

pub enum TableAccess {
    Open,
    Adds,
    Read,
    Hidden,
}

pub struct TableSearch {
    pub name: String,
    pub columns: Vec<String>,
    #[serde(default)]
    pub tokenizer: SearchTokenizer,
}

pub enum SearchTokenizer {
    Unicode61,
}

#[serde(untagged)]
pub enum TableKey {
    One(String),
    Two([String; 2]),
}

pub struct DeclaredColumn {
    pub name: String,
    #[serde(rename = "type")]
    pub column_type: ColumnType,
    pub required: bool,
    pub about: Option<String>,
}

pub enum ColumnType {
    Text,
    Integer,
    Boolean,
    Json,
}

pub struct NamedQuery {
    pub name: String,
    pub about: Option<String>,
    pub sql: String,
    #[serde(default)]
    pub parameters: Vec<QueryParameter>,
    #[serde(default)]
    pub translate_returns: bool,
}

pub struct NamedAppend {
    pub name: String,
    pub about: Option<String>,
    pub table: String,
    pub binding: Vec<AppendBinding>,
}

pub struct AppendBinding {
    pub column: String,
    pub input: AppendInput,
}

pub enum AppendInput {
    Received,
    Noun,
    Turn,
    Time,
    Origin,
}

pub struct NamedWrite {
    pub name: String,
    pub about: Option<String>,
    pub does: WriteAction,
    pub table: String,
    pub takes: Vec<String>,
}

pub enum WriteAction {
    Add,
    Change,
    Remove,
}

pub struct TraceRule {
    pub name: String,
    pub about: Option<String>,
    pub kind: String,
    pub table: String,
    #[serde(default, rename = "match")]
    pub conditions: Vec<RuleCondition>,
    pub copy: Vec<RuleCopy>,
}

pub struct RuleCondition {
    pub path: String,
    pub equals: RuleValue,
}

#[serde(untagged)]
pub enum RuleValue {
    Text(String),
    Integer(i64),
    Boolean(bool),
}

pub struct RuleCopy {
    pub column: String,
    pub path: String,
}

pub struct QueryParameter {
    pub name: String,
    #[serde(rename = "type")]
    pub parameter_type: ParameterType,
}

pub enum ParameterType {
    Text,
    Integer,
    Boolean,
}
```

The file's keys are kebab-case and its enums' spellings lowercase, as the declaration's
are, and `StateElection` and `ElectedKindConfig` are section 2's types unchanged, parsed
here from `[election]` rather than from the declaration. A file past 65536 bytes, or
whose bytes are not UTF-8, refuses `Malformed` naming no field. A key no member names
refuses `UnknownField` naming it, at the top level and inside every table alike. Every
refusal inside a list names its place by index from zero, as `identity.<n>.role` does:
`table.<n>.column.<m>.type`, `table.<n>.search.columns.<m>`,
`query.<n>.parameters.<m>.name`, `append.<n>.binding.<m>.column`,
`rule.<n>.copy.<m>.path`.

**A name is an identifier**: a lowercase ASCII letter, then at most 62 lowercase ASCII
letters, digits or underscores, `[a-z][a-z0-9_]{0,62}`. The rule holds every table,
column, query, append, write, rule and parameter name, and a name outside it refuses `BadValue`
naming the member. Table names are unique in the file, and with them the names of the
tables' search indexes (below), column names unique in their table, parameter names
unique in their query, and query, append, write and rule names unique in the file together,
since a behaviour row's `action` names a query or an append
(`state-management-spec-15` section 3). A second use refuses `BadValue` naming the
second. **A table never takes a name the store holds
for itself**: `event`, `field`, `message`, `part`, `measurement`, `series` and
`turn`, the store's own tables, `event_run_turn`, `event_kind_sequence`, `part_event`
and `series_event`, its indexes, which share the tables' namespace, and any name
beginning `sqlite_`, the engine's, or `field_elected_`, the election's indexes
(`weaver-state-Spec` section 3). **`turn` joined the store's own tables in Spec
15's act** (2026-12-17), so a schema laid before it that declares a table `turn` no
longer parses: admin's inventory refuses its load by this parse, and the member's
reparse refuses it `schema-refused: file` behind it. Such an agent is recreated with
the table renamed, since no old layout is carried forward (the operator's ruling of
2026-10-08).
**Nor `json_each` or `json_tree`**: a declared table of
either name shadows the table-valued function a named query may read, so a query that
calls it no longer prepares and the agent could not open. **Nor `file`**: the member
answers `schema-refused: file` where the file itself does not stand and
`schema-refused: <table>` where a table does not (`weaver-state-Spec` section 3), so
a table named `file` would give the first two meanings. **Nor a name the cutover
engine's catalog creates**:
state-content/1's tables `store_meta`, `content_block`, `statement_binding`,
`binding_noun`, `pair_event`, `tool_pair`, `span`, `span_prefix`, `span_member`,
`observation_run`, `operation_observation`, `plan_revision`, `plan_category`,
`plan_group`, `plan_step` and `plan_group_step`, its indexes `binding_verb`,
`binding_condition`, `noun_value`, `pair_statement`, `pair_open`, `span_open_root`,
`span_open_child`, `span_task_prompt`, `span_parent`, `plan_one_unfinished` and
`plan_one_active`, and state-content/2's tables `governing_version` and
`governing_current` (the state-management `weaver-state-Spec-amendment`, STATE-SCHEMA,
STATE-OBSERVATION-SCHEMA, STATE-PLAN-SCHEMA and STATE-GOVERNING). **They are reserved
before the cutover lands** because a changed schema is a new agent and nothing
migrates: a schema laid today is the one the agent stands after the cutover too, so a
template must not collide with the cutover's catalog, where no rename could ever reach
it. Each refuses `BadValue` naming `table.<n>.name`. A
name that is an SQL keyword is not refused here, and the member stands every declared
name quoted.

**A key read as a table's part** is the floor's, so admin and the member read it alike
(`weaver-admin-Spec` section 4, step 2, the operator's ruling of 2026-12-14). A key that
is a declared table's name is that table's first part. One that is a declared table's
name, a `.` and a number from `2`, in decimal with no leading zero and within 2^32 - 1, is
a further part. One that is a declared table's name, a `.` and any other digits is
malformed, which admin refuses. Every other key is no part. A name holds no `.`, so no
key is both a table's name and a part.
**A part's value read for its count** is the floor's too, on the operator's pick of
2026-12-15. A value that is an object is exactly `parts`, a non-negative integer, and
`rows`, the rows as written, and an object of any other members is refused. Any other
value is the part's rows, stating no count. Admin judges whether a count may stand and
what it must be, and the member takes a count on a table's first part alone.

**A table is a name, an `about`, one key and its columns**, from 0 to 32 tables a file.
Each table has 1 to 32 columns. A column has a `name`, a `type`, a `required` flag and
an `about`. `type` is one of four, any other value refusing `BadValue` naming
`table.<n>.column.<m>.type`: `text`, a UTF-8 string, `integer`, a signed 64-bit integer
from -2^63 to 2^63 - 1, the engine's range, narrower than the write grammar's -2^63 to
2^64 - 1, `boolean`, true or false, and `json`, a value under the loop's write grammar
(`weaver-coordinator-loop-contract` section 2.2) held as its compact spelling, the spelling
that section names, so a value of any shape the loop could write is carried whole
(Weaver Web's second ask). `required` is a plain flag and nothing else: where it is true
the column is `NOT NULL`, and where it is false a row may leave the column without a
value, so a reader draws "required" without parsing an expression (Weaver Web's third
ask). It is itself required: an absent `required` refuses `MissingField` naming it, the
flag defaulting to neither. **`key` names one of the table's columns, or two**, which
are the table's key, unique in it and the one index it carries. A key of two columns is
a list of two names, `key = ["verb", "noun_kind"]`, on the operator's design of
2026-12-14 for the tables of `state-management-spec-15`, which key five of them by two
columns (that Spec's section 8). It is added by addition: a file whose keys are each one
name reads as before. A key naming no column of the table, a column whose `required` is
false, or one column twice, refuses `BadValue` naming `table.<n>.key`, and so does a
list of any length but two (Weaver Web's first ask, widened by two). The grammar holds
no check expression, default, foreign key, trigger, view or index beyond the key, and a
later act
adds any of them by addition. The store stands each table `STRICT`, with a check holding
a `boolean` column to 0 and 1 and one holding a `json` column to well-formed JSON, its
own spelling of the four types and not a check expression of the file's
(`weaver-state-Spec` section 3).

**A table states what a running agent may do to it, its `access` member**, on the
operator's ruling of 2026-12-28 that tables whose state is to be kept stable, safety and
alignment among them, are changed by the operator alone, and that some are not read
directly either. The word is one of four, any other value refusing `BadValue` naming
`table.<n>.access`:

- `open`: rows are added, changed, removed and read.
- `adds`: rows are added and read.
- `read`: rows are read.
- `hidden`: no query reads the table or its search index, and nothing writes it. The
  coordinator loop may read it to apply the operator's rules, and then what it records
  of such a row names it by its key and never by its text.

**A table that states none is `read`**, and `adds` where the same file lays an append or
a rule for it, so a file laid before the member reads as it did. A prepared write
(below) gives no such leave: its table states its `access`. **The nine tables below and
`queries` are `read` or `hidden` alone.** The access binds the running agent, its loop
and its tools. The operator's installs, which run while the agent is unloaded, replace a
table's rows whatever its `access`. The file is judged whole: an append on a table that
takes no row refuses `BadValue` naming `append.<n>.table`, a rule `rule.<n>.table`, and
a write its table's `access` does not take `write.<n>.table`. **The state member holds
it**, at the proof and in every run (`weaver-state-Spec` section 3), so no loop and no
coordinator loop is trusted with it. An older parse refuses a file that carries the
member, `UnknownField` naming it, so an agent takes the binaries before the schema.

**A table may carry one search index, its `search` member**, on the operator's approval
of 2026-12-24 that state holds a full-text table: `[table.search]`, a `name`, its
`columns` and a `tokenizer`. The index is the engine's FTS5 table over the table's
rows, which the member stands and keeps (`weaver-state-Spec` section 3), and a named
query reads it by its name, `<name> MATCH :q`. It is added by addition: a file whose
tables carry none reads as before. A `search` that is no table refuses `BadValue`
naming `table.<n>.search`, a key outside the three `UnknownField` naming
`table.<n>.search.<key>`, and an absent `name` or `columns` `MissingField` naming it.
Every other refusal is `BadValue`:

- `name` is held to a table's own rule, the names the store holds for itself included,
  and is neither `rank` nor `rowid`, which the engine keeps for itself in every index,
  else the refusal names `table.<n>.search.name`. A table may be named either. The index
  stands in the tables' namespace, so table and index names are unique in the file
  together, a second use naming the second.
- **The engine holds five names beside each index**, its shadow tables:
  `<name>_data`, `<name>_idx`, `<name>_content`, `<name>_docsize` and `<name>_config`.
  No table and no index of the file takes one of them, and none of them is a name the
  store holds for itself, else the refusal names `table.<n>.search.name`, the index
  whose shadow name it is.
- `columns` lists 1 to 32 of the table's columns, the text the index holds, a list
  outside that bound naming `table.<n>.search.columns`. Each entry names a `text`
  column of the table, once, and none is `rank`, `rowid` or the index's own `name`,
  which the engine keeps for itself in every index, else the refusal names
  `table.<n>.search.columns.<m>`.
- `tokenizer` is `unicode61` and nothing else, `unicode61` where the file does not
  state it, any other value naming `table.<n>.search.tokenizer`. It is the engine's
  default, it is given no argument, and it splits text at Unicode's separators and
  punctuation and folds case, so what a word matches is a function of the text alone.
  The others are left out on purpose: `porter` stems English and changes what a word
  matches, `trigram` indexes every three characters and multiplies the store, `ascii`
  is `unicode61` without Unicode, and a tokenizer's arguments are free text inside a
  statement. A later act adds one by addition.
- **The table's key is one `integer` column**, by which the index holds each row, and
  the table is none of the nine below, each naming `table.<n>.search`.
- **No append and no rule names a searched table**, naming `append.<n>.table` or
  `rule.<n>.table`: the member proves each one's `INSERT` under an authorizer that
  admits that one table alone, and a searched table's `INSERT` writes its index too
  (`weaver-state-Spec` section 3). So a searched table's rows are Install state's, and
  a query that reads its index answers no mark (`weaver-state-Spec` section 4). An
  append or a rule into a searched table is a later act's, with the mark its index's
  readers then owe.

A searched table, and a query that answers the passages a search finds:

```toml
[[table]]
name = "docs"
key = "id"

[[table.column]]
name = "id"
type = "integer"
required = true

[[table.column]]
name = "title"
type = "text"
required = true

[[table.column]]
name = "body"
type = "text"
required = true

[table.search]
name = "docs_search"
columns = ["title", "body"]

[[query]]
name = "find_docs"
sql = """
SELECT d.title, snippet(docs_search, 1, '[', ']', '...', 16)
FROM docs_search JOIN docs d ON d.id = docs_search.rowid
WHERE docs_search MATCH :q ORDER BY docs_search.rank"""
parameters = [{ name = "q", type = "text" }]
```

**`[election]` is `[state-election]`'s grammar unchanged**: `all-kinds` and `keys`, each
`keys` entry a `kind` and its `paths`, both members required where the table stands, and
its absence the default election (section 2). A declaration's former `[state-election]`
moves into the file without translation and reads the same there (Weaver Web's fifth
ask). **Its rendering is at most `SCHEMA_ELECTION_BOUND`, 8192 bytes** of the compact
JSON the enter carries (`weaver-admin-coordinator-contract` section 3), refusing `BadValue`
naming `election` past it. The table is measured as its own two members, `all-kinds`
and `keys`, as it was before the election held `carried`, so a file that laid before
the rules lays still: the empty `carried` the enter writes beside them, 13 bytes, is
counted against no file that lays no rule. The election rides every serving and
`Seeding` enter under
the 64 KiB envelope, whose widest form without it measured 34003 bytes, and a laid
schema is never replaced, so the bound is judged at the lay and keeps every enter
inside the envelope with room.

**A query is a name, an `about`, one statement and its parameters**, from 0 to 32
queries a file. `sql` is one `SELECT` statement, which the member proves below, its text
1 to 8192 bytes, carrying no control character but tab, line feed and carriage return.
`parameters` lists the named parameters the statement takes, each a `name` under the
identifier rule and a `type`, `text`, `integer` or `boolean`, and the statement
references each as `:name` and holds no other parameter: an anonymous `?`, a numbered
`?N`, an `@name` or a `$name` fails the member's proof below. Absent, `parameters` is
the empty list, a query that takes none. The loop names a declared query and never
supplies SQL. The loop's `query` ask runs one and states what it answers
(`weaver-coordinator-loop-contract` section 2.2, row 10).

**A query's `translate_returns`, the file's key `translate-returns`, is a boolean,
`false` where the query does not state it**, on the operator's pick of 2026-12-16 at
16:38 UTC: whether a named query's answer marked `external` is put into STE before the
lookup reads it, where a behaviour row runs the query as its action
(`state-management-spec-15` VB-ORIGIN and VB-TOOLS). The parse judges it a boolean and
nothing more, and a loop's `query` ask never reads it.

**An append is a name, an `about`, one declared table and its bindings**, from 0 to 32
appends a file, on the operator's approval of 2026-12-16 at 01:06 UTC that an action
row may append to the agent's own declared tables through a pre-written action
(`state-management-spec-15` VB-APPEND). It is no free SQL: the file carries no
statement, and the member builds the one `INSERT` from the bindings
(`weaver-state-Spec` section 3).
- `table` names a declared table of the file, else `BadValue` naming
  `append.<n>.table`. It names none of the nine tables below nor `queries`, else
  `BadValue` naming it, so a running agent never changes its own vocabulary, rules,
  tools, settings or routes.
- `binding` lists, for each column the append fills, the input it binds. **A loop's
  `change_state` hands over the columns bound to `received` or `noun`, by their column
  names**, and the coordinator loop fills the others. For an action, the inputs are:
  `received`, the action's received text; `noun`, the matched noun; `turn`, the turn's
  identity, spelled `<run>/<turn>`;
  `time`, the UTC time of the append; and `origin`, the origin the coordinator loop
  computes (`state-management-spec-15` VB-ORIGIN). Each input is a string, so each bound
  column is a `text` column, and a column of another type refuses `BadValue` naming
  `append.<n>.binding.<m>.column`. A column bound twice, or naming no column of the
  table, refuses the same way. An input may be bound to more than one column.
- **The table carries a required `text` column named `origin`, and the append binds
  it to the input `origin`**, else `BadValue` naming `append.<n>.binding`. Every other
  required column of the table but its key is bound too, else the same refusal, so no
  append can fail for a column it leaves empty.
- **The table's key is one `integer` column**, else `BadValue` naming
  `append.<n>.table`, **and no append binds it**: a binding names a `text` column, so a
  binding naming the key refuses naming `append.<n>.binding.<m>.column`. The store
  assigns the key, as the engine's rowid (`weaver-state-Spec` section 3), so two appends
  in one turn never collide on a key, as they would on a key bound from the turn's
  identity.
- **Which appends a supervisory rule may name** is the laying's, not the parse's: a rule
  has no single matched noun and receives no text but the turn, so `install-state`
  refuses a rule whose append binds `noun`, or binds `received` where the rule's
  `receives` is not `turn` (`state-management-spec-15` VB-APPEND and section 4).

**A prepared write is a name, an `about`, what it `does`, one declared table and the
columns it `takes`**, from 0 to 32 writes a file, on the operator's approval of
2026-12-28. It carries no SQL: the member builds the one statement (`weaver-state-Spec`
section 3). It reaches one row and never more. **A loop's `change_state` runs one by its
name**, as it runs an append (`weaver-coordinator-loop-contract` section 2.2), and a
behaviour row's `append` names an append alone. Each refusal is `BadValue` unless said:

- `does` is `add`, `change` or `remove`, naming `write.<n>.does`.
- `table` names a declared table of the file, none of the nine below nor `queries`, with
  no search index, whose `access` takes the write: `open` for each of the three, `adds`
  for an add alone. It carries three required `text` columns outside its key, `turn`,
  `at` and `origin`, which the coordinator loop fills in an add and a change: the turn's
  identity, the UTC time and the origin it computes. Each failure names
  `write.<n>.table`.
- `takes` lists the columns the caller hands over, each a `text` or `integer` column of
  the table, once, and none of the three, naming `write.<n>.takes.<m>`.
- **An add takes the table's key and every other required column**, except that a key of
  one `integer` column is the store's to assign and is never taken. **A change takes the
  whole key and one column more at least**, and sets the columns beside the key. **A
  remove takes the whole key and nothing else.** Each failure names `write.<n>.takes`.
- A table a write names takes no rule, naming `rule.<n>.table`. It may take an append.

```toml
[[write]]
name = "change_note"
about = "Another text for one note."
does = "change"
table = "notes"
takes = ["id", "note"]
```

**A named query that reads a table some append or prepared write names selects that
table's `origin` column**, so the origin comes back out with every row a running agent appended
(`state-management-spec-15` VB-APPEND). The column is for the reader: the answer's
trust is the mark the member names beside it, since a compound, a join or an aggregate
can put other text under that column (`weaver-state-Spec` section 4). The parse cannot
read a statement, so this is the member's proof at open (`weaver-state-Spec` section 3),
and admin refuses the
laying before the member opens where its own reading of the statement finds the table
named and the column not selected (`weaver-admin-Spec` section 4).

**A rule is the operator's trace filter**: a name, an `about`, one event kind, from 0
to 8 conditions on the event's members, one declared table and the columns it copies,
from 0 to 32 rules a file (`SCHEMA_RULE_BOUND`), on the operator's approval of
2026-12-17 that state fills itself from the trace (`state-management-spec-16`). The
state member runs every rule as it lands each line, so the loop never runs one
(`weaver-state-Spec` section 4). It is no free SQL: the member builds the one `INSERT`
from the copies, as it does an append's. The parse judges, each refusal `BadValue`:

- `kind` is one of `TRACE_KINDS` and none of `save_point`, `admin.act`, `tool.files`,
  `state.write`, `state.append`, `state.change`, `state.remove`, `state.clear` and
  `state.filtered`,
  naming `rule.<n>.kind`
  (`state-management-spec-16` TF-RULE and TF-WRITE). **`TRACE_KINDS` is the trace's
  vocabulary as the floor holds it**, the forty-six spellings of `weaver-trace-Spec`
  section 3: `load`, `unload`, `session.closed`, `turn.started`, `turn.closed`,
  `flush`, `elision`, `refusal`, `message.system`, `message.user`,
  `message.assistant`, `message.tool_result`, `tool.call.started`,
  `tool.call.completed`, `fault`, `model.request`, `model.output`, `model.field`,
  `model.measurement`, `model.context`, `classify.request`, `classify.output`,
  `recall`, `message.restored`, `score`, `save_point`, `model.unrecovered_call`,
  `loop.ask`, `state.write`, `admin.act`, `turn.path`, `match`, `state.clear`,
  `state.append`, `conversation.set`, `state.filtered`, `state.change`,
  `state.remove`, `reply.ended`, `replay.fed`, `replay.changed`,
  `tool.files`, `consult.request`, `consult.output`, `fork.opened` and
  `fork.closed`. Weaver Web checks a rule against this list before it lays one. The
  floor
  links no trace crate, so a test in `weaver-coordinator`, which links both, pins the
  list to the trace's kinds, and the coordinator loop judges each rule's kind again at
  the enter (`weaver-coordinator-Spec`
  section 6.1).
- `match` holds at most 8 conditions (`RULE_MATCH_BOUND`), naming `rule.<n>.match`.
  Each `path` is the election's dotted path grammar (section 2), not empty and with no
  empty segment, naming `rule.<n>.match.<m>.path`, and `equals` a string, an integer or
  a boolean.
- **A payload path only where the tee can carry it**, naming the path: a rule on
  `turn.path` or `match` names no payload path, in a condition or a copy, since no
  election carries their payloads (`weaver-trace-Spec` section 3), and a rule on
  `message.system` names no dotted payload path, since a turnless `message.system`
  crosses as top-level pairs (`weaver-trace-Spec` section 11). No kind's payload holds a
  member `envelope`, so on any kind a condition's path that begins there refuses, and a
  copy's that is none of the envelope's five.
- `table` names a declared table of the file, none of the nine tables below nor
  `queries`, and no
  table an append names, naming `rule.<n>.table`. So a table takes rows from rules or
  from appends, never both. The table's key is one `integer` column. It carries three
  required `text` columns, `event_run`, `event_sequence` and `origin`, which the member
  fills, `origin` with the mark `filter` (`state-management-spec-16` TF-ROW), and every
  other required column but the key has a copy, each failure naming `rule.<n>.table`.
- Each `copy` names a column of the table once, not the key and not one of the three
  the member fills, naming `rule.<n>.copy.<m>.column`. Its `path` is a payload path in
  the same grammar, or one of `envelope.session`, `envelope.run`, `envelope.turn`,
  `envelope.kind` and `envelope.sequence`, naming `rule.<n>.copy.<m>.path`.
- **The election with `carried` stays within `SCHEMA_ELECTION_BOUND`**, naming `rule`,
  judged where the file lays a rule: the whole rendering the enter carries, the
  operator's two members and `carried` beside them.
  `SchemaFile::carried` resolves `carried` from the rules: for each kind a rule names,
  one entry with every payload path its rules' conditions name, then every other its
  copies name, each in the order the rules first name them. The conditions go first
  because the tee spends a frame's bound in this order (`weaver-trace-Spec` section 11),
  so a copy is left out before a condition is. `StateElection`'s `carried` member holds it, empty
  where the file lays no rule. The file's `[election]` never names `carried`, and one
  that does refuses `UnknownField`. Admin resolves it at the inventory by that one
  function (`weaver-admin-Spec` section 4, `state-management-spec-16` TF-CARRY), and
  `keys` is unchanged by it, so the operator's election means what it meant.

`SCHEMA_RULE_BOUND`, `RULE_MATCH_BOUND` and `TRACE_KINDS` are this crate's constants,
beside `SCHEMA_APPEND_BOUND`. How a copied value meets its column's type, and what a
refused row records, is the member's (`state-management-spec-16` TF-RUN and TF-RECORD).
A named query that reads a rule's table selects its `origin` column under the same proof
and admin reading as one that reads an append's table, above.

**The nine tables have one shape in every agent**, on the operator's rulings of
2026-12-16 that they are ordinary declared tables the coordinator loop reads at load
(`state-management-spec-15` VB-TABLES): `vocabulary`, `gate_input`, `state_output`,
`model_output`, `supervisory`, `risky_words`, `tools` and `settings`, the eight
vocabulary tables, and `routes`. The parse holds each one a file declares to exactly
these columns, in any order, with these types, these keys and these `required` flags
(a column marked `?` may be left without a value, and every other is required), a key
of two columns in the order the table names them, `word` then `part`, `verb` then
`noun_kind`, and `word` then `risky_verb`, so the store builds the same key in every
agent, and
refuses any other column, type, key or flag with `BadValue` naming the table's member
that differs:

| Table | Key | Columns |
| --- | --- | --- |
| `vocabulary` | `word`, `part` | `word` text, `part` text, `forms` json `?`, `sense` text `?`, `kind` text `?`, `rule_id` text `?`, `disposition` text `?`, `scheme` text `?` |
| `gate_input`, `state_output`, `model_output` | `verb`, `noun_kind` | `verb` text, `noun_kind` text, `action_kind` text, `action` text `?`, `receives` text, `window` integer `?`, `saves` text `?`, `side_effects` json, `chains_to` json |
| `supervisory` | `id` | `id` text, `conditions` json, `action_kind` text, `action` text `?`, `receives` text, `saves` text `?`, `side_effects` json, `approved_by` text, `approved_at` text |
| `risky_words` | `word`, `risky_verb` | `word` text, `risky_verb` text, `source` text |
| `tools` | `name` | `name` text, `script` text, `sha256` text, `side_effects` json, `placement` text, `translate_returns` boolean, `timeout_ms` integer, `approved_by` text, `approved_at` text |
| `settings` | `name` | `name` text, `value` integer |
| `routes` | `position` | `position` integer, `caller_kind` text, `caller` integer, `loop` text, `approved_by` text, `approved_at` text |

- **The eight vocabulary tables stand together or not at all.** A file that declares
  some of them and not all refuses `BadValue` naming `table`. A refusal carries its kind
  and its field and no message, so it does not name the table missing. A file with none
  of them reads, and its loops' lookups find no row.
- **The parse does not refuse a file that declares no `routes`.** Every schema laid
  from version 9 declares it (`state-management-spec-15` VB-ROUTE), but a laid file is
  parsed at every inventory, and a file laid without `routes` must still read so that
  its agent can be replaced as a new one. Admin's `lay-schema` refuses such a file
  where its frame asks for `routes`, on a connection of version 9, and a serving
  inventory refuses it once D1 lands, each naming `routes` (`weaver-admin-Spec` section
  4). The floor holds that judgement too, so both read it alike:
  `SchemaFile::declares_routes`.
- **The values in their rows are the laying's checks**, not the parse's
  (`state-management-spec-15` sections 1, 2, 3, 4 and 7). The floor holds those checks
  as one pure module, so admin at the laying and the coordinator loop at load run the
  same ones and no organ links another. `check_tables` takes the laid schema, the nine
  tables' rows by table name, the agent's uid and the groups that uid holds, and the
  occasion, the laying or a load naming the laid loops. It answers the first refusal,
  judging sections 1 and 2, then the `tools` rows of section 7, which the behaviour
  checks read, then sections 3 and 4, then `settings`: the table, the row by its place
  in the table's rows (none for an empty `routes` at load), and the check
  (`TablesCheck`). A check reaches an operator by its name, `TablesCheck::wire_name`,
  the variant's in snake case (`route_own_principal`, `spelling`), and a check of one
  column names it by `TablesCheck::column`: `spelling`, `approval` and `pair_word`
  theirs, and `origin` its own. `origin` is admin's check beside the nine, of a row a
  named append's table carries (`weaver-admin-Spec` section 4), which the floor names so
  that one list holds every check an operator meets.
  `GROUP_ROUTES_BOUND`, 16, is the floor's, which the routes check counts `group` rows
  against and the gate's line bound is derived from (`GroupRoutes`, naming the
  seventeenth `group` row). **The
  `tools` digest is the caller's**, on the planning seat's acceptance of 2026-12-16: the
  caller hands its SHA-256 of a script's bytes, as lowercase hexadecimal, and the floor
  compares it with the row's `sha256`, so the floor's dependency set stays the four
  crates of section 1. Admin and the coordinator loop link `sha2` already.
- **An approval's two values have one form** in `routes`, `supervisory` and `tools`
  alike, on the planning seat's acceptance of 2026-12-16: `approved_at` is RFC 3339 in
  UTC with `Z` and whole seconds, `YYYY-MM-DDTHH:MM:SSZ`, exactly 20 bytes and a real
  calendar time, and `approved_by` is 1 to 255 printable ASCII bytes, as `origin` is.
  The floor holds both rules, `approved_at_admitted` and `approved_by_admitted`, for
  the laying's checks.
- **They count among the 32 tables a file may declare.** A file of the nine leaves 23
  for the agent's own.

**`queries` stands beside the nine with one shape too**, on the operator's approval of
2026-12-28 (`state-management-spec-15` VB-QUERIES): the key `name`, then `purpose` text,
`words` json, `statement` text, `parameters` json, `most_rows` integer, `sql` text,
`translate_returns` boolean, `frame` text, `approved_by` text and `approved_at` text,
every one required but `frame`. The parse holds it to that shape as it holds the nine,
so a file that declares a `queries` of another shape refuses `BadValue`. The name is so
taken from this version on: a schema laid before it with a table of its own called
`queries` no longer reads, and its agent is made again under another table name. It is
declared or not whatever else is, and it counts neither among the eight nor for
`routes`. `FIXED_TABLES` lists it last, the order every list of these tables keeps.

`check_tables` judges its rows after the `tools` rows and before the behaviour rows,
which may name one. A `frame` is a `Spelling` refusal where it is empty, passes
`QUERY_FRAME_BOUND`, 1024 bytes of `prompt_escaped_length`, or holds a character
`prompt_admits` refuses. `row_queries` is that judgment alone, and answers the rows read
as named queries, so the member judges them by the same rule before it proves them. The
floor's checks are `spelling` for a column's value, `duplicate_key`, `approval`,
`query_name_taken` for a name the schema gives a query, and `queries_bound` for the 65th
row (`QUERIES_BOUND`, 64). Whether a row's text proves is the member's, since the floor
holds no engine.

**Every `about` is ignored by the agent and kept by the file** (Weaver Web's fourth
ask). The file's top-level `about` and each table's, column's and query's are optional
strings, absent meaning no sentence, and the parse judges each a string and nothing
more. No organ reads one: none reaches a table, a record or a prompt. The file keeps
them because the file is its bytes as laid and the digest covers them, so a copied file
carries its sentences, which Weaver Web shows.

**The parse judges the grammar, the bounds and the names, and the state member judges
what needs an engine.** Admin links no engine, so its judgment at the lay and at every
serving and `Seeding` inventory is this parse beside the digest. What the parse cannot
see is the member's at open, against the tables it stood (`weaver-state-Spec` section
3): each query prepares against the stood schema as exactly one statement under an
authorizer that allows only the `SQLITE_SELECT`, `SQLITE_FUNCTION` and
`SQLITE_RECURSIVE` actions and `SQLITE_READ` only of a table the laid schema declares, a
search index it declares, or the eponymous `json_each` and `json_tree`, or of the
store's own `turn`, `event`, `message` and `part` (the operator's ruling of 2026-12-16
at 18:43 UTC), never of its other tables or the engine's,
the engine reports it writes nothing and is no `EXPLAIN`, and the parameters it names
are exactly the declared ones, each spelled `:name`. So a recursive common table
expression, for which the engine raises `SQLITE_RECURSIVE`, proves, the table-valued
functions `json_each` and
`json_tree` are admitted as an `SQLITE_READ` of a table of that name, and a scalar
function such as `json_extract` as `SQLITE_FUNCTION`. Every other read is denied,
SQLite's `pragma_*` eponymous virtual tables among them (`pragma_table_info`,
`pragma_database_list`, `pragma_compile_options`), whose inner `PRAGMA` runs only when
the statement steps and so passes a proof that denies `SQLITE_PRAGMA` alone. The
authorizer is what holds a query to a `SELECT`, since the engine reports `ATTACH`,
`DETACH`, `BEGIN` and `SAVEPOINT` read-only. A query that fails any of these
refuses the open, naming the query. Admin judges a table's Install
state entry against the table's columns and its bound (`weaver-admin-operator-contract`
section 8.16).

**The bounds Weaver Web shows are five**, each of which it refuses before Install state
(Weaver Web's eighth ask): at most 32 tables a file, 32 columns a table and 32 queries a
file (and 32 appends, 32 writes and 32 rules a file, beside them), each refusing `BadValue` naming
the list, a file of at most 65536 bytes, and a table's Install state entry of at most
61440 bytes spelled, which is admin's (`weaver-admin-operator-contract` section 8.16)
and the same number as a `state.write` value's bound, since the `Seeding` run writes the
entry as one `state.write` (`weaver-trace-Spec` section 3). Admin judges the first four
at the lay and at every serving and `Seeding` inventory, by this parse, and the fifth at
Install state. The statement's 8192 bytes is a sixth bound, and the election's rendering
of 8192 bytes a seventh, both held by the same parse.

**Template 1 is the one entries table**, on the operator's ruling of 2026-12-11 that
existing agents' entries carry into a schema with one entries table: one table,
`entries`, keyed by `key`, with `value` a required `json`. An existing agent is
recreated under it. **Its entries are installed as keyed entries, and admin converts
none.** A row of a declared table is not found by a loop's `read`, which answers from
`event` and `field` by the write's key (`weaver-state-Spec` section 4), and a loop
finds a row by the named query ask (`weaver-coordinator-loop-contract` section 2.2). So the
recreated agent's entries are installed as keyed entries, keys that name no table, which
`read` finds as today, and they are rows of `entries`, found by the query `entry`
below, only where the operator or Weaver Web installs them so.
**An existing entry whose key is
a declared table's name is that table's rows**: Install state judges its value as the
table's rows, so under template 1 admin refuses an existing entry keyed `entries` whose
value is not an array of rows of `entries`, `PromptRefused` naming `entries`, before any
lock (`weaver-admin-Spec` section 4). So an agent holding such an entry is not carried
under template 1, since a loop that reads that key by `read` would lose it. Moving such
an agent (another key for the entry, another template, or a loop changed to find the
rows by a named query) is the operator's and Weaver Web's, and admin converts nothing.
The file in full, with the election
`deploy/create-agent.sh` writes and one query:

```toml
about = "Template 1: one entries table, a value under each key."

[[table]]
name = "entries"
about = "One value under each key."
key = "key"

[[table.column]]
name = "key"
type = "text"
required = true
about = "The entry's name."

[[table.column]]
name = "value"
type = "json"
required = true
about = "The entry's value, in its compact spelling."

[election]
all-kinds = true
keys = [
  { kind = "message.user", paths = ["content"] },
  { kind = "message.assistant", paths = ["content"] },
]

[[query]]
name = "entry"
about = "The value under one key."
sql = "SELECT value FROM entries WHERE key = :key"
parameters = [{ name = "key", type = "text" }]
```

Once admin lays it, the declaration carries its digest beside Weaver Web's two names for
it, the table admin appended:

```toml
[state-schema]
sha256 = "<64 lowercase hex of schema.toml as laid>"
version = 1
origin = "<the template's identity>"
```

### 2.2 The granted tools' terms and their text

**One value, `GrantedTools`, holds what a run's tools are held to, and the words that
tell a model of them are made from it.** It is built from the enter's two grants
(section 2): the shell where its grant is present, and each shell-con tool shell-con's
grant names. For each it holds the clock its calls are sent with, the most text a call
may carry and the most of an answer the model is given. Beside them it holds the
binding's `turn_tool_seconds`, which the coordinator loop holds a turn to.

**It is in the floor because two parties draw it and neither links the other** (charter
section 2's demand rule, the operator's ruling of 2026-12-25). The coordinator loop
reads each call's election and clock from it, and assembles its schemas. Admin prints
its text, which an operator or Weaver Web seats in the system prompt. Text made in
either crate would drift from the other's. The rule that sets each clock is
`weaver-coordinator-Spec` section 6's, and the shell's number is the floor's
`SHELL_CLOCK_MS`.

**`schemas()` answers one schema for each granted tool**, in the registered order `sh`,
`run_python`, `write_file`, whatever order the declaration names them in. Each is one
JSON object on one line, holding `name`, `description` and `parameters`. Each states the
clock its calls are sent with and the most bytes of an answer the model is given, its
own grant's `answer_bytes`, the two that carry output saying that a longer answer keeps
the start of standard output and the end of standard error (the operator's approval of
2026-12-25). **The clock's sentence states the turn's tool time too**: the call is
killed after its own seconds, or sooner where the turn's, all its calls together, run
out first (`weaver-coordinator-Spec` section 6). Its own are stated as no more than the
turn's, which no call can outlast. **A schema names no other tool**, since the other may
not be elected:

- **`sh`** takes `command`. It describes a POSIX `sh` command line (busybox's ash, no
  bash arrays or `[[ ]]`) over the build's listed commands, run in the agent's home,
  with no network.
- **`run_python`** takes `code`. It describes one program run by CPython 3.10 with the
  agent's pinned libraries; the answer's members, the two `_dropped` counts among them,
  whoever dropped the bytes; the working folder kept between calls, which is not on
  `sys.path`; no network and no other program; and the most the code may hold.
- **`write_file`** takes `path` and `content`. It describes one UTF-8 text file written
  whole in the working folder, where the agent's Python programs start; the relative
  path's grammar, with shell-con's three limits on it, 1 to 16 names, each of 1 to 255
  bytes, and 1024 bytes in all (`weaver-gate-shell-con-contract` section 2.2); and the
  most the content may hold.

The arguments are `weaver-gate-Spec` section 8.2's: every one a string, every one
required, no other named. **The most the code or the content may hold is 60,000 bytes**
(the review of 2026-12-24), which one message carries beside its envelope and the
longest path when the text needs no escaping. Escaped text costs more, so both schemas
also state that the whole call must fit one message of 65,536 bytes
(`weaver-coordinator-Spec` section 6), and what a tab, a line end, a double quote and a
backslash cost there. **A schema is rendered from the grants and the turn's tool time
alone**, so the same ones render the same bytes, in every crate that links this one,
admin built alone included.

**`text()` answers the bytes to seat**: the schemas joined by one line feed, with no
line feed after the last, and none where no tool is granted. So it holds one line for
each tool, and a reader that wants one schema takes one line. It is ASCII, and its only
control character is the line feed, which a prompt may hold
(`weaver-admin-operator-contract` section 8.12).

| Granted, at the default bounds | Bytes | As a prompt counts them |
|---|---|---|
| `sh` | 689 | 719 |
| `run_python` and `write_file` | 2141 | 2214 |
| All three | 2831 | 2935 |

A prompt may hold 32768 as it counts them, so all three take about an eleventh of it,
and a test holds the widest numbers a declaration may name under 4096.

**It is the schemas alone.** It holds no family's frame and no words on how a call is
written. The renderer seats a system prompt as the text it is, so a family whose
template puts its tools between marks of its own, or states a call form beside them,
does so here only where the prompt's writer writes those words around this text
(section 6).

## 3. Peer identity and the authorization predicate

The identity type, the rule it is judged against, and the one policy function, per
charter section 2.2, drawn by the two seams that judge a peer by credential: the
gate's client socket, governed by `weaver-gate-world-contract`, and the
coordination socket the coordinator loop binds, governed by
`weaver-admin-coordinator-contract`. The second was the operator surface until the
recut of 2026-08-05 retired it, and the coordination seam took its place when the
inversion gave that seam a name and a credential to check.

```rust
pub struct PeerIdentity {
    pub uid: u32,
    pub gid: u32,
    pub pid: i32,
    pub groups: Vec<u32>,
}

pub struct AccessRule {
    pub allowed_uids: BTreeSet<u32>,
    pub allowed_gids: BTreeSet<u32>,
    pub denied_uids: BTreeSet<u32>,
}

pub fn authorized(peer: &PeerIdentity, against: &AccessRule) -> bool
```

**The rule is a type here rather than a shape each consumer invents, because that
is the whole of the charter's carve-out argument.** `weaver-types-PRD` section 2.2
rests the exception on one shared definition being the only way separate processes
provably enforce the same rule, and a predicate that took a rule shaped by its
caller would deliver a shared signature over two different rules, which is the
disagreement the carve-out exists to prevent. The three sets are what the two
consumers need and no more: the gate admits front-end principals by uid or group
and excludes the agent uid, and the coordination seam admits root alone, per the
inversion of 2026-08-05, which excludes the agent uid by the same reading. The
operator surface was the second consumer until that date and retired with the
service account it admitted to.

**A peer's groups are its supplementary groups as the kernel reports them**
(`state-management-spec-15` VB-ROUTE, on the planning seat's answer of 2026-12-16 that
a `group` route matches by gid among the peer's groups):
`groups` is the primary `gid` that `SO_PEERCRED` reads together with the supplementary
groups `SO_PEERGROUPS` reads on the accepted connection, each once, in ascending order,
so it is never empty. `authorized` admits a peer where `allowed_gids` holds any of its
`groups`. **The gate admits on exactly what a route can match**: the frame's
`dialer_groups` is drawn from the same `groups` (below), so a daemon that drops its
supplementary groups and runs under the primary group G is admitted on G and matches
a `group` route of G. `TurnFrame` carries them as `dialer_groups` (section 2, the
frame below), on every inbound frame and never on a response; the coordinator loop reads
the member from the loop seam's version 7, and a coordinator loop below it ignores the
member. A peer the coordination seam judges carries its groups too, and its rule names
no gid, so nothing there changes. **The declaration's rule names at most 16 gids**, on
the operator's ruling of 2026-12-17 that a frame's `dialer_groups` holds at most 16
(`GROUP_ROUTES_BOUND`) whatever the rule's source: `allowed-gids` past it refuses
`BadValue` naming `gate-instruction.access-rule.allowed-gids` at the parse, the
declaration's and the serving draft's alike, since the seed's preparation and the
serving load read the rule through the second. The gate refuses to raise under a wider
rule whatever built it (`weaver-gate-Spec` section 3). Whether the
line stays when the rule is derived from `routes` is the code act's that swaps the
source.

**Denial wins over permission, and the ordering is the security property.**
`authorized` returns false if the peer's uid is in `denied_uids`, whatever the
allow sets say. The gate's predicate must exclude the agent uid even where a
broad group grant would otherwise admit it, per `weaver-gate-PRD` section 2, and a
rule evaluated permission-first would let a group membership readmit the one
principal the boundary exists to keep out.

```graph
node: types-denial-precedes-permission
kind: assertion
tag: perturbation

edge: asserts
from: weaver-types
to: types-denial-precedes-permission
```

**The predicate is a free function over data and reaches nothing.** No file, no
environment, no clock, no global. Where the rule comes from, how a failure is
handled, and what happens on refusal live in the consuming crates, per charter
section 2.2, and a predicate that loaded its own access list would have taken the
first of those back.

```graph
node: types-one-policy-function
kind: assertion
tag: review

edge: asserts
from: weaver-types
to: types-one-policy-function
```

**`pid` is carried and is never the basis of a decision.** `SO_PEERCRED` reports
it, so the type would be lying by omission to drop it, and it is unsound as an
authorization input because a pid is reused. It exists for the record and for a
diagnostic, and the predicate ignores it. A builder tempted to key on it is the
reason this sentence is here rather than in a comment.

**`PeerIdentity` derives `Serialize` and deliberately not `Deserialize`, and this
is a compile-fail pin.** The type's whole point is that the kernel supplies it and
the peer never asserts it. A derived `Deserialize` is the machinery for
constructing a peer identity from bytes that arrived over a socket, which is one
careless call away from the exact substitution `SO_PEERCRED` exists to prevent.
Serialization stays, because a refusal that names the peer it refused is worth
recording.

```graph
node: types-peer-identity-no-deserialize
kind: assertion
tag: compile-fail

edge: asserts
from: weaver-types
to: types-peer-identity-no-deserialize

edge: grounds
from: types-peer-identity-no-deserialize
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**The threat walk.** This Spec names the adversary each security mechanism
defeats and derives that mechanism's test from the attack, which is how a
perturbation test under apex section 11 becomes a scenario rather than an
assertion. The adversary is a
process on the host that is not a front-end principal and dials one of the two
named sockets: an elected tool running as the agent uid reaching for the agent's
own mouth, or the same tool reaching the coordination socket its coordinator loop binds.
The mechanism is
that both sockets are named and therefore dialable by anything that can resolve
the path, so admission cannot rest on reachability and must rest on identity. The
kernel supplies that identity rather than the peer asserting it, which is what
`SO_PEERCRED` is for and what the missing `Deserialize` keeps true, and the
predicate judges it by one shared rule so that two processes enforcing one
boundary cannot disagree.

**The walk yields tests at two levels, and each names the crate that owns it.** In
this crate, over values: `authorized` returns false for a peer whose uid is the
agent's against a rule whose allow sets include the agent's group, confirmed by
watching it return true when denial stops preceding permission. In the gate's
crate, over behavior: a connection from the agent uid is refused at accept, before
any content is read, confirmed by watching content reach the coordinator loop when the
predicate is weakened. The second is named here because the rule is defined here
and owed by `weaver-gate-Spec`, which is the G7 shape read forward rather than a
test this crate can pretend to run.

### 3.1 A change's cause

**Admin's lifecycle has no wire of its own**, on the operator's rulings of 2026-10-03 on
#50: a caller that is not the operator at the shell reaches the verbs through a sudo
rule the operator installs, which grants the weaver-admin account the agent's fixed
`weaver-admin` command lines and reads nothing else from the caller, per
`weaver-admin-Spec` section 2. What crosses is the command line the rule names and the
one `lifecycle-answer` or `lifecycle-refusal` object it prints, the floor's existing
shapes, so this section carries no request type for it. A change's cause is the one
shape it adds.

```rust
pub struct Cause {
    pub uid: u32,
}
```

**The boundary file and the trace door's wire retire**, on the operator's approval of
2026-12-17. `BoundaryFile`, the agent's `roles.toml` with its one `trace-reader`,
`parse_boundary`, and the door's `TraceRequest`, `TraceHeader`, `TraceLine` and
`TraceControl` leave this crate with the door and its relay: the trace streams to Weaver
Web through the weaver-admin service, whose feed is `weaver-admin-operator-contract`
section 8.5's own and draws nothing from this crate.

**`Cause` is who changed the agent, and it is the uid sudo reports and nothing else**,
on the operator's ruling of 2026-10-03 on #50: admin reads it from sudo's own
`SUDO_UID`, or takes uid 0 for the operator at a root shell, and reads nothing from the
caller, neither an argument it chose nor its standard input, so the rule's command lines
stay fixed. Which person asked is WeaverWeb's record and never the agent's. It rides the
enter payload as `cause`, and the `Leave` and `Stop` directives as theirs, per section
4.2, and the coordinator loop records it on the `load`, `unload` or stop event, per
`weaver-trace-Spec` section 3, admin never writing the trace.

## 4. The organ wire vocabulary

**What this section owns is loop 0's definitions in full, plus the carriage of
anything the envelope carries,** which is a boundary the act of 2026-08-02
made visible and worth stating rather than leaving to be inferred. Loop 0's
four definitions are shaped here entire. `turn-frame` and `fault-report` are
shaped here only as far as the envelope carries them, their payload variants
and, for the frame, the election section 6 holds, because
`organ-envelope`'s representation is this document's. **The token trio is held
at section 4.4 and its encoding is not this document's**, a division the act of
2026-08-08 made after an earlier wording deferred both together. It rides the
decode socket, which is not an organ channel per `weaver-spu-PRD` section 13.2,
so the hot-path measurement elects what it looks like on the wire. What cases it
carries is the decode contract's determination and this crate holds it, because
this crate holds types rather than creating them. A later workflow reads that
boundary and knows which side its vocabulary lands on before it asks.

Four of the charter's thirteen definitions, then: the envelope every organ
channel carries, and loop 0's trio named for the loop whose traffic it carries
rather than for a sender, per the naming ruling of 2026-08-01. The nine that
stood when this sentence was written became thirteen with the label trio of
2026-08-19 and `tool-name` of the tool workflow, neither of which moves the
four.

### 4.1 The envelope

```rust
pub struct OrganEnvelope {
    pub exchange: ExchangeId,
    pub position: Position,
    pub payload: Payload,
}

pub struct ExchangeId {
    pub opener: Opener,
    pub ordinal: u64,
}

pub enum Opener {
    Admin,
    /// A record written before 2026-12-30 spells it `harness`, and a reader takes both.
    Coordinator,
    Spu,
    Gate,
}

pub enum Position {
    Open,
    Continue,
    Close,
}

pub enum Payload {
    Directive(LifecycleDirective),
    Answer(LifecycleAnswer),
    Refusal(LifecycleRefusal),
    Frame(TurnFrame),
    Fault(FaultReport),
    Tool(ToolExecution),
    ToolAnswer(ToolOutcome),
    ToolCancel,
    ToolInterrupt,
    FilesSave,
    FilesSaved(FilesOutcome),
}

pub enum FilesOutcome {
    Saved { list: String, files: u64, bytes: u64, skipped: u64 },
    Failed { word: FilesWord, detail: String },
}

pub enum FilesWord {
    StoreFull,
    StoreFailed,
    TimeOut,
    ShellConLost,
}

pub enum RefusingOrgan {
    Spu,
    Gate,
}
```

**The agent's files cross in four places** (`weaver-shell-con-Spec` section 12.1).
`Raise` carries `files`, the SHA-256 of the list to lay, and omits the member where
there is none, so a raise without it is byte for byte what it was. `FilesSave` is the
coordinator loop's ask of the gate, `{"kind":"files_save"}`. `FilesSaved` is its answer,
`{"kind":"files_saved","body":{...}}`, the body tagged `outcome`, `saved` or `failed`,
with the words in `snake_case`. `SavePointLeg::Files` names the leg and the word,
`{"files":{"word":"store_full"}}`, the four other legs unchanged. **`FILES_BOUND_MS`,
120,000, bounds a lay and a save**, and `leave_bound_ms(files)` is the leave's bound,
150,000 milliseconds and `FILES_BOUND_MS` more where `files`, the run being granted
shell-con: one function that the coordinator loop and admin both call.

**`Position` is three, per `weaver-organ-channel` section 1**, which defines a
message's position in its exchange as open or continue or close. A two-variant
reading would serve the minimal exchange, which opens and closes at once, and
would have nothing to say about a directive whose answer arrives after an
intermediate message, which the channel's own layer permits.

**`ExchangeId` is the opening party and an ordinal**, per the same section, and
`Opener` enumerates the four parties that hold an organ channel. Naming the party
rather than carrying a bare bit is what lets a capture read as itself, and the
enum grows when an organ does, which is a floor edit in the act that charters the
organ.

**The payload is a typed enum rather than octets, which is what makes the
encoding of 4.3 possible.** An earlier draft of this Spec carried
`payload: Vec<u8>` with a separate kind discriminant, on the reasoning that a
generic envelope would push each seam's vocabulary into the floor's signature.
The reasoning failed against the naming ruling: loop naming means the payload
types live on the floor already, so naming them here adds no dependency and
removes a layer of encoding. It also removed a defect, since octets inside a JSON
envelope render as an array of numbers by default, tripling the size and
destroying exactly the legibility the JSON election rests on.

**`Frame` is that rule's first exercise, from the token workflow's gate act of
2026-08-02.** The gate's turn exchanges cross the same organ channel the
lifecycle directives do, so the frame enters this enum rather than taking a
carrier of its own, and every consumer's match sees the addition, which is
what the rule below is for. **Its shape is elected, per the operator's ruling
of 2026-08-12: the frame carries its octets base64-encoded in one member, and
the measurement the earlier deferral waited on is not needed.**

```rust
pub struct TurnFrame {
    pub octets: String,
    pub dialer: Option<u32>,
    pub dialer_groups: Option<Vec<u32>>,
}

pub struct TurnRequest {
    pub text: String,
    pub role: Option<serde_json::Value>,
    pub conversation: Option<String>,
    pub person: Option<String>,
    pub run: Option<RunId>,
}

/// One line of the world's, by its one form or the other.
pub enum WorldLine {
    Request(TurnRequest),
    Report(DeliveryReport),
}
```

`octets` is the line's octets encoded base64, both directions, one definition per the
charter. **`dialer` is the peer uid the gate read at accept**, as of the operator's
ruling of 2026-10-06 (#1): present on every frame the gate carries inward, absent on a
response, and absent from a line written without it so a frame of before the member
still parses, per `weaver-coordinator-gate-contract` section 2. **`TurnRequest` is the
request line as the coordinator loop parses it**, per `weaver-gate-world-contract`
section 2: `text`, a string, and at most `role` beside it, each member once, decoded
typed rather than read as a value because a value's map collapses a repeated member to
its last spelling and would read `{"text":"x","role":"user","role":"system"}` as a
`system` line; a repeated member, an unknown member and a missing `text` refuse by name,
and `role` crosses as whatever the line wrote, `null` included, for the coordinator loop
to refuse every value, naming it, the string `system` included: every `system` line is
refused, from every dialer, on the operator's ruling of 2026-12-02, the system prompt
entering state through admin's `install-state` verb (`weaver-admin-Spec`).
**`conversation` and `person` are the request's two optional members**
(`weaver-gate-world-contract` section 2), on the operator's approval of 2026-12-29: each
1 to 64 bytes of ASCII letters, digits, `.`, `_` and `-`, the rule of
`set_conversation`'s name, and any other value, `null` included, refuses the line by the
member's name. **`run` names the run that the line is meant for**, on the operator's
approval of 2026-12-31: a string of 1 to 128 bytes, `LINE_RUN_BOUND`, and any other
value refuses by the member's name. The coordinator loop compares it, refuses the line where
that run would not take it, and keeps it nowhere. **`WorldLine` is the line in either
form**: an object with a `delivered`
member and no other is the report, which carries `run` and `exchange` and nothing else,
and every other object is read as a request, so a line that mixes the two refuses. The
parse is `TurnRequest::parse`, which refuses a line that does not open an object before
the typed decode, since serde reads a struct from an array by position and
`["x","system"]` would otherwise read as a `system` line. Its refusal quotes serde's
error text, which names an unknown member whole, through `echoed`: text carrying client
content is quoted whole up to `ECHO_BOUND`, 256 octets, and past it cut on a character
boundary with a marker naming the quoted text's full length (serde's whole message here,
whose tail of column and expected members a long name pushes past the cut), so a
refusal's close always fits the envelope it returns in (#504). Beside it the floor holds
`TOOL_ANSWER_LEAD`, 100 bytes, the most the coordinator loop sets before a tool's
answer, which the gate leaves out of `tool-answer-bytes`
(`weaver-coordinator-gate-contract` section 2). The encoding is RFC 4648 section 4's
standard alphabet, padded, with no line breaks and no interior whitespace, and the
decode refuses input the encode would not produce, so one octet sequence has exactly one
carried form. The encoding's implementation rides with the type, a floor obligation the
wiring act lands, so one implementation holds the canonical form for every party rather
than two crates agreeing by luck. The deferral offered two honest answers, a splice of
the line as it stands or an encoding that survives arbitrary octets, and held them for a
measurement over real client traffic. The constraint set decides without one. The gate
reads no frame, per its opacity rule and the `gate-client-content-unread` assertion, so
no party validates a line before it crosses: the world contract names UTF-8 NDJSON as
the client's format and names the coordinator loop as the party that refuses a line that
does not parse, which admits arbitrary octets onto the seam by construction. A splice
therefore fails exactly when a client misbehaves, and it fails at the wrong layer: an
unparseable member makes the envelope undecodable, and an undecodable envelope is a
channel fault that ends service, so a hostile line would convert a refused turn into a
dead channel. The encoding that survives arbitrary octets is the only answer left, and
base64 is its boring form: ASCII inside the JSON envelope, about a third larger than the
line rather than the tripling a numeric array costs, on a channel that carries one frame
per turn rather than the decode seam's per-token stream, so the hot-path concern the
deferral carried does not reach it. Encoding is carriage rather than reading, a
byte-blind transform parsing nothing, so the gate's opacity holds. The coordinator loop
decodes the member back to octets before the parse question the gate's turn half owns,
and what an undecodable member means behaviorally is that act's to state, the
representation alone being this document's.

```graph
node: types-frame-survives-arbitrary-octets
kind: assertion
tag: perturbation

edge: asserts
from: weaver-types
to: types-frame-survives-arbitrary-octets
```

**`Fault` enters on different grounds and the difference is worth stating.**
It is not a loop's vocabulary, so the rule below does not reach it: a fault
report is what any organ hands the coordinator loop across whatever channel it holds,
and it enters this enum because the gate's channel is an organ channel and
the gate has no second socket to carry it. The decode socket carries the same
floor definition inside its own trio rather than inside this envelope, which
is what makes `fault-report` one definition with two carriages instead of two
definitions that would drift.

**A later loop's vocabulary enters this enum in the act that charters that loop,**
which is the same loudness the trio's own case sets carry: one owner, contracts
drawing rather than growing, and a floor edit every consumer's match then sees.

**`Tool` and `ToolAnswer` are that rule's second exercise, from the tool
workflow's opening act of 2026-08-17.** The execution exchange that
`weaver-coordinator-gate-contract` section 2 opens crosses the same organ channel
the raise and the lower cross, so the ask and the answer enter this enum rather
than taking a carrier of their own. Two cases rather than one carrying
a discriminant, on this Spec's standing rule that a name earns its own variant
where a reader would otherwise infer which direction ran, which is the shape
the trio's directive and answer already take. `ToolCancel` joined them on
2026-09-22, the cancel that contract's section 2 sends inside an open
execution at the continue position, a unit case because it carries nothing
beyond its kind, and the first traffic in this program to take that position.
`ToolInterrupt` joined them with the lifecycle act (2026-10-09), on the operator's
ruling of that date recorded on #1: the coordinator loop sends it as it sends the
cancel, inside an open execution at the continue position, when the agent's unload
interrupts a tool call, and the gate ends the execution and answers
`Killed { by: unload }` (`weaver-admin-Spec` section 3, S4 x tool return). A unit case,
for the cancel's reason, and a case apart from the cancel because what it owes differs:
an interrupted call is re-runnable after the reload, and a cancelled one owes nothing.
**The first outcome wins**: a result the gate sent before the interrupt reached it
stands, recorded completed with its result, delivered to the turn as in S3 and never
re-runnable, the interrupt crossing it dropped as a cancel is; only a call the interrupt
actually ended is `Killed { by: unload }` and re-runnable.

```rust
pub struct ToolExecution {
    pub name: ToolName,
    pub arguments: String,
    pub clock_ms: u64,
}

pub enum ToolOutcome {
    Result { content: String },
    Refused { reason: String },
    Errored { detail: String },
    Killed { partial: Option<String>, by: KillCause },
}

pub enum KillCause {
    Clock,
    Cancel,
    Unload,
    FlowFailure,
    Fault,
    Memory,
}
```

**The ask carries what the family parse recovered and the coordinator loop interprets
none of it**, per that contract's section 2: the tool's name as the model
spoke it, the arguments as the emission held them, and the caller's clock.
`ToolName` is the definition the parse mints, drawn by that contract's
vocabulary clause and defined at `weaver-types-PRD` section 2.3. The clock is
counted in milliseconds, which is this definition's election, the contract
fixing the rule that one clock governs and not the unit it is read in.

**The answer's four contents are the contract's and no case is this
document's**, told apart by tag alone, the rule beneath the four being who
speaks in the return: a result is the tool's own words, a refusal is the
gate's voice with nothing run (or the coordinator loop's, for a call naming a tool the
enter did not grant, which never reaches the gate, #29), an error is the machinery's,
and a kill carries no tool voice by construction, the output drained before the kill
riding as an attachment rather than as a result. Every one of them is content rather
than a channel fault, because each is a fact the model must learn. Since 2026-09-22 a
kill names what ended it, the clock or the caller's cancel, in a field rather
than a fifth case, because the rule beneath the four is who speaks and nobody
speaks in either kill: one content with two causes, so the record can tell a
tool that ran out of time from one the operator stopped. **`Unload` joined them with the
lifecycle act (2026-10-09)**, `by: unload`: a call the agent's unload interrupted, its
return blocked during the graceful unload's drain, which the gate answers to
`ToolInterrupt`, or the call never sent from the wind-down, which the coordinator loop
completes in its own word, which the record names as the unload's so the call reads as
never finished and re-runnable after the reload (`weaver-admin-Spec` section 3, S4 x
tool return and S5 x tool return), and not as the caller's cancel, which owes no re-run.
A result that crossed the interrupt stands and is never re-runnable (the first outcome
wins, `weaver-coordinator-gate-contract` section 2). **`Fault` joined them with the same
act** (Codex on #109, round 38), `by: fault`: a call the gate's death left unanswered,
which the coordinator loop closes in its own word, its outcome indeterminate and never
re-run automatically, the shell possibly still running or done, unlike an unload's
interrupted call, which is re-runnable (`weaver-admin-Spec` section 3, the organ-death
table; `weaver-coordinator-gate-contract` section 5). A new variant an older record
cannot hold, it needs no optional-at-read rule. **`Memory` joined them with
shell-con's limit on memory**, `by: memory`: a process of the program was killed for
passing it. shell-con's answer alone says it, and no cancel or interrupt names it
(`weaver-gate-shell-con-contract` section 3).

**The two definitions are owed to the charter and no act has carried them.**
`weaver-types-PRD` section 2.3 admits a wire definition when a contract draws
it, and `weaver-coordinator-gate-contract` section 7 draws `tool-name` and nothing
else of this exchange, so the ask, the cancel, and the answer are represented here while
the vocabulary nodes they would map to do not exist. Declaring them in the
charter on this document's demand would invert the direction the corpus runs
in, so the owing is a contract act reaching both parties to that seam rather
than this one, and it is named here so a reader does not read the silence as a
ruling.

### 4.2 The trio

```rust
pub enum LifecycleDirective {
    Enter { payload: Box<EnterPayload> },
    Leave { cause: Cause, forced: bool, rollback: bool },
    JoinLeave { cause: Cause },
    SavePoint { cause: Cause },
    Stop { cause: Cause },
    HeldTurn { answer: HoldAnswer, run: String, turn: String, uid: u32 },
    SetConversation { channel: u64, conversation: Option<String>, uid: u32 },
    Observe,
    Fork { cause: Cause, run: RunId, replay: Box<EnterReplay>, lineage: Lineage },
    EndFork,
    Admit { instruction: SpuInstruction },
    Release,
    Raise {
        instruction: GateInstruction,
        socket: PathBuf,
        shell: Option<ShellGrant>,
        shell_con: Option<ShellConGrant>,
        files: Option<String>,
    },
    Quiesce,
    Lower,
    Load { agent: AgentName },
    Unload { agent: AgentName },
    Validate { agent: AgentName },
    Show { agent: AgentName },
    SavePointVerb { agent: AgentName },
    Restore { agent: AgentName },
    ForceUnload { agent: AgentName },
}

pub enum LifecycleAnswer {
    Ready,
    Left {
        save_point: Option<SavePointReport>,
        forced: bool,
        no_state: bool,
        fork_cut: Option<ForkCut>,
    },
    SavePointTaken { report: SavePointReport },
    RestoreNamed { save_point: String, name: String },
    TurnAborted { turn: TurnKey },
    AtRest,
    Admitted,
    Released,
    GateReady,
    GateQuiesced,
    GateStopped,
    Validated { tool_text: Option<String> },
    State {
        state: AgentState,
        load: Option<Box<LoadFacts>>,
        constituents: Vec<u32>,
        replay: Option<Box<ReplayStanding>>,
        changes: Option<Box<ChangesWaiting>>,
        fork: Option<Box<ForkStanding>>,
    },
    InTransition,
    LoopInstalled { sha256: String, bytes: u64, name: String, max_decodes: u8 },
    LoopLaid { sha256: String, bytes: u64, laid: String, name: String, max_decodes: u8 },
    LoopsListed { loops: Vec<ListedLoop> },
    LoopRemoved { name: String },
    NoLoop,
    GateRequest { request: String },
    GateAdopted { agent: String, agent_id: String, sha256: String },
    PromptSeeded { sha256: String, bytes: u64, save_point: String },
    StateSeeded { sha256: String, bytes: u64, save_point: String, entries: Vec<SeededEntry> },
    StateInstalled { sha256: String, bytes: u64, save_point: String, save_point_sha256: String, entries: SeedEntries },
    PromptHeld { sha256: String, bytes: u64, save_point: String },
    NoPrompt,
    PromptUnkept { sha256: String, save_point: String },
    PromptUnknown { save_point: String },
    SavePoints { keep: Option<u64>, lines: Vec<SavePointLine>, cut: Option<u64> },
    SavePointsKept { keep: u64, marks: Vec<SavePointMark> },
    SavePointNotHere { save_point: String },
    ModelChecked { file_type: FileType, files: u64, artifact: String },
    SchemaLaid { sha256: String, bytes: u64, version: u64, origin: String, again: bool },
    TablesInstalled { sha256: String, bytes: u64, save_point: String },
    TurnReleased { run: String, turn: String },
    TurnRefused { run: String, turn: String },
    ConversationTaken { channel: u64 },
    ConversationKept { channel: u64, conversation: Option<String>, at: ConversationAt },
    Replaying { run: String, session: String, source: ReplaySource, turns: u64 },
    Forking { run: String, beside: String, source: ReplaySource, turns: u64 },
    ForkEnded { run: String, outcome: ReplayEnd, lost: u64 },
}

pub struct ForkCut {
    pub run: String,
    pub lost: u64,
}

pub struct ForkStanding {
    pub run: String,
    pub source: ReplaySource,
    pub turns: u64,
    pub done: u64,
    pub outcome: Option<ReplayEnd>,
}

pub enum HoldAnswer {
    Release,
    Refuse,
}

pub enum ConversationAt {
    NextTurn,
    NextLoad,
}

pub struct SavePointLine {
    pub name: String,
    pub sha256: String,
    pub ordinal: u64,
    pub taken: String,
    pub how: SavePointHow,
    pub prompt: Option<String>,
    pub loadable: Loadable,
    pub marks: Vec<String>,
}

pub enum SavePointHow {
    Published,
    Named,
}

pub enum Loadable {
    Yes,
    No { reason: String },
}

pub struct SeededEntry {
    pub key: String,
    pub sha256: String,
    pub bytes: u64,
}

pub struct SavePointReport {
    pub save_point: String,
    pub name: String,
    pub run: RunId,
    pub sequence: u64,
    pub turn: u64,
    pub event_run: RunId,
    pub position: u64,
    pub files: Option<String>,
    pub prompt: HeldPrompt,
    pub entries: Option<SeedEntries>,
    pub idle_since: Option<String>,
}

pub struct SeedEntries {
    pub sha256: String,
    pub count: u64,
}

pub enum HeldPrompt {
    None,
    One(String),
    Several,
}
```

**`Leave` carries `forced` and `rollback`, `SavePoint` is the on-demand save point, and
`Left` names the leave's save point**, as of A3.2 on the operator's rulings of
2026-10-06 on #1. `rollback` is true only on a load's rollback (`weaver-admin-Spec`
section 3, S1 x `Leave`; Codex on #109, round 28), and always comes with `forced` true:
the coordinator loop takes no save point and runs no wind-down for it in any position,
`Entered` included, so a rollback is told by the directive, never by the coordinator
loop's position. Like `forced`, it is required on the wire with no default, a `Leave`
without it refusing at the parse. `SavePointReport` is what the coordinator loop reports
of a finished save point, its digest, the finished name the member gave it, the position
it covers (`run`, `sequence`, `turn`) and the trace position of the `save_point` event,
its own run and sequence (`event_run`, `position`), so admin's manifest records the
event's position without reading the record; `Left` carries none where a forced leave's
save point could not be taken, the binding is diagnostic, or the leave is a load's
rollback, which takes none (`weaver-admin-Spec` section 3, S1 x Leave), a forced leave
otherwise taking its save point as any leave does (the forced unload). `files` is the
SHA-256 of the list of the agent's files that the save point names, its format in
`weaver-shell-con-Spec` section 11, and the member is absent where it names none. Admin
writes its manifest's from the file it reads and never from the report.

**The lifecycle act (2026-10-09) adds six cases and three members**, `Left.forced`, `Left.no_state` and `Leave.rollback`, on the lifecycle
state table approved by the operator on 2026-10-09, recorded on #1, which
`weaver-admin-Spec` section 3 holds; each cites the row it carries and none restates
it. **`Left`'s `forced`** is the leave's state at its end, per `weaver-admin-Spec` section
3's definition of `forced` (directed forced, joined, a declared bound passing, or a dead gate or SPU), so every invocation answered `Left` concludes by it, the first closing the
marker as the leave ended (`weaver-admin-Spec` section 3, the conclusion), and it agrees with the `unload` event's `forced` (I2). It is always on the wire,
and a `Left` without it refuses at the parse, as `Leave.forced` does: no default carries
an older writer forward (the operator's ruling of 2026-10-08 on #1). **`Left`'s
`no_state`** means the run has no state to keep: true for every diagnostic binding,
which keeps no state, and for a serving run with no member seam, so that a `Left` with no save point says why on the
wire: `no_state` true is a run with nothing to keep (`Closed`), and `no_state` false with
`forced` true is a forced leave whose save point was not taken (`Forced`), admin
reading neither from the declaration (`weaver-admin-Spec` section 3, the conclusion's
outcomes; Codex on #109, round 34). It is required on the wire with no default, as
`forced` is. The wire is not
durable, a frame being read by the process it was sent to and never stored, so the record's rule that an added payload member
is optional at the read (`weaver-trace-Spec` section 3) does not apply to it. **`JoinLeave`** is a `force-unload` that does not hold the invocation lock,
carrying the forcing caller's cause, which the coordinator loop records as the `unload`
event's `forced_by` where it is the first force to turn the still-graceful leave forced
(not a later join, nor one into a leave a declared bound already turned forced): it
joins a pending leave and is answered with that leave's `Left`, a later join receiving
the same `Left` and named nowhere, or is refused `OutOfOrder` where none is pending (the
forced unload, joining; I1). **`NoResidency`**, standing as the SPU seam's refusal where
no model is resident, is also the refusal a request meets after the agent's SPU has
died, the run standing until its unload (`weaver-admin-Spec` section 3, ruling (B) of
2026-10-09); it adds no case. **`Unloading`** is the refusal a request meets during the
graceful unload's drain, "the agent is unloading": the coordinator loop answers each
frame the gate flushes to it with it through the gate, the connection standing, and
records it as a refusal of the leave (`weaver-admin-Spec` section 3, S4 and S5 x dialer
request, and I5). One fact, the agent leaving, and no claim about the request.

**Diagnostic setup rollback also uses NoResidency for the original Enter**
(the coordinator loop's Spec 6.1.1 DIAGNOSTIC-SETUP-ROLLBACK). In that one aggregate
outcome it means rollback withdrew admission before Ready. It does not assert that a
device was already emptied; the rollback's successful Left remains the cleanup outcome.
An already established Enter refusal retains its exact code. This adds no enum
case or wire member and does not change NoResidency on an SPU request.

**`Quiesce`** is the coordinator loop's to the gate, the graceful unload's first act at
the gate but for a `ToolInterrupt` that precedes it where a tool call is out,
and **`GateQuiesced`** the gate's answer once it has closed its listener, stopped
reading and flushed every frame it admitted to the coordinator loop (the graceful
unload, step 2; I5). The verbs need no new case: `unload` and `force-unload` mirror the
command line as before, and what each prints in each state is
`weaver-admin-operator-contract` section 4.1's.
`RestoreNamed` is the `restore` verb's answer, the save point it judged and entered in
the manifest. The three verbs mirror the command line as `SavePointVerb`, `Restore` and
`ForceUnload`, the first named apart from the directive the worker receives.

**The Python loop's act (2026-11-29) adds three answers and one refusal**, for the loop
in and out (`weaver-admin-Spec` section 4, the loop folder, and
`weaver-admin-operator-contract` section 8.9). The two command lines add no directive:
neither reaches the worker, and admin answers each itself.
- **`LoopInstalled`** answers an install: the sha256 and the byte count laid, and the
  loop's `name` and `max_decodes`.
- **`LoopLaid`** answers a read where the loop asked for is laid. It names the sha256
  and the byte count of the bytes read, `laid`, the wire file's modification time in
  UTC, RFC 3339 to the second, and the loop's `name` and `max_decodes`. It is the one
  answer followed by more than itself on standard output: exactly `bytes` raw bytes
  after its line.
- **`LoopsListed`** answers a read asking for the list, from the operator contract's
  version 10: every laid loop as a `ListedLoop`, `{"name","sha256","bytes","laid",
  "max_decodes"}` in that order and no other member, in name order, none where none is
  laid.
- **`LoopRemoved`** answers `remove-loop` where it removed the loop named: the loop's
  `name`, on the operator's approval of 2026-12-17 (`weaver-admin-Spec` section 4,
  `remove-loop`). The line adds no directive, and admin answers it itself.
- **`NoLoop`** answers a read or a removal where the agent's folder or `loop/` does not
  stand, or no loop of the name asked is laid.
- **`LoopRefused`** refuses an install's input before a byte is laid, or a read's or a
  removal's line before anything is opened. `cause` names which part failed:
  - `frame`: the line, or the count of the bytes;
  - `digest`: the bytes' sha256 against the line's;
  - `encoding`: bytes that are not UTF-8, or that hold a NUL;
  - `input`: a read's line that is not `{"name":"<name>"}` or `{"list":{}}`, a
    removal's that is not `{"name":"<name>"}`, or either past 128 bytes;
  - `name`: a name outside the grammar `[a-z0-9-]{1,64}`, or `wires`;
  - `cap`: a cap outside 1 to 63, or written with a leading zero;
  - `count`: a ninth name, where 8 are laid.

  The module `laid_loop` holds the grammar, the bounds (`LOOPS_LAID` 8, the name's 64
  bytes, the cap's default 8 and its most 63, the read's line 128 bytes), the read's
  line judged by `read_loop_line`, and the two shapes `ListedLoop` and `LaidLoop`, each
  refusing an unknown member.

  A folder out of shape is `BoundaryUnverified`, as at a load.

**The gate-con act (2026-12-01) adds two answers, three refusals and their cause**, for
gate-con's enrollment (`weaver-admin-Spec` section 4, gate-con's enrollment, and
`weaver-admin-operator-contract` section 8.11). The two command lines add no directive.
- **`GateRequest`** answers `gate-request`: `request`, the PKCS #10 certificate request
  in PEM, as `gate-con request` printed it.
- **`GateAdopted`** answers `gate-adopt`: the `agent` and `agent_id` gate-con's `adopted`
  line named, and the `sha256` of the config laid.
- **`GateEnrolled`** refuses either line where gate-con's config already stands.
- **`GateNotRequested`** refuses an adopt where the key or the kept request does not
  stand.
- **`GateRefused`** refuses a step of either line. `cause` names it:
  - `command`: gate-con's command did not end within its bound or wrote past it;
  - `request`: `gate-con request` ended otherwise than with its `request` line, or a
    key it would replace did not remove, or its line was not kept;
  - `frame`, `digest` and `encoding`: the adopt's input, as `LoopRefused` names them,
    `encoding` also naming bytes that are not one JSON object;
  - `answer`: `gate-con adopt` refused the answer;
  - `adopt`: `gate-con adopt` ended otherwise, or could not be run as gate-con's
    account;
  - `config`: the config it wrote is out of its shape;
  - `laying`: the config could not be laid before its rename.

  `exit` is gate-con's exit status where its command ended with one. `reason` is
  gate-con's own words: its `refused` line's reason for `answer`, and otherwise the
  last line of its standard error, at most 1024 bytes. Both are absent where they do
  not apply.

**The prompt act (2026-12-02) adds five answers, two refusals and one member**, for the
system prompt and a previous state through admin (`weaver-admin-Spec` section 4, the
prompt and the save points, and `weaver-admin-operator-contract` section 8.12), on the
operator's ruling of 2026-12-02. The three new command lines add no directive:
`install-state`'s run, the verb that act named `seed` (`weaver-admin-Spec` section 4,
`install-state` is `seed` renamed), receives the ordinary `Enter`, under the `Seeding`
binding, and `Leave`, and `read-prompt` and `list-save-points` reach no worker.
- **`PromptSeeded`** answers `install-state`'s prompt form: the prompt's `sha256` and
  byte count, and the save point its run published.
- **`StateSeeded`** answers `install-state`'s state form, on the operator's ruling of
  2026-12-10: the same three, and `entries`, one `SeededEntry` per entry in write order, naming its
  `key`, the `sha256` of its value's spelling as the record holds it, and that
  spelling's `bytes`. No value crosses. At most 32 entries keep the answer within the
  64 KiB a verb's answer carries (`weaver-admin-Spec` section 4).
- **`StateInstalled`** answers `install-state`'s series, on the operator's approval of
  2026-12-24 (`weaver-admin-Spec` section 4.1): the prompt's `sha256` and byte count,
  the save point its run published, `save_point_sha256`, the sha256 of the published
  file's bytes, which `SavePoints` answers as that line's `sha256`, and `entries`, the
  `SeedEntries` the coordinator loop reported at the leave, the sha256 of the entries'
  canonical form and their `count`, at most 8192. It names no entry one by one, since a
  series' entries pass what the 64 KiB hold, and it is the digest and the count the
  manifest line carries. Its `kind` is `state_installed`.
- **`PromptHeld`** answers `read-prompt` where the manifest's latest line holds a prompt
  whose copy is kept. It names the `sha256`, the byte count and the save point, and is
  followed on standard output by exactly `bytes` raw bytes after its line, as
  `LoopLaid` is.
- **`NoPrompt`** answers `read-prompt` where no manifest stands or its latest line holds
  no prompt, **`PromptUnkept`** where the line names a prompt whose copy is not kept,
  and **`PromptUnknown`** where the line carries no `prompt` member, written before the
  member existed or holding more than one prompt message, so its
  state may hold a prompt admin holds no digest of.
- **`SavePoints`** answers `list-save-points`: the manifest's lines in ordinal order,
  newest last, and `cut`, the count of the oldest lines left out to keep the object
  within the 64 KiB a verb's answer carries, absent where none is. `taken` is UTC, RFC 3339 to the second, and `prompt` is the
  sha256 of the prompt the save point holds, or null where it holds none or its line
  carries no `prompt` member, which `PromptUnknown` tells apart for the latest line alone.
  `keep` is how many the agent keeps, and a line's `marks` are the owners that marked
  it, `[]` where there is none, each absent from an older admin's answer.
- **`SavePointsKept`** answers `keep-save-points`, on the operator's approval of
  2026-12-29: `keep`, and `marks`, each a `save_point` and its `owner`, as they stand
  after it. **`SavePointNotHere`** answers a mark whose save point the agent does not
  hold. **`KeepRefused`** refuses the line: `cause` is `input` for a standard input out
  of its shape and `count` for a mark past the hundredth (`weaver-admin-Spec` section 4,
  the save points kept). The line and the file it keeps are read and spelled by this
  crate's `kept` module, so admin and its service judge one shape.
- **`PromptRefused`** refuses `install-state`'s input before any lock. `cause` is `frame`,
  `digest` and `encoding` as `LoopRefused` names them, `identity`, a prompt whose
  identity answer would pass the state seam's answer bound, `entries`, a state-form
  entry outside the write's grammar or bounds, a key named twice, more than 32 entries
  in one frame, or an entry whose key names a table of the laid schema and whose rows
  break that table's columns (`weaver-admin-Spec` section 4), or `bound`, a series
  whose bytes pass the agent's bound on an install (`weaver-admin-Spec` section 4.1).
  A series' own faults, a frame out of its order or its count, are `frame`, and its
  entries' digest or count disagreeing with its first line is `digest`. **`bound`
  alone carries a sibling**, `bound`, the bound in force in bytes, as in
  `{"kind":"prompt_refused","cause":"bound","bound":16777216}`, absent under every
  other cause.
- **`RestoreUnnamed`** refuses a `restore` whose standard input names no save point, or
  is out of its one-line shape.
- **`ModelChecked`** answers `check-model`, on the operator's ruling of 2026-12-09: the
  serving decode binding's `file-type` the artifact was confirmed against, the count of
  files whose SHA-256 matched the binding's `sha256`, and the artifact as the
  declaration names it. It carries no digest, so it stays inside the root program's 64
  KiB bound (`weaver-admin-operator-contract` section 8) however many files the artifact
  holds (`weaver-admin-Spec` section 4, the model's check at pairing). `check-model`
  adds no directive and reaches no worker.
- **`ModelMismatch`** refuses `check-model` where the artifact differs from the binding.
  `check` is `file-type` or `base-sha256`. `declared` and `found` are the two values as
  text: the name and the header's value or `dtype`s, or the two digests, or the digest
  count and the file count where the digest's shape is not the artifact's. A GGUF with
  no `general.file_type` is found `absent`. `path` is the file judged.
- **`ChatFormUntested`** refuses a load, and `check-model`, where the model's chat form
  is not one this agent was tested with (section 4.7). `architecture` is the kind as the
  file spells it. `form` is the lowercase hexadecimal SHA-256 of the form's text, or
  `absent` where the file carries none, or `conflict` where it carries two that differ.
- **`ModelUnread`** refuses `check-model` where a file of the artifact could not be read
  as root: the artifact path is relative or off both models roots (`off-mount`), the
  path to the root is not root's, a file has more than one hard link or the agent's own
  account owns or can write a file (`custody`), or the file does not resolve, leads off
  the root, is not a regular file, closes a loop, or was added, removed or renamed in a
  directory of the walk during the check, or a path the check resolved no longer names
  the object it opened, or its header passes the read's bound or does not parse, or
  where a directory's containers are ambiguous. `path` is the file, or the directory in
  the last case, and `reason` says which. It is admin's own refusal, apart from the
  SPU's `ArtifactUnresolvable` and `ArtifactUnreadable`, which judge under the agent's
  identity.
- **`SavePointReport.prompt`** is the sha256 of the prompt the save point's run seated
  or entered, null where it held none, which admin writes on the manifest line.
  It is required on the wire, as the report's other members are, except where the
  save point holds more than one prompt message: there it is absent, since no one
  sha256 names them, and admin writes no member (the planning seat's decision of
  2026-12-04). The Rust type is `HeldPrompt`: `One(sha256)`, `None`, or `Several`.
- **`SavePointReport.entries`** is the count and digest of the entries a state-form
  install's `Seeding` run wrote and read back, present wherever the enter named entries,
  a count of zero included, and absent on every other report, which admin writes on that
  run's manifest line (`weaver-admin-Spec` section 4). **`EnterBinding::Seeding`'s
  `entries`** names the same two for the memfd the enter carries as its third
  descriptor, absent under the prompt form. Both are absent on the wire where `None`, so
  a prompt-form install's enter and report keep their earlier bytes.
- **`SavePointReport.idle_since`** is the sha256 of the save point that the run loaded,
  where it then did nothing until its leave (`weaver-coordinator-Spec` section 6). It is
  absent on the wire where `None`, so an earlier report keeps its bytes, and admin reads
  an absent one as a run that did something.
- **`EnterPayload.acts`** names the `sha256` and `count`, from 1 to 256, of the act
  records a serving or `Seeding` enter hands in its sealed memfd, its last descriptor
  (`weaver-admin-coordinator-contract` section 3), absent where admin's queue is empty and
  always under the diagnostic binding, and absent on the wire where `None`, so an enter
  that hands none keeps its earlier bytes.
- **`AdminActRecord` is the shape of one act's record**, on the operator's word of
  2026-12-11 that every admin act on an agent writes a timed record to that agent's
  trace. Admin renders it and the coordinator loop judges it, both through this type,
  and the trace carries it spliced as `admin.act`'s payload (`weaver-trace-Spec` section
  3, which holds what each member means). `inputs` is absent on the wire where empty and
  each `Option` where `None`. **The judgment refuses** a record carrying a member the
  type does not name, a record whose `act` is not 16
  lowercase hexadecimal characters, whose `answer` and `refused` are not exactly one
  present, whose `started_monotonic_ns` or `ended_monotonic_ns` is not a decimal string
  of a `u64` or whose monotonic end is before its start (the wall clock may step, so
  its two are never compared), whose `boot` is not the
  kernel's 36-character identifier, whose `verb` is not one of admin's verbs, or whose
  compact spelling passes 4096 bytes. **The coordinator loop splices the type's own
  rendering of the parsed record**, its members in declaration order, never the memfd's
  bytes, so a record admin spelled another way lands on the trace in the canonical form,
  while the enter's digest stays over the bytes admin handed.
- **The loop's write grammar is the floor's** (`write_grammar`, on the planning seat's
  word of 2026-12-11 in the widened seed's code act): the strict reading of a JSON value
  that refuses a member named twice and a lone surrogate, a key's rule, a written value's
  judgment and compact spelling (`weaver-coordinator-loop-contract` section 2.2), and a
  state-form install's entries judged and spelled in their canonical form
  (`weaver-admin-Spec` section 4). They are pure functions over bytes and values, and
  take no digest. The coordinator loop's relay judges a loop's `write` with them, admin
  judges an install's entries with them, and the coordinator loop reads the install's
  memfd back with them, so every digest over a spelling is taken over one
  implementation's bytes. Beside the written value's bound it holds the length past
  which the tee adds nothing to a frame, `CARRYING_ELECTED_BOUND` (`weaver-trace-Spec`
  section 11), which the state member reads. The trace crate links no floor crate, so
  the coordinator loop, which links both, holds each of the two equal to the trace
  crate's at compile time.

**The schema act (2026-12-11) adds one answer and one refusal**, for the schema file
laid in the agent's territory (`weaver-admin-Spec` section 4, the schema, laid, and
`weaver-admin-operator-contract` section 8.16), on the operator's rulings of 2026-12-11
that the agent owns its schema and that a changed schema is a new agent. Its command
line, `lay-schema`, adds no directive: it stands no run, reaches no worker, and admin
answers it itself. `install-state` adds no answer: it answers as the verb the prompt act
named `seed` answers, above (`weaver-admin-Spec` section 4, `install-state` is `seed`
renamed).
- **`SchemaLaid`** answers `lay-schema`, `schema_laid` on the wire: the `sha256` and the
  byte count (`bytes`) of the file as laid, the `version` and `origin` the frame named,
  which the declaration's `[state-schema]` now names beside the `sha256` (section 2.1),
  and `again`, true where the file and the table both stood already with these values
  and nothing was written.
- **`SchemaRefused`** refuses `lay-schema`, nothing written. Its line is flat: `cause`
  is a unit name, and `field` is a sibling member present only beside `grammar`, as in
  `{"kind":"schema_refused","cause":"grammar","field":"table.0.name"}`. `cause` names
  which part failed:
  - `frame`, `digest` and `encoding`: the input, as `LoopRefused` names them, before any
    lock, `frame` also naming a `version` or an `origin` outside section 2.1's rules.
  - `grammar`: bytes the floor's schema grammar refuses (section 2.1), `field` naming
    the member the parse names, absent where it names none.
  - `laid`: a schema already laid or already named, the file or the declaration's
    `[state-schema]` holding other values than the frame's, both left as they stood,
    since a changed schema is a new agent and no verb replaces a laid schema.
  - `routes`: a schema that declares no `routes` under a frame that asks for them
    (`weaver-admin-Spec` section 4), version 9's.
- **`TablesRefused`** refuses an install's rows of the nine tables or `queries`, or of a
  table a named append names, nothing written (`weaver-admin-Spec` section 4). Its line
  is flat,
  `cause` a unit name and every other member a sibling present only where it applies,
  as in
  `{"kind":"tables_refused","cause":"check","table":"routes","row":2,"check":"spelling","column":"caller_kind"}`.
  `cause` `check` names the table, the row's place among that table's rows counted
  across its parts where the check is of a row, the check by `TablesCheck::wire_name`
  and, for a check of one column, the column (section 2.1). `install-tables` adds four
  causes for its input (`weaver-admin-operator-contract` section 8.18): `frame`,
  `digest` and `encoding` as `LoopRefused` names them, `frame` also naming an object
  that is not exactly `entries` holding an array, and `entries`, an entry outside the
  write's grammar or the rules for a table's rows and parts, a declared table of the
  nine or `queries` missing, or a key that names none of them, with `table` naming the
  table where the entry is one of the nine's or `queries`, and absent otherwise.
- **`TablesInstalled`** answers `install-tables`: the frame's `sha256` and byte count,
  and the save point its tables-form `Seeding` run published, which the next load
  seats.
- **`NoSavePoint`** refuses `install-tables` where no save point stands to restore,
  since the first laying of the tables is `install-state`'s.

**The version 9 act (2026-12-17) adds two directives, four answers, three refusals and
one member**, for the held turn and a channel's conversation (`weaver-admin-Spec`
section 4, `weaver-admin-operator-contract` sections 8.17 and 8.19, and
`weaver-admin-coordinator-contract` section 3), on the operator's rulings of 2026-12-16.
Each enum spells its cases in snake case, and every struct refuses an unknown member.
- **`HeldTurn`** is admin's seventh exchange, opened by `release-turn` or `refuse-turn`:
  `answer`, `release` or `refuse` by the line's name, the held turn's `run` and `turn`
  as the `turn.path` `held` record's envelope names them, and `uid`, the uid sudo
  reports. **`TurnReleased`** and **`TurnRefused`** answer it, naming the run and the
  turn, and are the lines' answers. **`NotHeld`** refuses it where the running worker
  holds no turn by that identity, naming the asked run and turn, and admin answers it
  for every `OutOfOrder` too. **`HoldAnswerRefused`** refuses a line's standard input
  before anything is dialed: `cause` `input` for a line out of its shape, `run` or
  `turn` for a value empty, past 256 bytes or holding a control character.
- **`SetConversation`** is the eighth exchange, opened by `set-conversation` once the
  setting is kept: the `channel`, the route's `position` from 0 to 2^53 - 1, the
  `conversation`, 1 to 64 bytes of ASCII letters, digits, `.`, `_` and `-`, or `null`
  to clear it, and `uid`. **`ConversationTaken`** answers it, naming the channel.
  **`ConversationKept`** is the line's answer: the channel, the conversation and `at`,
  `next_turn` where the worker took it and `next_load` otherwise.
  **`ConversationRefused`** refuses the line: `cause` `input` for a standard input out
  of its shape, `count` for a 65th channel.
- **`Replaying`** answers `replay` once its run stands, on the operator's word of
  2026-12-30: the `run`, the `session` it stands under, the `source` and the `turns` it
  will feed. **`ReplayRefused`** refuses it: `cause` is `input`, `frame`, `digest`,
  `encoding` or `stream` for what was sent, `go_on` for a playing on out of its shape
  or with a word that is not built, and `model` or
  `context` where the record names another than the declaration, which alone carry
  `recorded` and `declared` (`weaver-admin-Spec` section 4.2).
- **`Fork`** is admin's ninth exchange and **`EndFork`** its tenth, on the operator's
  approval of 2026-12-31 (`weaver-admin-Spec` section 4.3 and
  `weaver-admin-coordinator-contract` section 3). `Fork` carries the side run's name,
  `replay` as an enter that plays on names it, the lineage of the save point and the
  cause. **`Forking`** answers it once the new context stands: the side run, the real
  run beside it, the source and the turns that are fed. **`ForkEnded`** answers
  `EndFork`: the side run, the feeding's outcome, `stopped` where it had not ended, and
  `lost`, the lines of its trace that were not written. **`ForkRefused`** refuses a
  fork and leaves the run as it was. `ForkInput` is one flat word on the wire: a cause
  of a replay's, or `changes`, `cut` or `memory`, and `needed` and `free` stand beside
  `memory` alone, in bytes. `fork` of `State` and `fork_cut` of `Left` are absent where
  no fork stood.
- **`NotReady`** refuses a start, or a verb that opens the territory, where a part that
  it needs is not there yet: `missing` is `models_disk`, `state_disk`, `driver` or
  `card`. `needed` and `found` count cards and stand beside `card` alone
  (`weaver-admin-Spec-vm-environment` section 1).
- **`ConsultRefused`** refuses a load where a further model named under
  `spu-instruction.consults` did not stand: `name` is its entry and `reason` the refusal
  that the same failure of the decoder gives, boxed as `OrganRefused`'s is
  (`weaver-coordinator-Spec` section 3).
- **`conversations`** on the enter is every channel's current conversation as admin
  keeps it, in `channel` order, at most 64 lines, `[]` where none is set. Each
  **`ConversationLine`** carries the `channel`, the `conversation` and the `uid` that
  set it. It is required on the wire with no default, as every member the enter always
  carries is, and the floor's `conversation` module holds its grammar, the file's and
  the two lines' readers, and the bound: each line at most 127 bytes as the enter spells
  it, the member at most 8209.
- **`land_changes`** on the enter says whether the load lands what the last run did not
  save (`weaver-admin-Spec` section 4). It is required on the wire with no default, so
  turns are never lost behind an absence.

  A declaration that does not parse is `ConfigInvalid` as the parse names it, one whose
  binding stands no declared table is `ConfigInvalid` naming `state-schema`, and a laid
  file that does not judge is `BoundaryUnverified`, as at a load.

**`spu_instruction` is absent under the `Seeding` binding alone**: that run stands no
SPU, so the enter carries no instruction for one, and a `Seeding` enter carrying one, or
a serving or diagnostic enter without one, refuses `Malformed` at the parse.

**`Seeding`'s `prompt` is absent in the tables form alone** (`install-tables`,
`weaver-admin-coordinator-contract` section 3): that enter names the save point it
restores as the payload's `restore`, and the nine tables' rows as `entries`, and
enters no prompt, so the restored one stays. A prompt-form or state-form enter's
bytes are as they were, `prompt` present.

**`Enter`'s payload and `State`'s load are boxed**, as of 2026-09-06 per issue #475:
the two variants carried the whole of their enums' size onto every unit variant, four
hundred bytes on the directive and two hundred and eighty on the answer, on the two
channels a status read goes through since the observation exchange of 2026-09-04. A
boxed field crosses this seam as the field does, the serialization treating the box as
its content, so no contract's stated shape moves, and `OrganRefused`'s boxed reason
below is the same demonstration made earlier for a different reason.

```rust
pub struct LoadFacts {
    pub session: SessionId,
    pub run: RunId,
    pub declaration: String,
    pub artifact: ArtifactRef,
    pub residual_readout: bool,
    pub field: Option<u32>,
    pub surprisal: bool,
    pub state_election: StateElection,
    pub state_store: StateStore,
    pub state_member: bool,
    pub composer: Composer,
    pub drain_bound: Option<u64>,
    pub wind_down_bound: Option<u64>,
}

pub struct Composer {
    pub binary: String,
    pub file: Option<PathBuf>,
    pub sha256: Option<String>,
}

pub enum LifecycleRefusal {
    Unauthorized,
    Malformed,
    NoSuchAgent,
    CarriedWork,
    OutOfOrder,
    DescriptorsUnusable,
    BoundaryUnverified,
    ConfigInvalid { field: Option<FieldName> },
    ArtifactUnresolvable,
    ArtifactUnreadable,
    DeviceCannotAdmit,
    NoResidency,
    BindFailed,
    AgentRunning,
    InvocationInFlight,
    LockHolderUnknown,
    WorkerWouldNotExit,
    Unanswered,
    OrganRefused { organ: RefusingOrgan, reason: Box<LifecycleRefusal> },
    ConsultRefused { name: String, reason: Box<LifecycleRefusal> },
    ActivityNotAtRest,
    SavePointNotTaken { missed: SavePointLeg },
    Unloading,
    LoopRefused { cause: LoopInput },
    GateEnrolled,
    GateNotRequested,
    GateRefused { cause: GateCause, exit: Option<i32>, reason: Option<String> },
    PromptRefused { cause: PromptInput, bound: Option<u64> },
    RestoreUnnamed,
    ModelMismatch { check: ModelCheck, declared: String, found: String, path: String },
    ModelUnread { path: String, reason: String },
    ChatFormUntested { architecture: String, form: String },
    SchemaRefused { cause: SchemaInput, field: Option<FieldName> },
    TablesRefused {
        cause: TablesInput,
        table: Option<String>,
        row: Option<u64>,
        check: Option<String>,
        column: Option<String>,
    },
    NoSavePoint,
    NotHeld { run: String, turn: String },
    HoldAnswerRefused { cause: HoldInput },
    ConversationRefused { cause: ConversationInput },
    ReplayRefused { cause: ReplayInput, recorded: Option<String>, declared: Option<String> },
    ForkRefused {
        cause: ForkInput,
        recorded: Option<String>,
        declared: Option<String>,
        needed: Option<u64>,
        free: Option<u64>,
    },
    KeepRefused { cause: KeepInput },
    NotReady { missing: NotReadyPart, needed: Option<u32>, found: Option<u32> },
}

pub enum NotReadyPart {
    ModelsDisk,
    StateDisk,
    Driver,
    Card,
}

pub enum ReplayInput {
    Input,
    Frame,
    Digest,
    Encoding,
    Stream,
    Model,
    Context,
    GoOn,
}

pub enum ForkInput {
    Replay(ReplayInput),
    Changes,
    Cut,
    Memory,
}

pub enum HoldInput {
    Input,
    Run,
    Turn,
}

pub enum ConversationInput {
    Input,
    Count,
}

pub enum ModelCheck {
    #[serde(rename = "file-type")] FileType,
    #[serde(rename = "base-sha256")] BaseSha256,
}

pub enum PromptInput {
    Frame,
    Digest,
    Encoding,
    Identity,
    Entries,
    Bound,
}

pub enum LoopInput {
    Frame,
    Digest,
    Encoding,
    Input,
    Name,
    Cap,
    Count,
}

pub enum SchemaInput {
    Frame,
    Digest,
    Encoding,
    Grammar,
    Laid,
    Routes,
}

pub enum TablesInput {
    Check,
    Frame,
    Digest,
    Encoding,
    Entries,
}

pub enum GateCause {
    Command,
    Request,
    Frame,
    Digest,
    Encoding,
    Answer,
    Adopt,
    Config,
    Laying,
}

pub enum SavePointLeg {
    Answer,
    Finished,
    MemberDead,
    Published,
    Files { word: FilesWord },
}

pub struct EnterPayload {
    pub session: SessionId,
    pub run: RunId,
    pub spu_instruction: Option<SpuInstruction>,
    pub binding: EnterBinding,
    pub state_election: StateElection,
    pub state_store: StateStore,
    pub restore: Option<Lineage>,
    pub reset: Option<Reset>,
    pub stack: BTreeMap<String, String>,
    pub declaration: String,
    pub cause: Cause,
    pub operator: u32,
    pub library_path: Option<String>,
    pub drain_bound: Option<u64>,
    pub wind_down_bound: Option<u64>,
    pub turn_context: TurnContext,
    pub wires: Option<WiresElection>,
    pub loops: Vec<LaidLoop>,
    pub acts: Option<HandedActs>,
    pub schema: Option<CarriedSchema>,
    pub conversations: Vec<ConversationLine>,
    pub land_changes: bool,
    pub replay: Option<EnterReplay>,
}

pub struct ConversationLine {
    pub channel: u64,
    pub conversation: String,
    pub uid: u32,
}

pub struct CarriedSchema {
    pub sha256: String,
    pub bytes: u64,
    pub version: u64,
    pub origin: String,
}

pub struct WiresElection {
    pub file: String,
    pub sha256: String,
}

pub struct HandedActs {
    pub sha256: String,
    pub count: u64,
}

pub struct AdminActRecord {
    pub act: String,
    pub verb: String,
    pub command: String,
    pub uid: u32,
    pub inputs: Vec<ActInput>,
    pub answer: Option<String>,
    pub refused: Option<String>,
    pub run: Option<RunId>,
    pub save_point: Option<String>,
    pub started_wall_ms: u64,
    pub ended_wall_ms: u64,
    pub started_monotonic_ns: String,
    pub ended_monotonic_ns: String,
    pub boot: String,
}

pub struct ActInput {
    pub name: String,
    pub sha256: String,
    pub bytes: u64,
}

pub struct Lineage {
    pub save_point: String,
    pub run: RunId,
    pub sequence: u64,
    pub turn: u64,
    pub named_at_restore: bool,
    pub built_from: Option<Branch>,
}

pub struct Branch {
    pub parent: SessionId,
    pub run: RunId,
    pub through: u64,
}

pub struct Reset {
    pub prior_run: RunId,
    pub reason: ResetReason,
}

pub enum ResetReason {
    NoCleanUnload,
    ForcedUnload,
}

pub enum EnterBinding {
    Serving {
        gate_instruction: GateInstruction,
        shell: Option<ShellGrant>,
        shell_con: Option<ShellConGrant>,
        turn_tool_seconds: u64,
    },
    Diagnostic,
    Seeding { prompt: Option<String>, entries: Option<SeedEntries> },
}

pub struct FaultReport {
    pub case: FaultCase,
    pub account: Box<serde_json::value::RawValue>,
}

pub enum FaultCase {
    DeviceFaultDuringGeneration,
    ResidencyDegraded,
    ReadoutFaultWhileElected,
    ListenerLost,
    ClientConnectionFailedMidTurn,
    AdmissionFailingSystematically,
    RecorderCommitPressure,
    StreamWriteFailed,
    OrganDeathObserved,
    MessageRecordUndecodable,
    IdentityPrefixUnrecorded,
    ToolsContainmentUndelivered,
    LoopBroken,
    LoopNotStarted,
    StateLost,
}
```

**`StateLost` is the fault the coordinator loop authors where the agent's state stops**,
on the operator's approval of 2026-12-28. The run serves on and takes no later save
point, and the coordinator loop says it once a run (`weaver-coordinator-Spec` section
4). The payload is
`{"case":"state_lost","account":{"organ":"state","lost":"tee","first_missing":"41"}}`:
`first_missing` is the sequence of the first event that did not cross to state, spelled
as an envelope's `sequence` is, and no event from it on is in state. Where the member
died, events just before it may not have landed either, and the coordinator loop cannot
tell. Where the tee stands and the state seam died, `lost` is `"seam"` and
`first_missing` is `null`: what landed is not known. The line is turnless and stands
only between two turns or in the leave, so turns before it may be short in state
already.

**`LoopBroken` is the fault the relay authors where a pass breaks**, on the operator's
ruling of 2026-12-02: its account is the break's reason line of
`weaver-coordinator-loop-contract` section 4, and it stands directly before the turn's
close, `Stopped { reason: loop }`, or the halt's close where the pass had halted, which is how a reader tells a broken pass from a
refused one (`weaver-trace-Spec` section 3). A loop found broken between two turns has the
same fault without a turn.

**`LoopNotStarted` is the fault of a loop that did not start**: a fresh copy after a loop
broke, on the operator's approval of 2026-12-28 (`weaver-coordinator-loop-contract`
section 3.3, invariant 10), or the loop of a load, which is then refused
(`weaver-coordinator-Spec` section 2.5). It is turnless, one for each start that failed, and its account is
`{"reason":"<why>","last_word":<the launcher's or the runner's last line, or null>}`.

**`state_store` rides the enter resolved, beside the election, as of
2026-09-04.** The config holds it as an option whose absence means the
embedded engine, per section 2, and the payload holds it as admin resolved it
at inventory, so the coordinator loop never re-derives an absence and the load event it
authors names the engine, per `weaver-trace-PRD` section 3.1, and the member's own
vector carries no engine word, per `weaver-admin-Spec` section 6, one engine standing.

**`restore` and `stack` ride the enter as of 2026-09-04.** `restore` rides as `Lineage`,
resolved by admin from the save point the load restores, on the operator's ruling of
2026-10-02 on #58: the save point's digest, the run, sequence and last turn it covers,
whether it was named at a restore (`named_at_restore`, which replaced
`operator_supplied` with A3.2 on the operator's ruling of 2026-10-06 on #1 that there is
no operator-supplied save point), and, where the load plays on from a replay,
the source's session and the run and turn of its cut. **`reset` rides beside it and
apart from it, present where the agent's last run did not end in a clean unload**,
whether or not any save point stands, because a run that stopped before its first save
point still owes the record its reset, on the operator's ruling of 2026-10-02 on #58
that an unclean stop resets to the latest known-good save point and records the reset:
admin resolves it from its own clean-unload marker, per `weaver-admin-Spec` section 4,
naming the prior run and the reason, `NoCleanUnload` where the marker says the run never
unloaded cleanly, `ForcedUnload` where admin's `force-unload` ended it and its leave
save point could not be taken (A3.2, and `weaver-admin-Spec` section 3, I4),
`UnitFailed` having retired with the unit it read on 2026-10-03 (#50), and the
coordinator loop authors the reset event from it. It never carries the save point's
path, which admin read under its own custody and the coordinator loop has no business
holding, on the same discipline as the sink. The coordinator loop names the save point
on the load event, its last turn a recorded fact that numbers nothing, a restoring run's
turns starting at one per `weaver-coordinator-Spec` section 6.1, without opening
anything, the save point having reached the member by descriptor at the spawn per
`weaver-admin-Spec` section 6. `stack` is the digests of the organ binaries admin
started and of the agent's SPU and the gate it hands the worker to fork, keyed by the
binary's name, so the load event names the stack that ran it and a record is sufficient
for its own conditions without a deposit beside it, per `weaver-trace-PRD` section 3.1.
Both are admin's facts and the coordinator loop authors them as it authors the store's.
**`declaration` rides beside them as of 2026-09-04**, the digest of the declaration file
as admin read it at the inventory, so the coordinator loop names it on the load event
and answers it to an observation without holding the file, per issue #435. **`cause`
rides beside them as of 2026-10-03**, on the operator's rulings on #50: `cause` is
section 3.1's `Cause`, which the coordinator loop records on the load event, as the
`Leave` and `Stop` directives' own causes are recorded on the unload and stop events.
**No prompt rides a load's enter, in bytes or by digest**, on the operator's ruling of
2026-10-06 (#1): the system prompt is state, entered through admin's `install-state`
verb on the operator's ruling of 2026-12-02 (`weaver-admin-Spec`) and held by the
member, so a load's enter names no file and admin reads none at a load, and the record
of which prompt was in force is the `message.system` event the `Seeding` run authors,
per `weaver-trace-Spec` section 3. **`operator` rides the enter as of 2026-10-06**, the
uid the root's `operator` key names, per `weaver-admin-Spec` section 9; it is admin's
fact, copied from the root and read from no deployment by the coordinator loop, which
marks a turn's line `operator` where its `dialer` is this uid
(`state-management-spec-15` VB-ORIGIN). **`turn_context` rides the enter as of
2026-11-10** (#423), the declaration's election resolved by admin, `continuous` where
the declaration is silent, and required on the wire, per section 2's `turn-context`.
**`wires` rides the enter as of 2026-11-26**, the loop admin found standing in the
agent's own folder (`weaver-admin-Spec` section 4): the wire file's path as admin read
it, and `sha256`, the lowercase hex sha256 of the bytes it read, which the relay
compares with the runner's `hello` (`weaver-coordinator-loop-contract`). It is absent
under a diagnostic binding alone, never null: a serving binding with no loop folder is
refused before the enter. An unknown member of it refuses. The interpreter and the grant
are not in it: the launcher reads them from the grant file the stack laid
(`weaver-coordinator-Spec` section 2.5). **`loops` rides the enter from the operator
contract's version 10** (`weaver-admin-Spec` section 4, several loops, by name), beside
`wires`: an array of every laid loop, 1 to `LOOPS_LAID` (8), in name order, each a
`LaidLoop`, `{"name","file","sha256","max_decodes"}`, the name under the grammar
`[a-z0-9-]{1,64}` other than `wires`, `file` the wire file's path as admin read it, as
`wires` names it, `sha256` the lowercase hex sha256 of the bytes admin read, and
`max_decodes` from 1 to 63, no name twice. `wires` names the one the run composes with,
the loop `default` where it is laid and the first by name otherwise. It is empty and
absent on the wire under a `Seeding` or diagnostic binding, and an unknown member of a
loop refuses. **The coordinator loop judges it at the enter**
(`EnterPayload::well_formed`, by `laid_loop::loops_admitted`): more than 8, out of name
order or a name twice, a name, cap or digest out of its shape, an empty `file`, or any
loop under a `Seeding` or diagnostic binding refuses the enter `Malformed` before
anything is taken. That a serving enter carries a loop at all is admin's to judge, as it
judges `wires`. The route grammar's loop name (`config::loop_name_admitted`) and its
bound are this module's own, so a route never names a loop no install can lay. **From
the loop seam's version 7, `loops` replaces `wires`** (`weaver-coordinator-Spec` section
2.5), one launcher per laid loop.

**`replay` of a replay alone rides a diagnostic enter**, and is absent on the wire where
there is none: `{"source":{"session","run","through"},"turns","bytes","sha256"}`, what
the enter says of the stream its memfd carries (`weaver-admin-coordinator-contract`
section 3). **One that plays on rides a serving enter** and has the member `go_on`:
`{"change":{"at","what","from_sha256"},"state":{"bytes","lines","sequence"}}`, a
`from_sha256` that is `null` spelled so and never left out.
`well_formed` refuses either under the other's binding, and a playing on that names no
`restore` or lands a changes file.

**`ReplayGoOn::read` judges the ask's `go_on`**: every member of section 8.21.1 of the
operator contract and no other, `state` absent where a fork's tables come from the
member's own file, which a load refuses, `tools` the word `off`, `what` the word
`message`, `at`
the turn after the cut, the digests of their spelling, and the state's size below the
ask's. A word that is not built is refused by its name. **`read_state_stream` judges the
state's stream**: an opener under the source's own session that names a rule for state,
then lines of the tee under that session, then one seal. The source's lines come last
and in their order, none past the cut, and the last is the `turn.closed` of the cut's
turn. Lines of an earlier run may stand before them. Its faults too name no value. It
answers the stream's size, the count of its lines and the last one's number.
**`stream_session` answers the session that a stream's own opener names**, by which a
run that plays on, which enters under the source's, judges the first stream.

**The module `replay_stream` holds the one judgment of that stream**
(`read_replay_stream`), which admin makes before it takes a lock and the coordinator
loop makes again over the bytes that reached it. It is a function of the bytes, the new
session and the source, and it opens nothing: no value in the stream becomes a path, an
account or an argument. It refuses bytes that are not UTF-8, and names the line of the
first other fault, with the column and the kind of it where the line did not read, and
**no value of the stream**, since its reason reaches logs and a page while the stream
holds what a person wrote: a stream that is not an opener, events and one seal, each a
line of its own, a key spelled twice, or a member no line has; an opener whose election
does not name every member of `REPLAY_ELECTION`; a line under another session; an event
of another run but a `message.system` of no turn; a turn not spelled `t-N`; a turn past
the cut; a `model.measurement` with no `model` or a `model.output` with no `capacity`;
and a stream without a `model.request` in the cut's own turn. It answers the events,
each value as the raw JSON that crossed, the number of turns that hold a
`model.request`, and the models and sizes of the context the lines name, which admin
holds to the declaration. **It does not judge whether the record can be replayed**,
which is `diagnostic-replay-loop`'s input identity.

**`schema` rides the enter as of 2026-12-11**, on the operator's rulings of that day that
the agent owns its schema and nothing on the agent's side changes it: the laid schema
file's `sha256` and byte count as admin read and judged them, and the declaration's
`version` and `origin` (section 2.1), which the `load` event names (`weaver-trace-Spec`
section 3). The file's bytes cross apart, in a sealed memfd after the sink, the state
channel's end and a state-form install's entries memfd and before the act records'
memfd (`weaver-admin-coordinator-contract` section 3), since the file may hold more than the
envelope does. It is present at every enter whose declaration names a schema and whose
member stands, and absent, never null, otherwise. A serving or `Seeding` enter whose
member stands always carries it, since admin refuses either before the enter where the
declaration names no schema (`weaver-admin-Spec` section 4). An unknown member of it
refuses.

**`EnterBinding` is the kind resolved, and a directive disagreeing with its
kind is unrepresentable rather than refused.** The config holds the kind as
the operator may state it, an option whose absence means serving, and the
payload holds it as admin resolved it, so the resolution point is visible in
the types: what crosses the seam has already been decided. The gate
instruction rides inside the serving case, which answers the question
`weaver-admin-coordinator-contract` section 8 left to this round: no refusal
catches a directive whose members disagree with its kind, because the shape
leaves no such directive to construct. A diagnostic enter has no field for
the instruction and a serving enter cannot omit it, so the wrong pairing is
a struct that does not exist, on the same ground as the one-case outcome of
`weaver-coordinator-Spec` section 3. The grouping is representation rather than
a term of its own, per the standing rule that the draws name the definitions
and not the grouping, and the vocabulary node stays `binding-kind` alone.
**`Seeding` carries the prompt's text**, on the operator's ruling of 2026-12-02: the one
enter that carries a prompt, which only admin's `install-state` verb sends
(`weaver-admin-coordinator-contract` section 3). It is never a kind a declaration states:
`binding-kind` takes `serving` or `diagnostic`, and `seeding` there refuses `BadValue`.
Its text is the bytes `install-state` judged: UTF-8 with no control character (Unicode
category Cc) but tab, line feed and carriage return, and at most 32768 bytes in its
escaped length, the bytes of its JSON string form with the quotes excluded
(`weaver-admin-operator-contract` section 8.12, #743). This crate holds the rule once,
as `prompt_admits`, `prompt_escaped_length` and `PROMPT_ESCAPED_BOUND`, for admin and
the coordinator loop alike. The bound keeps the enter that carries the prompt within one
envelope, `MAX_ENVELOPE_BYTES`, beside the enter's other members. The coordinator loop
refuses an enter whose text is empty, holds a refused character, or is past that bound
before it authors anything.

```graph
node: types-enter-binding-disagreement-unrepresentable
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-types
to: types-enter-binding-disagreement-unrepresentable
```

**`AgentRunning` replaces `PriorUnitUnreaped`**, on the operator's ruling of 2026-10-03
on #50 that the agent leaves systemd. `PriorUnitUnreaped` named a failed unit whose name
the manager still held, and with no unit there is no name to hold. What a second `load`
meets instead is the run lock of `weaver-admin-Spec` section 3, held by the run's
processes and released by the kernel when the last of them is gone, so the refusal says
one thing and no more: a run of this agent holds the lock now, or the agent's cgroup
still holds an ended run's leftovers (`weaver-admin-Spec` section 6.1, A3, #111), and the
load touched nothing, a load never ending an existing run or killing what one left. It does not say the run is serving,
healthy or ever entered, which `show` answers through the observation exchange, and
ending it is `unload`'s, which the caller issues. A run that died leaves no lock behind,
so no case for a dead one is needed and none is kept. Its leftovers, where any outlived
it in the agent's cgroup, are this same case's second fact, widened rather than a
variant of their own, since the caller's recourse is the same `unload`.

**`State` carries the run's constituents where admin found any**, per
toddwbucy/WeaverWeb#15: every pid holding the run lock's description, the worker and the
state member, which `show` adds from the holder scan the escalation already runs, so a
caller can check each sits in its own containment. It is admin's fact and never the
coordinator loop's, absent from the observation the coordinator loop answers and
wherever no run holds the lock, and empty is absent on the wire.

**`State` carries `replay` while a replay from a page stands**
(`weaver-admin-operator-contract` section 8.21): the source, the turns to feed, the
turns fed whole, and the outcome, `null` until there is one. It is the coordinator
loop's fact, there from before `Ready` on, and absent from every other observation.

**`State` carries `changes` where the state member said how far behind the drive is**
(`weaver-admin-coordinator-contract` section 3): `ChangesWaiting` of `bytes`, `count`,
and the optional `oldest_ms` and `stopped`. It is the coordinator loop's fact, asked
between turns alone, and each absent member is absent on the wire.

**`InTransition` is an answer, not a state**, on the same ruling: `show` answers it
where another invocation holds the agent's invocation lock, a load or an unload in
flight, the coordinator loop answers it to `Observe` while a leave is pending, so `show`
prints it too where the leave's caller was killed, and `show` prints it where the run
lock is held and no worker answers, or where the lock is free and the agent's cgroup still
holds an ended run's processes, `Unloaded` meaning nothing resident and printed only once
the run lock is free and that cgroup holds nothing, per `weaver-admin-Spec` sections 3
and 6.1. It claims no `AgentState`, apex section 6's
four states being the coordinator loop's to know and the coordinator loop being busy
with that very invocation, so the caller polls again. The coordinator loop also answers
`InTransition` to `Observe` during pending Diagnostic setup or while a refused partial
Diagnostic run is retained for rollback (the coordinator loop's Spec 6.1.1
DIAGNOSTIC-SETUP-ROLLBACK). A before-load refusal retaining no run still answers `State`
with `Unloaded`. These are uses of the existing answer, with no new state, enum case or
wire member. **It may name the run's constituents** (on the
Planner's ruling of 2026-10-12, B3): `InTransition { constituents }`, the field optional
and left off the wire where empty, so the empty answer is the unit answer's bytes. Admin
fills it from the run lock's holders where `show` prints it on its rungs (i) and (iii), a
run never entered or one ending (`weaver-admin-Spec` section 3, the ladder). **Since #111
`InTransition.constituents`'s meaning widens**, and `State.constituents` keeps its rule
above, absent wherever no run holds the lock: `InTransition.constituents` also names the
processes of an ended run that still stand in the agent's cgroup, filled where `show` prints it on rung (iv) with the run lock free
(`weaver-admin-Spec` section 6.1, A3). It names pids the caller ends with `unload`, as
before, and its shape is unchanged, so no new variant is needed. The coordinator loop
sends it empty, as does `show`'s rung (0), the holder there being another invocation.

**Four more cases join it on the same ruling, each one fact.** `InvocationInFlight` says
another invocation holds this agent's invocation lock, so this one touched nothing, per
`weaver-admin-Spec` section 3. `LockHolderUnknown` says the run lock was held and no
process of the agent's scope holds it, so something outside the agent does and no signal
was sent. `WorkerWouldNotExit` says a constituent of the run still held the run lock
after the unload's escalation, or a process of the agent's cgroup outlived the run end's
kill bound (`weaver-admin-Spec` section 6.1, #111), so the agent was not reported
unloaded. `Unanswered` says a stop's or an observation's answer did not arrive within
its bound, at `stop`, at `show`, or at a `load` meeting a silent run, which never ends
it, per `weaver-admin-Spec` section 3, so the run was left as it stands and the
invocation lock released. None claims more than its fact, and each tells the caller to
read the agent's state with the next `show`.

**`FaultReport` is two members, and the custody rule of apex section 5.2 is
the whole argument for the split.** The `case` is what the coordinator loop itself
consumes: the judgment of what a fault means for the turn and the residency is
the coordinator loop's to make, so the fact it judges is typed, exhaustive, and closed.
The `account` is the reporting organ's own rendering of what happened, opaque
here by construction: a raw value crosses verbatim and splices verbatim, so
the floor carries no organ's descriptive vocabulary and a later organ's richer
account grows no shared type. This is the standing exception of apex section
5.2 corrected in the act that corrects it, the fault path now running the same
direction as the generation measurement.

**The case set is the three charters' closed enumeration and no case is this
document's.** Three from `weaver-spu-PRD` section 13.10, three from
`weaver-gate-PRD` section 13.4, five from `weaver-coordinator-PRD` section 5,
which closed the corpus-wide set across all three organs for the seams that
exist. A twelfth case is a charter act before it is a code change, and the
charter has widened twice under that rule rather than the enum widening
first: the code act that typed these found the coordinator loop one short of its own
crate's standing practice, the assembly fault, and the act answering
issue #369 found it one short again, the seated prefix the record cannot account
for, which is the further-case rule exercised in the acts that stated it
rather than a rule waiting for its first test. And the
coordinator loop's own five ride the same shape although they cross no socket, because
the same shape serves the wire and the `fault` event's payload and electing it
twice would be two shapes for one fact.

**The reporting organ names its own case, and the coordinator loop classifies
nothing.** The report arrives whole, per the contracts' wording that an
emission carries a `fault-report` naming a case of its charter's enumeration,
so a case exists before any `fault` event is authored and no raw account ever
reaches the record wrapped without one. A report the coordinator loop would have to
diagnose before it could file it would put the judgment on the wrong side of
the seam, the organ being the party that knows.

**No member names the raiser and no member names the turn.** Which subsystem
raised a fault is the trace envelope's field, per `weaver-trace-PRD` section
3.2, and which turn it belongs to travels as the seam's context per apex
section 5.2, so a member for either would be one fact in two places. The
payload carries the what and never the where.

**All three enums are exhaustive, and the absence of `#[non_exhaustive]` is the
loudness this section claims.** The attribute would force every out-of-crate
consumer to carry a wildcard arm, and a case added later would land in that
wildcard silently, which is the opposite of the property the naming ruling bought.
Exhaustive, a new case breaks every consumer's match at compile time, in the same
act that edits the floor, and every contract's drawn subset is re-read by a human
because the compiler made them look.

```graph
node: types-wire-enums-exhaustive
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-types
to: types-wire-enums-exhaustive

edge: grounds
from: types-wire-enums-exhaustive
to: axiom-contract-is-a-complete-interface
```

An earlier draft of this Spec carried the
attribute beside this same argument, which the review seat caught as the
contradiction it was.

**One directive type for loop 0, carrying every case that crosses any of its four
seams, and each contract's vocabulary clause names the subset that crosses its
own:** enter, leave, join, save point, stop and observation at coordination, admit
and release at residency, raise, quiesce and lower at the gate, and the verbs at the
operator surface. The answer and the refusal follow the same rule.

**Every directive receives exactly one answer, and the mapping from directive to
answering case is stated because the operator contract requires that and a builder would
otherwise invent it.** The case is determined per directive, and for `Stop` by what it
interrupted. `Enter` answers `Ready`, `Leave` and `JoinLeave` answer `Left`,
`SavePoint` and `SavePointVerb` answer `SavePointTaken`, `Stop` answers `TurnAborted`
or `AtRest`, `Admit` answers `Admitted`, `Release` answers `Released`, `Raise` answers
`GateReady`, `Quiesce` answers `GateQuiesced`, `Lower` answers `GateStopped`, `Validate`
answers `Validated`, `Restore` answers `RestoreNamed`, `Load`, `Unload` and
`ForceUnload` answer `State`, and `Observe` and `Show` each answer `State` or
`InTransition`, `Observe`'s `State` carrying the load's facts beside the state where a
run stands. `Fork` answers `Forking` and `EndFork` `ForkEnded`. All but three have a
single answering case. `Stop` has two,
`TurnAborted` or `AtRest`, selected by whether a turn was in flight, and both are clean
closes rather than a refusal, per `weaver-admin-coordinator-contract` section 3; `Show` has
two, `InTransition` where another invocation holds the invocation lock, per
`weaver-admin-Spec` section 3; and `Observe` has two, `InTransition` while a leave is
pending, during pending Diagnostic setup, or while a refused partial Diagnostic run
is retained for rollback, per `weaver-coordinator-Spec` sections 6 and 6.1.1. Of the answers no directive maps, `install-loop` answers
`LoopInstalled`, `read-loop` `LoopLaid` where the loop asked for is laid, `NoLoop`
where it is not, or `LoopsListed` where the list is asked, `remove-loop` `LoopRemoved`
or `NoLoop`, `gate-request` `GateRequest`,
`gate-adopt` `GateAdopted`, `install-state` `PromptSeeded`, `StateSeeded` or
`StateInstalled`, and its
alias `seed` the same, `lay-schema` `SchemaLaid`, `read-prompt` `PromptHeld`,
`NoPrompt`, `PromptUnkept` or `PromptUnknown`, `list-save-points` `SavePoints`,
`keep-save-points` `SavePointsKept` or `SavePointNotHere`, and
`check-model` `ModelChecked`, per `weaver-admin-Spec` section 4. A before-load refusal
retaining no run keeps `State` with `Unloaded`. Any directive may answer a
`LifecycleRefusal` instead, which is the second half of what one answer per request
means. `Validated` exists because validation reports an outcome without transitioning
anything, per `weaver-admin-PRD` section 4.3, and answering it with a state would report
a transition that did not happen. **It carries `tool_text`**, section 2.2's text of the
tools the declaration elects, on the operator's ruling of 2026-12-25. The member is
absent from the wire where no tool is granted, so that answer is `{"kind":"validated"}`.

**A receiving party matches its own cases and refuses the rest as `OutOfOrder`,
which is a real obligation rather than a formality.** The gate receiving an
`Admit` is not a case the gate implements, and the contracts already rule that a
directive out of order for the channel's state is refused and not queued. The enum
being wide is what makes that refusal expressible in the type the seam already
carries, and the per-seam test of section 5 is what confirms each party wrote the
refusing arms rather than a wildcard.

**`OrganRefused` boxes an inner refusal because the aggregate carries it
unchanged.** `weaver-admin-coordinator-contract` section 6 requires a refusing organ's
reason to reach admin without translation, so the coordinator loop wraps rather than
re-encodes, and the box is what keeps the enum's size from being set by its
deepest case. **It names a `RefusingOrgan` rather than an `Opener`**, because
only the SPU and the gate refuse inside a fan-out: admin does not refuse to
itself and the coordinator loop returns the aggregate rather than appearing inside it,
so reusing the four-case `Opener` would let a well-typed aggregate claim that admin
refused as an organ.

**The refusal cases are drawn from the merged contracts and the set is closed at
this crate.** Whether the SPU's admit cases needed a type of their own was the
cell `weaver-spu-PRD` section 10 held, and the naming ruling settled it as
extension: they are loop 0 refusals because they refuse loop 0's directives.

**`StateNotObservable` joined the set on 2026-08-06 and left it on 2026-09-04.** It
refused a question rather than an act, because the party that knows an agent's lifecycle
state is the coordinator loop and no exchange asked it, and it was minted as a marker
with a scheduled death, leaving exactly one thing to delete when the observation
exchange landed. The exchange landed with issue #435:
`weaver-admin-coordinator-contract` section 3 charters `Observe`, the coordinator loop
answers `State` from whichever position it holds with `LoadFacts` beside it where a run
stands, or `InTransition` while a leave or Diagnostic setup is pending or a refused
partial Diagnostic run is retained for rollback (the coordinator loop's Spec 6.1.1). A
before-load refusal retaining no run keeps `State` with `Unloaded`. `show` answers
rather than refuses. The case is deleted rather than kept, per the apex's rule that a
case nothing produces is a reserved slot.

**`LoadFacts` is what the observation carries beside the state, and it overlaps what the
`load` event names without being its shape**: the session and run, which the event
carries in its envelope rather than its payload, the declaration's digest as admin read
the file at the enter, the artifact, which the event does not carry, the readout, field,
and surprisal elections, the tee's election under the name `state_election`, where the
event spells it `tee`, the store the member stands on and whether its end arrived, and
the composing loop by binary and, where it is a file, path and digest. **It carries the
declared drain and wind-down bounds the run holds**, in seconds, as the enter carried them
(`EnterPayload.drain_bound`, `wind_down_bound`), each absent where the declaration is
silent and then absent from the wire, so a run that declared none answers byte-identical to
before (the Planner's ruling of 2026-10-12, B3): admin reads them at the observation before
every leave, and its deadline follows them (`weaver-admin-Spec` 3.0, the bounds). It lacks the
event's stack, lineage and reset, and neither carries a prompt digest, for the reason
the enter payload's clause above gives, so a consumer storing both stores two shapes,
and the rework of `show` (#52 and the load confirmation) is where a shared core is
weighed. `Composer` is this crate's spelling of the loop's identity because the record's
own is `weaver-trace`'s and the floor links downward only.

### 4.3 The encoding

**Loop 0's traffic is JSON, one envelope to one message, elected against the
charter's criterion.** `weaver-types-PRD` section 2.3 states the ground: this
traffic is low in volume, so compactness buys nothing measurable, and diagnostic
in audience, read from a capture when a load refuses unexpectedly.

**The instrument is review and the non-purchase is named rather than assumed.**
A perturbation wants a mutation that removes the property, and this crate holds
nothing to mutate: it defines the types and encodes nothing, the write and the
read belonging to the pair-creating crates per section 5, and no derive or
attribute here carries the encoder's identity. `serde_json` enters this crate's
source as a type, `RawValue` at three members, and never as a call. So there is
no one change here that leaves loop 0's traffic being something other than
JSON. What was taken in its place is the layout pin of
`envelope_layout_is_the_stated_shape`, which holds the envelope's octets exactly
as this subsection states them and goes red on any change to them, so the
election's consequence is watched while the election itself stays review's.
Whether that split should become two records is section 6's election.

```graph
node: types-loop0-encoding-json
kind: assertion
tag: review

edge: asserts
from: weaver-types
to: types-loop0-encoding-json
```

**The tagging follows the same mechanical test `weaver-traits-Spec` section 3
states, and the two floor Specs share it so they cannot drift.** A fieldless enum
is a plain renamed string. An enum whose every variant is struct-shaped or wraps
a struct is internally tagged. An enum with any variant wrapping a primitive, a
sequence, or another tagged enum is adjacently tagged, because internal tagging
cannot represent those shapes and fails at serialization rather than at compile
time. **The same arm takes an enum with a variant wrapping a struct that
carries a spliced member**, and this clause is the trio's code act finding a
failure the rule's rationale did not name: internal tagging buffers the
content on the read side and the buffer cannot represent pre-serialized JSON,
so the round trip fails at deserialization rather than at serialization,
measured in this workspace as an invalid-type error at the splice. A wire type
one party can write and the other cannot read is not a wire type, so the arm
extends to the read side's failures rather than the write side's alone.

```graph
node: types-tagging-test
kind: assertion
tag: perturbation

edge: asserts
from: weaver-types
to: types-tagging-test

edge: asserts
from: weaver-traits
to: types-tagging-test
```

Applied here: `Position`, `Opener`, `RefusingOrgan`, and `FaultCase` are
fieldless and serialize as plain renamed strings, the rename being
`snake_case` as everywhere in this vocabulary, so a case crosses as
`residency_degraded` and never as its Rust spelling. **The trio is internally
tagged**, which is why every case carrying a value in 4.2 takes a struct
variant, `Load { agent }`
rather than `Load(AgentName)`. **`Payload` is adjacently tagged**, `#[serde(tag =
"kind", content = "body")]`, because its variants wrap enums that carry a tag of
their own. **The token trio of section 4.4 divides under the same test**:
`TokenDirective` and `TokenRefusal` are internally tagged, their value-carrying
cases struct-shaped, `Finish` is fieldless and a plain renamed string, and
`TokenAnswer` is adjacently tagged under the spliced-member arm, two of its
cases wrapping the vocabulary's two `RawValue` carriers: `Generation`, whose
`request` and `measurement` are both spliced, and `FaultReport`, whose
`account` is. **`ToolOutcome` divides the same way and is internally tagged**,
every variant struct-shaped and none wrapping a primitive, a sequence, or a
tagged enum, so the second case holds. Its tag member is `outcome` rather than
the `kind` the trio carries, an election naming what the tag tells apart: the
body is one execution's outcome rather than a case of a loop's set.

**The envelope's layout is stated rather than left to a reader.** Nothing is
flattened. `exchange`, `position`, and `payload` are three members of one object,
and the adjacent tagging nests the payload's own tagged object under `body`, so
no two layers can contribute one key:

    {"exchange":{"opener":"admin","ordinal":7},
     "position":"open",
     "payload":{"kind":"directive","body":{"kind":"load","agent":"alpha"}}}

**Both halves of this election were verified against serde 1.x rather than
reasoned from memory, because an earlier draft got both wrong.** That draft
tagged `Payload` and the trio with the same `kind` name, which emits two `kind`
members into one object and fails to deserialize with a duplicate-field error,
and it used newtype variants, which fail at serialization for any case wrapping a
name or a sequence. The wire shape section 0 claims this Spec settles has to
round-trip, and the shape above does, including the sequence-carrying cases.

**This election does not reach the decode seam and must not be read as reaching
it.** Decode traffic is the hot path, its volume is per token rather than per run,
and its encoding is the token workflow's election with a measurement behind it.
Decode does not share this channel, per the decoder-cut ruling of 2026-08-02
recorded at `weaver-spu-PRD` section 10: it takes its own socket, owned by that
crate, so the head-of-line question this sentence once held open is closed.

**The envelope is length-free, because the socket type carries boundaries.**
`weaver-organ-channel` section 2 requires one write to be one read and rules that
the property comes from the socket type rather than from framing above it, leaving
the type to the Spec. The election is `SOCK_SEQPACKET`: it preserves message
boundaries and connection semantics together, where `SOCK_DGRAM` on a Unix socket
would preserve boundaries but invite the datagram reading that document explicitly
disclaims, and `SOCK_STREAM` would push a length prefix into every contract that
draws the channel, which is the layer violation that document exists to prevent.

**The election binds the crates that create the pairs, and it is owed to their
Specs.** This crate opens no socket. `weaver-admin-Spec` creates the coordination
pair and `weaver-coordinator-Spec` creates the residency and gate pairs, per their
charters, and each carries this election rather than re-deciding it. Naming the
landing sites here is what keeps a decision made in one Spec from reading as
settled everywhere while binding nothing.

**One write is one read only while the reader's buffer covers the message, so the
election arrives with an obligation.** A short read on `SOCK_SEQPACKET` truncates
silently and discards the remainder unless the receiver checks `MSG_TRUNC`. The
receiving crates therefore size their buffer against a **maximum envelope of 64
kibibytes** and treat a truncation flag as a channel fault rather than a message,
because a silently shortened directive is the failure mode the boundary property
was elected to prevent. The bound is generous against loop 0's traffic, whose
largest case is an enter payload of identifiers, and it is stated as a number so
that a builder sizing a buffer has one to use.

```graph
node: types-socket-seqpacket
kind: assertion
tag: review

edge: asserts
from: weaver-types
to: types-socket-seqpacket

edge: grounds
from: types-socket-seqpacket
to: axiom-floor-is-vocabulary-behavior-is-socket

node: types-envelope-bound-64k
kind: assertion
tag: review

edge: asserts
from: weaver-types
to: types-envelope-bound-64k

edge: grounds
from: types-envelope-bound-64k
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**A member whose absence and `null` are two values is read by `absent_or_null`**, the
floor's one deserializer for them (`weaver-trace-Spec` section 3): a reader names it on
an `Option<Option<T>>` member under `#[serde(default)]`, and absent reads `None`, `null`
reads `Some(None)` and a value reads `Some(Some(value))`. serde's plain `Option` reads
absent and `null` alike. `turn.started`'s `conversation` is the first such member:
absent on a turn written before the store's `turn` table stood, `null` where the channel
has no conversation set. The record's own types derive no `Deserialize`, so the
attribute stands on the reader's type, never on the record's.


### 4.4 The token trio

**This crate holds types rather than creating them.** What shape a type takes is
determined by the demand that construction puts on it, and the party under that
demand is the one that determines it. The decode contract's sections 2 and 5 are
that determination for the token trio, and this subsection is where the floor
holds the result. The charter said as much when it declared the trio: the cases
are the decode contract's enumeration, one owner and one drawer today.

**The trio is held here now because the demand exists now.** Section 9 of
`weaver-spu-Spec` requires the decode seam to answer a `token-refusal` and the
crate cannot write one, and apex section 3 steps 5 and 6 put the seam inside the
turn the program is built to complete, so no loop 1 avoids it however simple. An
earlier reading of this section deferred the shape along with the encoding. The
two come apart, and the deferral belongs to the encoding alone.

```rust
pub enum TokenDirective {
    Open { session: SessionId, messages: Vec<Message>, column_ask: bool },
    Reopen { session: SessionId, messages: Vec<Message>, column_ask: bool },
    AppendAndGenerate {
        turn: TurnKey,
        delta: Vec<Message>,
        sampling: Sampling,
        max_tokens: u64,
        draw: Draw,
        scale: Option<f32>,
    },
    ReFeed {
        turn: TurnKey,
        rendered: String,
        input_tokens: Vec<u32>,
        path: Vec<u32>,
        sampling: Sampling,
        draw: Option<Draw>,
        scale: Option<f32>,
    },
    Cancel { turn: TurnKey },
    Flush { keep: u64, scale: Option<f32> },
    Elide { from: u64, to: u64, scale: Option<f32> },
    /// The replay's alone, per `weaver-spu-adapter-scale-Spec-amendment` SCL-2.
    OpenScale { scale: f32 },
    CloseScale { scale: f32 },
}

/// The values a generation samples with, per `weaver-spu-Spec` section 8.
/// Every member is required (`deny_unknown_fields`, no `default`). The names
/// and types are the ones the request's `sampling` block renders.
pub struct Sampling {
    pub temperature: f32,
    pub top_k: u32,
    pub top_p: f32,
    pub repetition_penalty: f32,
    pub repetition_window: u32,
    pub seed: u64,
}

/// Which generation this is, as the loop's ask names it, per
/// `weaver-spu-Spec` section 8.5's second rule. Both members are required
/// (`deny_unknown_fields`, no `default`), and `tag` is present either way,
/// `null` or an integer, checked by hand, since a derive over an `Option`
/// takes a missing member as `None`.
pub struct Draw {
    pub tag: Option<u64>,
    pub round: u64,
}

pub enum TokenAnswer {
    Opened,
    Token { token: u32, piece: String },
    Field { position: u64, ranked: Vec<Candidate>, realized: u32 },
    Column { position: u64, layers: Vec<Vec<f32>> },
    Generated(Generation),
    ReFed(Generation),
    RefeedInterrupted {
        turn: TurnKey,
        consumed: u64,
        resident: u64,
        capacity: u64,
    },
    AtRest,
    Flushed {
        resident_before: u64,
        resident_after: u64,
        scale: Option<f32>,
    },
    Elided {
        resident_before: u64,
        resident_after: u64,
        scale: Option<f32>,
    },
    /// A context a generation made, sent before its stream. Closes nothing.
    Context(ContextOpened),
    /// `OpenScale` answered.
    ScaleOpened(ContextOpened),
    /// `CloseScale` answered.
    ScaleClosed { scale: f32 },
    Fault(FaultReport),
}

/// What a seam turned away, as the record carries it.
///
/// **The seam is named and the case is the seam's own.** A consumer
/// dispatches on the variant, which is what typing this here buys over a
/// reason field the trace would have to carry as prose.
pub enum RefusalRecord {
    Decode { asked: TokenAsk, refusal: TokenRefusal },
    Lifecycle {
        asked: LifecycleAsk,
        refusal: LifecycleRefusal,
        exchange: Option<ExchangeId>,
    },
    Classify { refusal: LabelRefusal },
    World { case: WorldRefusal, exchange: ExchangeId },
    Consult { name: String, asked: TokenAsk, refusal: TokenRefusal },
}

/// Why a line of the world's was refused before any turn opened.
#[serde(rename_all = "snake_case")]
pub enum WorldRefusal {
    Unreadable,
    LoadRefused,
    NoModel,
    NoLoop,
    PromptHole,
    More,
    ReportOtherRun,
    ReportUnknown,
    OtherRun,
    InFork,
}

/// Which ask a decode refusal answered, so the record says what was
/// refused and not only why.
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum TokenAsk {
    Open,
    AppendAndGenerate {
        sampling: Sampling,
        max_tokens: u64,
        draw: Draw,
        scale: Option<f32>,
    },
    ReFeed { scale: Option<f32> },
    Cancel,
    Flush { keep: u64, scale: Option<f32> },
    Elide { from: u64, to: u64, scale: Option<f32> },
    OpenScale { scale: f32 },
    CloseScale { scale: f32 },
}

/// Which lifecycle ask a refusal answered.
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum LifecycleAsk {
    PlanUpdate,
    Enter,
    Leave,
    Stop,
    Observe,
    Admit,
    Release,
    WorldRequest,
}

pub enum TokenRefusal {
    NotOpen,
    OutOfOrder,
    Overflow { resident: u64, requested: u64, capacity: u64 },
    MalformedDelta,
    UnremovableSpan { from: u64, to: u64, prefix: u64, resident: u64 },
    RefeedPermissionAbsent,
    ColumnPermissionAbsent,
    ColumnReadoutUnelected,
    ColumnUndeclared,
    SamplingOutOfRange { member: SamplingMember },
    /// An elected field's depth below the generation's `top_k`, or a `top_k`
    /// of zero, whose cutoff is the whole vocabulary (`weaver-spu-Spec`
    /// section 7.5). Both numbers ride, because the charter's floor names both.
    FieldBelowCutoff { depth: u32, top_k: u32 },
    /// A scale named where no adapter is resident, `0` included.
    ScaleWithoutAdapter,
    /// A scale that needs a context beyond the bound of two per session.
    ScaleCacheBound { scale: f32 },
    /// A context the engine could not make or re-fill, naming the stage.
    ScaleCacheFailed { scale: f32, stage: ScaleStage },
    /// A cut, a replay's re-feed or a `CloseScale` at a scale with no context.
    NoScaleContext { scale: f32 },
}

#[serde(rename_all = "snake_case")]
pub enum ScaleStage {
    Create,
    Attach,
    Prefix,
    Refill,
}

/// The carried member a `SamplingOutOfRange` names. `seed` has no arm,
/// because no seed is out of range.
#[serde(rename_all = "snake_case")]
pub enum SamplingMember {
    Temperature,
    TopK,
    TopP,
    RepetitionPenalty,
    RepetitionWindow,
    MaxTokens,
    Scale,
}
```

**`RefusalRecord` names the ask beside the refusal, and carries a value only
where the record holds it nowhere else.** A refusal alone says why a party
said no. What a diagnostic reader works backwards from is what was asked, so
the variant always says which directive was refused. **What the variant does
not do is reproduce the directive**, and the rule deciding that is one rule
rather than a judgment per case: **a value rides the ask when no other event
carries it, and is named and left alone when one does.**

Applied to the decode seam:

```
Open                  the messages are the identity prefix, and
                      message.system carries them since the prefix act
AppendAndGenerate     the delta is authored as the turn's message kinds
                      before the exchange, so a refused append still has
                      its content in the record. The sampling set, the
                      bound and the `draw` are carried: a refused
                      generation writes no request, so no event holds them
ReFeed                the rendered form and the sampling values are the
                      recorded generation's, which its request holds,
                      and the input identifiers and the path are its
                      measurement's, both inside the span the replay's
                      recall names
Cancel                the turn is the envelope's field on every event
Flush { keep }        carried: no event holds the cut a flush asked for
Elide { from, to }    carried: no event holds a span that was refused,
                      the elision event recording only removals that
                      happened
```

**Completing the named values would be duplication rather than fidelity**, one fact
in two places with no authority named, which this corpus files as a defect.
The record is not lossless about the ask and does not claim to be: it is
complete about the ask's identity and about the values that would otherwise
be lost.

**A consult's refusal is a variant of its own**, `Consult`, on the seam `consult`: it
names the further model beside the ask and the refusal, so a reader of the decoder's
refusals never takes one for the decoder's. Its `asked` follows the decode seam's rule.

**Classify carries no ask at all**, which is the same rule at its limit. Its
directive is the content, `classify.request` holds it under its own kind,
and nothing of the ask would otherwise be lost.

**`LifecycleAsk` follows the rule and has a gap the rule cannot close.** The
directive is named and the declaration is not reproduced, the load event
carrying the run's posture.

**An enter refused before its bracket is established has no run record**,
because the `load` event is what opens the run and a refusal reaching that
far has not authored one. There is no run to author the refusal into and no
later event that could carry it, whether or not a sink descriptor was taken
before the refusal fell. **The refusal reaches the operator's answer and
nothing else**, which is unchanged by this act and is the whole of what such
a refusal leaves behind. **That is a hole this act does not fill**, named
here so a reader does not take the lifecycle arm as covering it.

**`World` is a line of the world's that opened no turn**, on the operator's approval of
2026-12-29 of the gate table: it crossed the gate and so did its answer, and until then
the record held neither. It names the exchange and the case, and never the line's text,
which the reason sent back quotes in part. `unreadable` is a line that is neither a
request nor a report, a `role` among them. `load_refused`, `no_model` and `no_loop` are
the agent's state. `prompt_hole` stands beside the fault that names the hole. `more` is
the last that a run records (`weaver-coordinator-Spec` section 6.2).
`other_run` is a line whose `run` is not the run that would take it
(`weaver-gate-world-contract` section 2), and `in_fork` a line that came while a fork
was fed or stood shut (`weaver-coordinator-Spec` section 6.3). `report_other_run` and
`report_unknown` are the refused reports
(`weaver-coordinator-Spec` section 6.2, REPLY-ENDED). **`Lifecycle` carries `exchange`
where the refusal answered a line**, the unload's refusals of waiting lines, and leaves
it absent elsewhere.

**The three arms before it are the seams that produce typed refusals**, per the
inventory of 2026-08-22: the decode seam, the lifecycle seams which share
one vocabulary, and the classify seam. The gate's `RaiseRefusal` is absent
because it crosses no seam, reaching the coordinator loop as
`LifecycleRefusal::BindFailed`, which the lifecycle arm already carries.

**`Elide` names a half-open span and `Flush` names a length, which is the
difference between removing an interior and shortening a tail.** The bounds
are resident positions, `from` inclusive and `to` exclusive, and the pair
describes what leaves rather than what stays: the flush's `keep` says what
the session returns to, and a span says what the session loses. **They take
opposite rules at their edges**, per the decode contract as amended
2026-08-22: an over-large `keep` bounds, and a span describing no removable
region refuses, because a smaller true version of the first exists and of
the second does not.

**`Elided` carries the same pair `Flushed` carries** and for the same
reason: the SPU is the one authority on either count and the coordinator loop
authors the record's event from exactly them. Two answers of one shape are
two facts rather than one, so they take two cases rather than a shared case
with a discriminant, on this Spec's standing rule that a name earns its own
variant where a reader would otherwise infer which operation ran.

**The span is state.** These positions index the resident sequence the SPU
holds, never the trace, and no directive on this seam removes anything from
a record.

**A generation's sampling values ride its directive**, per `weaver-spu-Spec` section 8
on the operator's ruling of 2026-11-11: `sampling` and `max_tokens` on
`AppendAndGenerate`, and the recorded generation's `sampling` on `ReFeed`. **So does
its key**, on the operator's ruling of 2026-12-09 that the seed is keyed to the loop's
ask: `draw` on `AppendAndGenerate` carries the decode ask's `tag`, `null` for loop 0's
wind-down, and the generation's `round` within that decode, zero-based, which the
coordinator loop sets from the ask it serves and the tool rounds it drives. `draw` on
`ReFeed` is the recorded block's `tag` and `round` where the block names `seed_rule` 2,
and absent where it names none, so the SPU derives that generation under the first rule
(`weaver-spu-Spec` section 8.5). An `AppendAndGenerate` with no `draw`, or a `draw`
missing a member, `tag` included, does not decode, as any directive missing a required
member does not. They arrive typed, so the declaration's `f64` is converted once, in
the coordinator loop's reader at load, under section 2's checks. A value outside its
range is `SamplingOutOfRange` naming the member, a `top_k` an elected field cannot
report past is `FieldBelowCutoff` with both numbers, and a delta this seam cannot serve
is `MalformedDelta` as before. An earlier act moved an untyped tunable map off this
directive to the declaration, because the engine built its sampler once at session
open. Both engines build it per generation now.

**The adapter's scale rides every directive that reaches a context**, on the operator's
approval of 2026-12-15 (`weaver-spu-adapter-scale-Spec-amendment`, SCL-2).
`AppendAndGenerate`, `ReFeed`, `Flush` and `Elide` carry `scale`, and so does
`MeasureDelta` (`state-management/weaver-types-Spec-amendment.md`), present always:
`null`, or a finite f32 at least 0. A directive missing it does not decode: the member
is spelled through `scale_member`, which a derive takes as required, where a derive
over a bare `Option` would take a missing member as `None`. `null` means the declared scale where an adapter is resident, and base-only
where none is. On `AppendAndGenerate` it is the decode ask's argument unchanged
(`weaver-coordinator-loop-contract` section 2.2), and on `ReFeed` the number the recorded
generation names, or `null` where the record's `adapter` is `null`. `OpenScale` and
`CloseScale` carry a number other than the declared scale, and only the replay sends
them: `OpenScale` answers the context's opening, and `CloseScale` answers the scale
closed. `TokenAsk` echoes `scale` on each directive that carries it, so a refusal's
record names the scale asked. A record written before the amendment holds no echo, and
it reads as `null`.

**Every answer names the scale it ran at.** `Generation`, `Flushed`, `Elided` and
`DeltaMeasured` carry `scale`, the resolved number, or `null` for a base-only load. The
four scale refusals carry the scale they refused. Any other refusal carries none of its
own: its record's `TokenAsk` echo holds the directive's scale, which the coordinator
loop resolves to the declared number where it is `null`. The coordinator loop authors
the `flush` and `elision` events from the answer's number, not from the loop's argument
(`weaver-trace-Spec` section 3). **A new context's opening crosses as `Context`**, an
intermediate the SPU sends before the generation's stream, so it precedes that
generation's answer or its refusal and closes nothing. Its body, `ContextOpened`, holds
`scale`, `prefix`, the identity prefix's token identifiers, and `placement`, the capture
window's records. `OpenScale` answers `ScaleOpened` with the same body, and
`CloseScale` answers `ScaleClosed` naming the scale. The coordinator loop adds the
adapter's identity from the Open answer when it writes `model.context`.
**Scales compare as f32 values**: two numbers that narrow to the same f32 name one
scale, `0.0` and `-0.0` compare equal, and every writer writes the scale `0` as `0`.

**A scale the SPU refuses is typed.** A number below 0, or one that is not finite on the
SPU's read, is `SamplingOutOfRange` naming `Scale`, so the record names the value
refused. JSON spells no infinity and no NaN, and `serde_json` writes a non-finite f32
as `null`, which here means the declared scale, so every writer, the relay, the
coordinator loop and the replay, refuses a non-finite scale before it serializes one and
never sends it as `null`. The four new refusals are the decode contract's section 5:
`ScaleWithoutAdapter`, a number with no adapter resident, `0` included.
`ScaleCacheBound`, a scale that needs a context beyond the bound. `ScaleCacheFailed`, a
context the engine could not make, attach, fill with the identity prefix or re-fill,
naming the stage. `NoScaleContext`, a flush, an elision, a replay's re-feed or a
`CloseScale` at a scale with no context.

**`Message` is `weaver-traits`' and is drawn rather than restated.** The decode
contract's canonical messages are that type, shaped at `weaver-traits-Spec`
section 3 as a role and its content blocks, and this crate already links that
one as its floor-link. An earlier wording of this subsection named a
`CanonicalMessage` that exists nowhere, which is the naming slip a first reading
of the contract's prose invites: the contract describes the messages as
canonical and does not rename the type.

**`Generation` shapes what the coordinator loop reads and splices what it forwards.**
The decode contract's section 2 determines the answer as the generation and its
measurement, the measurement being the token identifiers, the per-token signals,
the timings, the block partition, and the residual reductions where the
residency was admitted with readout elected. The template identity is the
request's member and not the measurement's, per the ruling of 2026-08-17
on #129, and this sentence restates the contract's enumeration rather than
owning it, so it moves when the contract moved.

```rust
pub struct Generation {
    pub emission: String,
    pub finish: Finish,
    pub content: Vec<weaver_traits::ContentBlock>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unrecovered: Vec<UnrecoveredCall>,
    pub request: Box<serde_json::value::RawValue>,
    pub measurement: Box<serde_json::value::RawValue>,
    pub resident: u64,
    pub capacity: u64,
    pub scale: Option<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invalid_utf8: Vec<InvalidUtf8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difference: Option<DifferenceText>,
}

/// On a re-feed's answer alone, and only where a token differs.
pub struct DifferenceText {
    pub recorded: Option<String>,
    pub recomputed: Option<String>,
}

pub struct InvalidUtf8 {
    pub at: u64,
    pub bytes: String,
}

pub struct UnrecoveredCall {
    pub fragment: String,
    pub reason: UnrecoveredReason,
    pub grammar: CallGrammar,
}

#[serde(tag = "case", rename_all = "snake_case")]
pub enum UnrecoveredReason {
    Unclosed,
    Unparsed { detail: String },
}

pub struct CallGrammar {
    pub family: String,
    pub open: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub close: Option<String>,
}

pub struct Candidate {
    pub token: u32,
    pub probability: f32,
}

pub enum Finish {
    Completed,
    Stopped,
    Length,
}
```

**The split is between what the coordinator loop consumes and what it carries through,
and `weaver-trace` states the rule it follows:** what is shaped in a crate is what no
other crate defines. The emission, the content, the unrecovered calls, and the
finish are consumed here: the emission is the verbatim the record holds, the
content is the canonical parse the working structure takes as the assistant's
message and the coordinator loop dispatches from, the unrecovered calls are what the
coordinator loop's turn call authors the record's event from and hands its loop, and the
finish closes the turn, so all four are shaped. `invalid_utf8`, the emission's
mark per `weaver-spu-Spec` section 6 (#493), is shaped beside the counts on their
ground: a plain list the coordinator loop holds typed and carries into the output event
unread, so shaping it forces no transform. The measurement and the rendered prompt
are consumed by nothing on the way past and are two members rather than one: each
is forwarded whole into its own box, the measurement into the measurement
event and the rendered prompt into the request event's `rendered`, because one
spliced member per box is what keeps the splice a move and never a transform.
A rendered prompt inside the measurement would reach a box whose accepting
shape carries no such member, and the coordinator loop would have to open the splice to
remove it, which is the transform the splice exists to refuse. **Seven of its
satellites are `weaver-trace`'s** and one is `weaver-spu`'s, against a crate that
links one internal dependency, so shaping it here would restate seven types that
already exist with no named authority over either copy, which is the duplication
G5 files as a defect rather than resolves by picking.

**`content` is the canonical parse and it crosses beside the verbatim
emission**, from the tool workflow's opening act. It is the family module's
bridge from what the model spoke to the conversation's blocks, text as text and
every recovered call as a `ToolCall` block, in emission order. The decode
contract's section 4 has the coordinator loop author both the verbatim emission and the
canonical parse into the record, so both are members here rather than the
coordinator loop re-parsing what the family module already read, and family knowledge
stays in that module, which is what lets the coordinator loop dispatch a call it never
parsed for. **The element type is `weaver-traits`' `ContentBlock` and is drawn
rather than restated**, on the rule the `Message` clause above states and
against the one internal dependency this crate already links, so it is not a
ninth satellite. **A fragment that opened a call and could not be recovered
crosses as an `UnrecoveredCall` block in `content`, in emission order, and never
as `Text`**, on the operator's ruling of 2026-10-13 on #31, which retires the
election that it was the SPU's report on its operator channel alone and no member
here. A failed call arriving as prose would still be a failed call the turn reads
as success, which is why the block is its own variant, per `weaver-traits-Spec`
section 3, and a failed call arriving as nothing is the empty assistant turn #31
measured, which is why it now arrives at all.

**`unrecovered` is the parse's report on each such fragment, the content of the
`model.unrecovered_call` event**, one entry per unrecovered block in `content` and
in the same order, absent where the parse recovered every call it met, so a
generation that attempted none and one that recovered all read alike and a reader
never filters an empty list. The block is the conversation's view and the report is
the record's: `fragment` is the same bytes in both, the span as written from the
family's opening marker through its closing marker, or to the end of the emission
where none closed it, per `weaver-spu-Spec` section 5, so the two never disagree about
what the model wrote. `reason` is the scan kernel's closed set: `unclosed`, the
opening marker met and the one that closes it never, and `unparsed`, the family's own
recovery refusing the fragment, carrying the family's `detail`, the parser's error
as it rendered it. **The set is closed because a reader alerting on it keys on it**,
and the two cases are what tell a parse defect from a model defect: an `unclosed`
fragment is the model's emission broken at its frame, and an `unparsed` one names
what the family's grammar refused, which a reader checks against the fragment.
`grammar` names the family that judged it and the markers it scanned with, `close`
absent for a family whose calls run to the end of the emission, so the record holds
which grammar refused the fragment without a reader re-deriving it from the
artifact. `UnrecoveredReason` passes the shared test's second case, `Unclosed`
fieldless and `Unparsed` struct-shaped, so it is internally tagged on `case`, as
`TurnClose` is on `close`, and renders `{"case":"unclosed"}` and
`{"case":"unparsed","detail":...}`. The coordinator loop consumes the list, handing it
to its loop with the outcome, per `weaver-coordinator-Spec` section 6.1, and renders
each entry into the event's spliced payload, the `refusal` event's
precedent: this crate shapes it because the coordinator loop consumes it, and
`weaver-trace` splices it because that crate links no floor type, per
`weaver-trace-Spec` section 3.

**`request` is the model.request content whole, not the rendered prompt alone.**
The custody act of 2026-08-11 makes `model.request` a spliced payload the SPU
renders, so this member carries what that event carries, the turn's delta as
rendered with its template identity and the turn's effective sampling values,
per the ruling of 2026-08-12, rendered by the SPU because the template and the
sampler are the SPU's and assembling them in the coordinator loop would be the transform
the splice refuses. It was named `rendered` for one act, when only the prompt
crossed, and the name narrows to the truth the custody act settled.

**Spliced JSON and not octets, which is a distinction this crate enforced once
already.** `RawValue` carries pre-serialized JSON written in place, so the
measurement is a member of the answer's object rather than a string of bytes
inside it. What section 4.1 refused was double encoding, and splicing is what
avoids it, so that refusal is satisfied here rather than worked around.
`weaver-trace` took the same election for the same reason, its message and fault
payloads being spliced because a tag would wrap the bytes in an object of that
crate's making.

**The SPU renders and the coordinator loop authors, which is a ruling this restates
rather than a position this invents.** The fault-carrier ruling already has the SPU
handing over a `fault-report` and the coordinator loop authoring it as the `fault`
event, per the decode contract's section 2. The measurement travels that path to the
model events, so no crate holds a second copy of a shape `weaver-trace` owns and
the sole-writer rule is untouched: what the SPU produces is data, and the event
is still the coordinator loop's to author.

**The flush confirmation carries both resident counts**, because the SPU
is the one authority on either number and the coordinator loop authors the
record's `flush` event from exactly them: the count before the truncate
and the count after, the kept length as it held under the cut's bounds.
A confirmation without the counts would leave the event's payload to a
party that cannot know it, and under a bounded cut the counts are also
where the asking loop learns what its `keep` resolved to.

**The fullness rides every generation, added 2026-08-19 by issue #221's
arc.** `resident` is the token count of the context the generation ran in as it
closed, terminator included, one context for each scale
(`weaver-spu-adapter-scale-Spec-amendment`, SCL-3), and `capacity` is the ceiling the
load resolved, the
same two numbers the overflow refusal carries after the wall is hit,
carried here so the asking loop sees the pressure before it. Plain counts
with no judgment: when a flush is worth its cost is the loop's business,
per `weaver-state-PRD` section 2.

**Three cases, each one fact.** `Completed` is the family's stop
condition reached, the model's own end. `Stopped` is the generation
ended from outside the model's own signal: the operator's stop
directive, or the session's context capacity reached mid-generation, the
resident-length limit named here explicitly as the non-turn limit so the
two ceilings cannot be read as one. `Length` is the generation's token
bound and that bound alone, the `max_tokens` the generation carried and
its request records, whose default is the session's ceiling
(`max-tokens-per-turn`), added 2026-08-19 by issue #218's evidence: the
cap had exited as `Completed`, so a reader of the record could not
distinguish a finished answer from a cut one, which is an ambiguity in
the one artifact whose reason for existing is that it never lies.

**`Finish` is shaped here and `weaver-trace` shapes its own, with the coordinator loop
converting.** That is the arrangement `SessionId` and `SessionRef` already take,
per `weaver-trace-Spec` section 1, that crate linking no internal crate on purpose
and the coordinator loop converting at one call site. Two names for one fact with a
named conversion point is the corpus's existing answer for a floor type the trace needs,
and a different answer here would be a second one.

**What the coordinator loop must check, because the type cannot.** A spliced member is
opaque to the compiler, so the measurement's conformance to what the trace's model
events accept is the coordinator loop's to enforce at the submit call, in the same place
the kind-to-payload pairing is already enforced by admission rather than by serde. The
election buys thinness in the floor and pays for it there, and naming where it is
paid is what keeps the payment from going missing.

**The five refusal cases are the contract's section 5 and this document adds
none.** The session is not open or residency is not confirmed for the ask. The
directive is out of order for the seam's state, a second generation or a
mid-flight flush above all. The session cannot take the next delta, and the
overflow carries the session's own account of itself because the operator's loop decides
what a full context means and cannot decide it without the numbers. The delta is
malformed for the family. The elision's span describes no removable region, and
the refusal carries the span beside the bounds it was judged against so the
loop learns which of the four edges it crossed. **`OutOfOrder` is the same word
loop 0's refusal carries and is not the same case**, because the states it is
judged against are the decode seam's, which is why the trio carries its own
rather than drawing loop 0's.

**The re-feed interruption is not a Generation.** RefeedInterrupted is a terminal
TokenAnswer under the same existing answer encoding as ReFed. Every member above is
required, with no omitted or default values. consumed counts recorded path tokens that
became resident, excluding the rendered input and terminator. It is less than the
nonempty supplied path length, and can be zero. resident includes the rendered input,
the appended prefix and the terminator. Checked consumed + 1 must not exceed resident,
and resident must not exceed capacity. The echoed turn must name the outstanding
ReFeed. The coordinator loop accepts this answer only after it has
requested that turn's cancellation, retains it until the following AtRest, and never
converts it to a completed-path measurement or certification. A completed ReFed followed
by AtRest is the other valid completion/cancel race. The floor carries no partial
emission or fabricated measurement in RefeedInterrupted.

DIAGNOSTIC_CANCEL_BOUND_MS is 60_000 milliseconds. The coordinator loop owns its
original absolute interval as specified in weaver-coordinator-Spec section 6.2. This is
an internal diagnostic cancellation bound, not an added Enter member or a change to
admin's Stop exchange deadline.

`CONTAINMENT_BOUND_MS` is `weaver-admin-Spec` section 6.1's containment bound in
milliseconds, defined in this crate once, so admin, the coordinator and the gate
wait the same bound.

**A cancel with nothing in flight answers `AtRest` rather than refusing**, per
the contract's section 2, an answer because it is not a failure of the ask.
**The fault report takes no answer at all, and its case is `Fault`**, per the
decode contract's second ruling of 2026-08-12: the report is the seam's one
SPU-originated emission, and the `Received` case an earlier shape of this trio
carried to close it as an exchange left with the receipt, a case nothing
constructs being the reserved slot apex section 7 forbids in data. The
report's own wire case arrived with `FaultReport`'s shape, the election
section 6 records as closed, and it is a case of the answer per the streaming
ruling's own logic, the traffic from the SPU to the coordinator loop being one enum,
with the prose fact the type cannot carry stated here: the case closes no exchange and
answers nothing, the trace entry being the acknowledgment, per the contract.

**The stream is a case of the answer and never a fourth type**, per the
contract's section 2 as of the streaming ruling of 2026-08-11. `Token` is the
intermediate: any number cross before the close, each carrying one drawn
identifier and its rendered piece, and none closes the exchange, which stays
`Generated`'s alone. The identifier is a bare `u32` because the wire's numbers
are, the backend's own token type staying on the SPU's side of the seam, and
the piece is the family's rendering of that one token, so a consumer
accumulating pieces holds the emission as it grows and a consumer ignoring
every intermediate reads the seam the batch way.

**The encoding stays deferred and the deferral is the encoding's alone.** The
hot-path measurement elects it, per section 4.3's boundary rule and
`weaver-spu-Spec` section 12, and the measurement is taken against real decode
traffic which the first demonstration produces. Until that traffic exists the
seam carries this trio as JSON, the same encoding loop 0 carries, and **that is a
provisional election with a stated trigger rather than an answer**: it is
reconsidered when the first demonstration produces traffic to measure, and a
build that has produced that traffic and not reconsidered has an open election
reading as a settled one. The decode socket carries octets at its boundary
already, so the election changes one function on each side and nothing above it.

**No record is added here.** The trio's nodes are the charter's, declared at
`weaver-types-PRD` section 2.3 with their `defines` edges, and the instrument
that buys the ordering is `weaver-spu-Spec` section 9's, which names the
assertion and the seam it is watched on. A node restated here would give the
mapper two sources for one record.

**The segment series, added 2026-08-20 per the decode contract's section 1
and issue #236.** A frame whose serialized form exceeds
[`MAX_ENVELOPE_BYTES`] crosses as a series: one preamble datagram spelling
`{"segments":N,"bytes":M}`, then exactly N datagrams of raw octet slices in
order, each within the envelope bound, whose concatenation is the M bytes
of the one serialized frame, parsed as though it had crossed whole. The
preamble is recognized by what it lacks, and the absence is a reserved
shape rather than a guess: every trio frame carries `kind`, so a frame
without one is either exactly the preamble - two members, both unsigned
integers, nothing else - or a channel fault, and a kindless frame that is
not the exact preamble refuses as undecodable rather than being read
around. The preamble validates before any slice is read: `bytes` must
exceed the envelope bound, or the sender had no series to send, and must
not exceed the total bound. `segments` must equal exactly the datagrams
the byte length requires at the envelope size, so a count inconsistent
with `bytes` - too many for the length, too few to carry it, or past the
hundred-twenty-eight the total bound admits - refuses before the first
slice, and the slices must total exactly `bytes`, a short, long, or
interrupted series a channel fault, never a partial message. The
total bound is eight mebibytes, `DECODE_MESSAGE_BOUND`, elected against the
close's growth: a four-thousand-token turn's close measures in the
hundreds of kibibytes, the bound covers a sixteenfold cap without
renegotiation. A frame within
the envelope crosses as it always did, so the series costs nothing where
it is not needed, and either end may send one, the closes being the only
frames that grow today.

### 4.5 The label trio

**The demand is the classify contract's**, sections 2 and 5, drawn 2026-08-19
with the classifier's charter, and this subsection holds the result the way
4.4 holds the token trio's: the party under the construction's demand
determines the shape and the floor holds it.

```rust
pub enum LabelDirective {
    Classify {
        turn: Option<TurnKey>,
        content: String,
    },
}

pub enum LabelAnswer {
    Ready,
    Scored {
        turn: Option<TurnKey>,
        labels: Vec<ScoredLabel>,
    },
    Fault(FaultReport),
}

pub struct ScoredLabel {
    pub label: String,
    pub score: f64,
}

pub enum LabelRefusal {
    NotAdmitted { reason: String },
    NotReady,
    Oversized { requested: u64, bound: u64 },
    MalformedContent,
}
```

**The cases are the contract's, spelled once.** `Classify` carries the content and the
turn identity as the floor's satellite type, optional because apex invariant 5.3 is
conditional on an existing turn: the loop that classifies between turns, composing its
re-entry before any turn opens, belongs to none and carries none, and a classify within
a turn carries the key. The classifier echoes the turn identity back on `Scored` exactly
as it arrived, absence included, and the equality is the decoded value's: the satellite
type compares by its string, the wire spelling being serde's, which is the level the
contract's echo is checked at. `Ready` is the readiness emission, `NotAdmitted` its
typed failure traveling in the enter aggregate, and `NotReady` refuses a directive that
arrived before either, per the contract's ordering. `Oversized` names the load's bound
the way the decode seam's overflow names the session's, both counts denominated in the
artifact's own tokens, the tokenizer's count of the content against the bound of this
load, the declaration's `max-tokens` or else the artifact's own, one unit stated once.
`MalformedContent` is a frame the process could decode as a directive and not serve.
`Fault` rides the answer set the way the token trio carries it, one `fault-report`
definition with a further carriage. Every label of the artifact's head crosses in
`Scored` with none elided and none beyond, per the contract's completeness guarantee, so
the vector is the head and its order is the head's own. A score is a finite JSON number,
one per label, `NaN` and either infinity excluded: the wire cannot carry what JSON
cannot spell, and a scorer producing one has faulted rather than answered.

**Tagged the way 4.4 tags, and JSON without a deferral.** `LabelDirective`
and `LabelRefusal` are internally tagged, their value-carrying cases plain
data. `LabelAnswer` is adjacently tagged with `kind` and `body`, because
`Fault` carries the floor's `fault-report` whose account is a spliced
member, unquoted pre-serialized JSON under the shared field rules: a
spliced member cannot ride an internally tagged enum, whose deserializer
buffers the content a splice must read raw, which is the same fact that
shaped `TokenAnswer`. The traffic is one ask and one whole answer per the
asking loop's election, low in volume and diagnostic in audience, the
loop 0 criterion rather than the decode seam's, so JSON is a settled
election against a stated criterion, not 4.4's provisional one: there is
no hot-path measurement to wait for, because there is no hot path.

**No record is added here.** The trio's nodes are the charter's, declared
at `weaver-types-PRD` section 2.3 with their `defines` edges, per the same
one-source rule the token trio states above.

### 4.6 The domain a start names

`weaver_types::domain` holds the SELinux domains that our programs start each other in,
and the one function that names one for a start (`weaver-admin-Spec` section 12.3).
**It is the one place where this crate reads or writes a file**, the kernel's two for the
calling thread, `/proc/thread-self/attr/current` and `exec`. Admin, the coordinator
loop and the gate each start programs and share no other crate, so the alternative is
three copies of one rule.

- `start_in(domain, program, start)` runs `start` with the name written, and clears it
  after, whether the start succeeded or not. A name that the kernel does not take starts
  nothing.
- `name_own_exec(domain, program)` names it for a program that becomes its child.

The instruments are the module's own tests, over a folder that stands for the kernel's.
One of them holds every name equal to a domain of `deploy/selinux/weaver.te` that some
parent may start.

### 4.7 The chat forms

`weaver_types::chat_forms` holds the list of the chat forms this agent was tested with
(`weaver-spu-Spec` section 5) and the fold that compares two spellings of one
architecture. The SPU reads it at the load and admin at `check-model`, and neither links
the other. A new form is one line of `CHAT_FORMS`.

- `served_form(kind, sha256)` answers the served line of that kind and sum, or none.
- `Tested::serves` is the one place that says which words of the list are served.
- The build stops on a sum that is no SHA-256 and on a sum listed twice under one kind.

## 5. What is enforced, and by which instrument

**Enforced by the compiler.**

- The crate's one internal dependency is `weaver-traits`, checked against the
  graph's single `floor-link` under gate H2.
- The three wire enums are exhaustive, so a case added to loop 0 breaks every
  consumer's match rather than landing in a wildcard.
- The config parse yields a fully typed value or a typed error and exposes no
  partial value, so a half-valid config is unrepresentable rather than merely
  refused.
- `deny_unknown_fields` makes an unrecognized config key a parse error rather than a
  silent discard, against the surface this crate declares as one type today.
- A directive disagreeing with its binding kind is unconstructable, the gate
  instruction riding inside `EnterBinding`'s serving case, per section 4.

**Enforced by a compile-fail test, because the property is an absence.**
`PeerIdentity` implements no `Deserialize`: a doctest attempting to deserialize
one fails to compile, and it starts passing the day someone adds the derive.

**Enforced by review rather than by a mechanism, and said so.** The carve-out
bound of charter section 2.2, that this crate holds one policy function and gains
no second, is not a compile property: a signature cannot prevent a sibling
function being added beside it. It is charter enforcement read at review, and an
earlier draft of this Spec listed it as a compiler pin, which is the overclaim the
apex's enforcement section exists to prevent.

**Enforced by the manifest.** No socket crate, no runtime, no I/O in the
dependency tree, checked as `weaver-traits-Spec` section 7 checks its own, by a
build-time assertion over the resolved external tree rather than by H2.

**The `[lifecycle]` bounds are enforced by a perturbation-verified test at the parse
and on the wire**, owed by the lifecycle act's code (section 2, `lifecycle`; the
bounds of `weaver-admin-Spec` section 3): a declaration with both bounds parses to
`Lifecycle` with each, one with a zero or a non-integer bound refuses `BadValue` naming
the key, and an `EnterPayload` built from a silent declaration serializes neither
`drain_bound` nor `wind_down_bound` while one built from a bounded declaration carries
both and round-trips. A declaration with `drain-bound` alone parses to `Lifecycle` with
`drain_bound` set and `wind_down_bound` absent, and its `EnterPayload` round-trips with
the one and without the other; `wind-down-bound` alone, the same the other way. Watched
to fail when the parse drops the table, so the enter carries no bound where one is
declared; when a zero bound is admitted; and, for each lone bound, when the parse or the
payload copies it into the other field or drops it, each field held independently.

**The tools' text is enforced by perturbation-verified tests** (section 2.2). For every
set of the three tools it is the granted schemas, one line each, in the registered
order, with no line feed after the last, and none is answered where no tool is granted.
The shell's is held byte for byte. At the widest numbers a declaration may name it is
ASCII with no control character but the line feed, and under 4096 bytes as a prompt
counts them. Each schema states its tool's own clock beside the turn's tool time, its
bounds and its answer bound, and names no other tool. `Validated` without a text is
`{"kind":"validated"}`. Watched to fail when the text ends in a line feed, when no tool
answers an empty text, when a number is a constant or another grant's, and when the
member is written as null.

**The turn-context election's tests at the parse, on the wire and at the published
declaration** (#423) go with the key in the code act that retires it (section 2), which
holds its `UnknownField` refusal by a perturbation-verified test as `[restore]`'s is.

**The schema file's and `[state-schema]`'s tests are the parse's**, in the code act that
lands section 2.1, each perturbation-verified. Template 1 parses whole, and the file
with no `[election]` parses to no election. Each bound parses at its limit and refuses
one past it: 32 tables, 32 columns, 32 queries, 65536 bytes and the statement's 8192.
Each name the store holds refuses, each the cutover engine's catalog creates,
`json_each`, `json_tree` and `file`, as do a name outside the identifier rule, a second use of
a name, a key naming no column, a key on a column not required, a list as the key, a
column type outside the four, an absent `required`, an unknown key in each
table, and bytes that are not UTF-8. In the declaration, `[state-election]` refuses
`UnknownField` naming it, a serving declaration without `[state-schema]` parses to no
schema and a diagnostic one carrying it refuses `BadValue`, and a digest of 63
characters, one in upper case, a `version` of zero, an empty `origin`, one of 256 bytes
and one carrying a control byte each refuse naming `state-schema.<member>`. Watched to fail when each
check is removed from the parse.

**A search index's tests are the parse's too**, in the code act that lands the `search`
member, each perturbation-verified: section 2.1's example parses whole, a `search`
stating no `tokenizer` parses to `unicode61`, and a file with no `search` parses as
before. Each of these refuses naming its place: an index name outside the identifier
rule, one the store holds for itself, `rank` or `rowid`, one that is a table's name or
another index's, a table or an index named as an index's shadow table, in either order
in the file, an index whose shadow name the store holds for itself, an empty `columns`,
an entry naming no column, a column that is not `text`, a column twice, `rank`, `rowid`
and the index's own name, a tokenizer other than `unicode61`, a key of two columns or of a `text`
column, one of the nine carrying a `search`, an unknown key, an absent `name`, and an
append naming a searched table. Watched to fail when each check is removed from the
parse. The rule's half of the last lands with the rule's parse.

**The tests of `access` and of the prepared writes are the parse's too**: each word is
read, a table that states none is `read`, and `adds` under an append, another word
refuses, a fixed table marked `open` or `adds` refuses, an append, a rule and each write
refuse on a table whose `access` does not take them, and each rule of `takes`, the three
filled columns, the names and the bound refuses naming its place. Watched to fail when
each check is removed from the parse.

**A rule's tests are the parse's too** (`state-management-spec-16` TF-RULE), in the code
act that lands the rule: 32 rules and 8 conditions parse and one past each refuses; each
refused kind, a kind outside `TRACE_KINDS`, a payload path on `turn.path` or `match`, a
dotted path on `message.system`, an `[election]` naming `carried`, a table of the nine,
an append's table, a key that is not one `integer` column, a missing `event_run`,
`event_sequence` or `origin`, a copy naming any of those or the key, a required column
left uncopied, a column copied twice, an empty path or segment, and an election with
`carried` past 8192 bytes each refuse naming its place. Watched to fail when each check is removed
from the parse.

**Which invariant each claim serves, and why most serve none.** Seven of the twenty
carry a `grounds` edge, five to `axiom-floor-is-vocabulary-behavior-is-socket` and two
to `axiom-contract-is-a-complete-interface`. The other three axioms take nothing from
this crate. The floor states no claim about a turn key, it is not an organ, and it is
not integrated: the fifth invariant binds what crosses between domains and the floor
crosses nothing, being linked rather than reached. **A crate can be drawn by every
domain and still be the subject of none of the invariants about domains**, which is the
floor's whole character stated from the graph's side. **The test applied is whether the
axiom is the reason the claim exists.** Remove the socket invariant and this crate has
no reason to elect a socket type, no reason to bound an envelope, and no reason to
withhold a deserializer from a credential, so those three ground in it. Remove it and
the config format is still TOML, the names are still kebab-case, and the parse is still
total, so those three ground in nothing. **Thirteen claims grounding in no invariant is
the expected result and not a gap**, per Document Format section 4: a floor crate is
mostly representation, and representation is what the invariants are not about.

The two edges to the contract invariant are the ones worth stating rather than leaving
to be read. The wire enums are exhaustive so that every case a contract can return
reaches a match loudly, which is that invariant's completeness enforced at the type
level rather than asserted in prose.

**Where the assertion records sit, and which of these this crate declares.**
The records are at the clauses that argue the claims, across sections 1 through
4, rather than gathered here, per Document Format section 6: this section sorts
by instrument and the arguments are elsewhere, so a block here would sit apart
from the prose that earns it. **A claim this section owes to another crate is
declared by that crate,** not here, because the assertion belongs where its test
lives and a node declared twice is the one-name-two-nodes defect the format
forbids for identifiers. Three of the bullets below are such owings and carry no
record in this document: the out-of-order refusal owed to each organ, the
boundary and truncation tests owed to the pair-creating crates, and the
accept-time refusal owed to the gate, which `weaver-gate-Spec` section 6 has
already discharged.

**Requiring a perturbation-verified test, with the owning crate named.**

- In this crate: the denial-precedence test of section 3, confirmed by watching
  the agent uid pass when denial stops preceding permission.
- In this crate: a missing required field refuses the parse, run separately for
  the residual-readout election, since it is the one a builder is most likely to
  make optional.
- In this crate: a misspelled key refuses, confirmed by watching a mistyped
  `tool-set` vanish when `deny_unknown_fields` is removed.
- In this crate: `tool-set` refuses a name it does not register, and a declaration
  carrying the retired `permission-mode` refuses as an unknown field (#29), each watched to fail when its
  check is dropped. The watch is the
  derive's removal while the surface is one type's, and it moves with the surface.
- In this crate: `tool-answer-bytes` parses absent, at both ends of its range and
  between, with `sh` alone and with either shell-con tool alone, and refuses one past
  either end, a negative number, a string and any value with no tool elected, each
  naming the key, at the serving parse as well. Each grant refuses the number out of
  range and refuses its absence. Each is watched to fail when its check is dropped.
- In this crate: `turn-tool-seconds` parses and refuses as `tool-answer-bytes` does, at
  its own range, at both parses. The enter's serving binding refuses the number out of
  range and refuses its absence. Each is watched to fail when its check is dropped.
- In this crate: the declaration `deploy/create-agent.sh` writes parses with every set
  of the registered tools, over a fixture that `deploy/test_plans.py` holds the script's
  written text to.
- In this crate: `check_identity_roles` refuses an identity message unless it is a
  `System` message carrying at least one `Text` block and every block carries
  text. **Four ways of seating nothing or seating the unwritable, and each is
  watched:**
    - a role the door does not write, naming `identity.<n>.role`, confirmed by
      watching all three refused roles pass when the role's check is
      removed - the state that produced the cross-precision
      deposit of 2026-08-25, a run whose prefix named the agent and whose
      record never said so
    - an empty content list, naming `identity.<n>.content`, confirmed by
      watching it pass when its check is removed
    - a block the licensing rule does not admit, naming
      `identity.<n>.content.<m>`, confirmed by watching a `tool_call` pass
      when the block loop is removed
    - a `Text` block carrying no text, naming
      `identity.<n>.content.<m>.text`, confirmed by watching it pass when
      that arm is removed

  The coordinator loop's identity door judges the same four rules where a prefix is
  written, and its own tests hold it there (section 5). An empty `identity` list stays
  lawful, that being an agent with no prefix.
- In this crate: the declaration carries no identity, per section 2 on the ruling of
  2026-10-06, and both earlier forms refuse `UnknownField` by name, the
  `[[spu-instruction.decoder.identity]]` table and the `identity-file` key, each
  confirmed by watching it parse when its name is registered again
- In this crate: the config's field names are kebab-case on disk and snake_case
  in Rust, per section 2, confirmed by watching `rename_all` dropped from
  `AgentConfig` and `deny_unknown_fields` refuse the operator's own spellings.
- In this crate and in `weaver-traits`, one claim with an edge from each: the
  tagging test of section 4.3 yields the shapes it states, confirmed by watching
  `LabelAnswer` tagged internally and the answer's members flatten out of the
  adjacent body the test reads them from, which the `Scored` arm meets before
  the fault arm reaches the splice at all.
- In each organ's crate: a directive case belonging to another seam is refused as
  `OutOfOrder` rather than acted on, confirmed per seam by watching a wildcard arm
  swallow it.
- In the pair-creating crates, with a socket dev-dependency that the
  no-socket-crate rule does not reach because a dev-dependency ships in no build:
  one envelope write is one envelope read at the elected socket type, and a
  message exceeding the buffer sets the truncation flag rather than arriving
  short, both confirmed by watching a message split or silently shorten when the
  type is changed to `SOCK_STREAM`.
- In the gate's crate: the accept-time refusal of section 3.
- In this crate: `Generation`'s `unrecovered` member, per section 4.4, renders no
  member where the report is empty and round-trips where it holds an entry, and an
  answer written before the member existed parses with it empty, confirmed by
  watching `"unrecovered":[]` appear when `skip_serializing_if` is removed and the
  older answer refused when `default` is. `UnrecoveredReason` renders
  `{"case":"unclosed"}` and `{"case":"unparsed","detail":...}`, confirmed by watching
  the tag dropped and serde's external tagging render the first as a bare string.

**The kebab-case bullet and the tagging bullet moved from `review` with this
act**, per Document Format section 5's rule of v0.22 that `review` means an
instrument was not bought and never that none exists. Both were cited from a
file under `tests/` while their tags said no instrument stood, which is that
rule's sighting, and what the act bought is the `Perturbation:` line each test
now carries: the tags were the clauses' error and the watches were owed rather
than run. **A third claim of that shape keeps `review` and its clause now names
the non-purchase**, `types-loop0-encoding-json`, which is Document Format
section 5's fourth disposition rather than a retag declined. **That answers the
sighting's first question and not its second**, per the same section: a clause
settles the tag and never the citation. Where the citation belongs and whether
the claim divides are both open and section 6 carries them together.

## 6. Open elections

- **`Generation`'s shape settled at section 4.4 and this bullet retires with it.**
  What the coordinator loop consumes is shaped in the floor, per that section, and the
  measurement splices because nothing
  consumes it on the way to the trace's model events. The seven satellites stay
  `weaver-trace`'s, neither restated nor drawn, and the floor's dependency set is
  unchanged. **What does not retire is the block partition's own question**,
  which party labels a block's spans. Splicing decides where that answer is
  owed rather than what it is: the renderer of a shape the trace accepts is the
  SPU, so the label is written there, and the question is answered before the
  first measurement crosses rather than carried as an open election. It is filed
  against `weaver-spu` rather than here, this crate no longer having a stake in
  it.
- **The config file's directory.** Operator provisioning, outside what this program
  governs, per section 2. The file's name within it is fixed there, `<agent>.toml`.
- **The TOML implementation.** The `toml` crate, confirmed maintained at the moment the
  manifest is written, per section 2.
- **The decode seam's encoding.** The token workflow's, with the hot-path
  measurement, per section 4.3, the channel question having closed with the
  decoder-cut ruling, decode on its own socket. **The trio's representation
  left this bullet when section 4.4 landed it,** the directive and the refusal
  being shaped there in full, and the one open part of the answer,
  `Generation`'s shape, carrying the bullet above. This bullet reads as the
  encoding alone, which is the separation section 4.4 argues and which an
  unnarrowed wording here contradicted.
- **A family's own frame for the tools' text.** Section 2.2's text is the schemas alone.
  A family's template may put its tools between marks, spell their JSON with other
  spacing and state how a call is written, and those words are the prompt writer's
  today. Whether admin prints them too is open: the family's words are the SPU's
  (`weaver-spu-Spec` section 5), which admin does not link, and a load whose coordinator
  loop sends the schemas would retire the question. What settles it is a live run's
  calls under a prompt with the frame written by hand.
- **`DeviceOrdinal` and `ArtifactRef`.** Satellites of section 2 with no
  cross-crate consequence beyond being well-formed: the first is an unsigned
  device number, so a negative one is a parse error rather than a check, and
  the second is what an operator writes to name an artifact, whose resolution
  is admin's and whose readability is the SPU's.
- **`FaultReport`'s shape is closed, 2026-08-17, and its case set widened by
  one the same day**, the code act finding the coordinator loop's charter one case short
  of its crate's standing practice. Elected at section 4.2
  against the closed case set of `weaver-spu-PRD` section 13.10,
  `weaver-gate-PRD` section 13.4, and `weaver-coordinator-PRD` section 5: a typed
  `case` the coordinator loop consumes and an organ-rendered `account` it splices,
  which is apex section 5.2's custody rule deciding the shape, the fault path
  thereby corrected from the standing exception that section named. One shape
  serves the wire and the `fault` event's payload, as this entry always
  required. **The same judgment decides the run bracket's payload question and
  is recorded here so it is not re-argued**: the load line's reconstruction
  fields are admin's account of a load it caused, so when they land they land
  as organ-rendered content the coordinator loop splices, no floor type growing for
  them. That act, and not this one, takes the two reopenings it needs by name,
  `weaver-trace-Spec`'s rule that a bracket kind carries no payload member and
  `weaver-trace-PRD` section 3.2's settlement, because a reopening lands only
  with the mechanism it records. It need not take a third: recording the
  measured hash of what ran is reading what the run produced, so
  `weaver-types-PRD` section 2.1's ruling that no mechanism authors run
  conditions stands untouched by that member. A config identity asserted at
  load is a different matter, the mechanism 2.1's ruling names, and whether
  the load line carries one is the mechanism act's judgment to make by
  reopening 2.1 by name or by declining the member, not this election's to
  foreclose either way.
- **`TurnFrame`'s shape is closed, 2026-08-12.** Elected at section 4.1 by
  argument rather than the deferred measurement, per the operator's ruling of
  this date: the gate validates nothing, so arbitrary octets reach the seam
  by construction, a splice would convert a refused turn into a channel
  fault, and the frame carries its octets base64-encoded in one member.
  Recorded as closed rather than deleted, this list naming what settled each
  entry.
- **The `tool-set` field's element shape.** Closed by #29: a list of names judged
  against the registered names of section 2, at the parse.
- **`SessionId`, `RunId`, `TurnKey`, `AgentName`, and `FieldName`.** Named in the
  signatures above and shaped in this crate, their representations being
  identifier choices with no cross-crate consequence.
- **`AgentState`, whose case set is not free.** Its Rust
  representation is this crate's, but it rides a `lifecycle-answer` out of
  admin's invocation, so what an operator can be told about an agent is exactly
  what these enumerate. The lifecycle's four states, per apex section 6, are the
  floor of that set, and whether it carries more is settled with the operator
  interface's own design rather than by a builder.
- **`EnterPayload`'s field list**, which follows what admin supplies in the enter
  directive, per `weaver-admin-coordinator-contract` sections 3 and 5, and moves when
  that contract does.
- **Whether `types-loop0-encoding-json` divides, and where its citation
  belongs.** Section 4.3 now names what was declined and what was taken in its
  place, which is Document Format section 5's fourth disposition and settles
  the tag: `review` is right and the clause says why. **That section grants no
  more than the tag**, a clause settling the tag and never the citation, so two
  questions stay open and they are halves of one. The first is representation:
  one node covers an election no mutation can remove and a layout
  `envelope_layout_is_the_stated_shape` watches byte for byte, which are two
  properties under one identifier. The second is placement:
  `crates/weaver-types/tests/wire.rs` carries the citation at its header while
  the clause above says that file watches the election's consequence rather
  than the election, so it sits at the unit holding what was taken in place of
  an instrument rather than at one holding the claim. **They answer together.**
  Divide the claim and the layout half takes the citation while the format half
  carries none, which is the honest shape of a claim no unit holds. Keep it one
  and the citation has nowhere to move to and is either deleted, leaving the
  claim uncited and invisible to every census reading because the tag is not
  `perturbation`, or kept with this paragraph as its reason. **This act read
  the instrument and declined to decide**, a split taken over the reading being
  as much a guess as a retag would have been.
