# weaver-traits - Spec

**Status:** MERGED. The first Spec of phase one's Spec pass, cut 2026-08-01 against the
merged charter. Code is written against it under the gates of Working Process section 6.

**Date filed:** 2026-08-01
**Document ID:** `weaver-traits-Spec`
**Parent:** `weaver-traits-PRD`
**Editorial:** Per the Working Rules.
**Landing PR:** #136

---

## 0. What this document is

Build instructions for `weaver-traits`: the module layout, the item signatures, the
dependency set, and the elections a builder would otherwise have to invent. It is
derived from `weaver-traits-PRD` and from every contract that draws this crate,
each drawing the message model: the trace, state, diagnostic and decode contracts.

Level discipline, stated once. The charter says what the crate holds and why. This
document says how it is represented, and it is the only kind of document in this
corpus permitted to name a Rust item. Where this document and the charter disagree
the charter yields nothing and this document is corrected.

**This document declares its crate's assertion records, less one edge stated
elsewhere,** per Document Format sections 3 and 4 as of the notation of
2026-08-03. The charter stays the source of this
crate's node and its three vocabulary definitions, and a Spec that restated them
would give the mapper two sources for one record, per Document Format section 1.
The exception is the tagging test this crate shares with `weaver-types`: one
claim is one node with an `asserts` edge per bound crate, the node lives at the
shared statement, and `weaver-types-Spec` section 4.3 declares both edges
including this crate's. Declaring it again here would be the duplicate that
format forbids, and dropping it silently would leave part of this crate's
assertion set with nothing recording where it went.

**What this Spec can settle is bounded by what is chartered, and the bound is not a
gap.** One of the two definitions is fully specifiable: the coordinator loop and the
trace pair demanded the message model from the start. The other stays named, placed, and
deliberately unshaped: `provider-trait` would carry a decode request, its response and
its error, and no crate implements or injects it. Specifying it would be the
anticipatory contract charter section 4 forbids, written in Rust rather than in prose.

## 1. The crate

**Layout.** One module per definition, re-exported at the root, so a consumer
writes `weaver_traits::Message` rather than tracking module paths that exist for
the author's convenience.

    src/lib.rs          module roots, re-exports and the compile pins of section 7
    src/message.rs      the message model, section 3
    src/provider.rs     the provider contract, section 6, deferred

**Edition and toolchain.** Edition 2024 on the workspace's pinned nightly, per the
workspace `rust-toolchain.toml`. This crate uses no nightly feature and would
compile on stable, which is worth keeping true: the floor is the one crate every
other links, and a nightly feature here is a nightly requirement everywhere.

```graph
node: traits-compiles-on-stable
kind: assertion
tag: review

edge: asserts
from: weaver-traits
to: traits-compiles-on-stable
```

**The dependency set is one crate and it is argued.** `serde` with the `derive` feature,
because the message model crosses the trace seam as payload content and something must
render it. `serde` alone, with no format crate: the recorder renders an admitted event
to canonical bytes once, per `weaver-trace-PRD` section 4.2, and the payloads carrying
this model are opaque octets to that recorder, per that charter's section 3, so the
format is decided where the rendering happens rather than where the shape is defined. A
format crate here would move that decision onto the floor. Nothing else is admitted, and
specifically **no async runtime, no `async-trait`, no `futures`**, per section 6's
constraints and the charter's prohibition on anything that does work.

```graph
node: traits-no-format-crate
kind: assertion
tag: manifest

edge: asserts
from: weaver-traits
to: traits-no-format-crate

node: traits-no-async-runtime
kind: assertion
tag: manifest

edge: asserts
from: weaver-traits
to: traits-no-async-runtime

edge: grounds
from: traits-no-async-runtime
to: axiom-floor-is-vocabulary-behavior-is-socket
```


**No internal dependency, and the manifest is the check.** The crate's
`Cargo.toml` names no `weaver-*` dependency, which gate H2 reads against the
graph: this crate declares no `floor-link` and no `seam`, so any Cargo edge at all
is a defect.

```graph
node: traits-no-internal-dependency
kind: assertion
tag: manifest

edge: asserts
from: weaver-traits
to: traits-no-internal-dependency

edge: grounds
from: traits-no-internal-dependency
to: axiom-floor-is-vocabulary-behavior-is-socket
```


## 2. Representation posture, stated once

**Every type here is data, derives what data derives, and owns no invariant it
cannot state in its own shape or name a party to enforce.** Concretely: `Debug`,
`Clone`, `PartialEq`, and `serde::Serialize` with `Deserialize` on the message
model, and no `Default` anywhere. A default is a decision
about what an absent value means, and `weaver-types-PRD` section 5 rules that
absence is never read as a default unless a charter says so and says what it
means. A `Default` impl on a floor type is that ruling defeated by a derive.
**The named set is pinned by a doctest of section 7, and the posture itself is
review's,** a finite list of bounds being mechanical where a claim about every
invariant a type could own is not. The two are two records for that reason, per
the division rule of Document Format section 3, and the pin's record sits with
the bullet that argues it.

```graph
node: traits-data-derive-set
kind: assertion
tag: review

edge: asserts
from: weaver-traits
to: traits-data-derive-set

node: traits-no-default
kind: assertion
tag: compile-fail

edge: asserts
from: weaver-traits
to: traits-no-default
```


**Enumerations are non-exhaustive where the charter says the set grows, and
exhaustive where the charter says it is closed.** No closed set stands here since the
permission modes were retired (section 4). Message roles and content blocks grow with
the conversation model, so those enums carry `#[non_exhaustive]` and consumers keep a wildcard arm. The
attribute is elected per type against that test rather than applied as a house
style, because it buys forward compatibility at the cost of exactly the
compile-time loudness that makes a closed set worth closing.
**The attribute's presence is pinned by the compile-fail doctests of section 7,
and the election test itself is review's,** a wildcard arm demanded from the
outside being mechanical where the judgment of which charter says a set grows is
not. The two are two records for that reason, per the division rule of Document
Format section 3, and the pin's record sits with the bullet that argues it.

```graph
node: traits-non-exhaustive-per-charter
kind: assertion
tag: review

edge: asserts
from: weaver-traits
to: traits-non-exhaustive-per-charter
```


## 3. The message model

Provider-agnostic conversation content, per charter section 3.3. It is the one
definition in this crate a merged contract draws, and its shape is fixed by what
two consumers need: the coordinator loop assembles prompts from it, and the trace
records `message.system`, `message.user`, `message.assistant`, and
`message.tool_result` payloads
carrying it, opaque to the recorder per `weaver-trace-PRD` section 3.

```rust
pub struct Message {
    pub role: Role,
    pub content: Vec<ContentBlock>,
}

#[non_exhaustive]
pub enum Role {
    System,
    User,
    Assistant,
    ToolResult,
}

#[non_exhaustive]
pub enum ContentBlock {
    Text { text: String },
    ToolCall(ToolCall),
    ToolResult(ToolResultBlock),
    UnrecoveredCall { fragment: String },
}
```

**Every declared role maps to exactly one message kind, and the mapping
is total over the declared set.** `weaver-trace-PRD` section 3.1 carries a
`message.*` kind per role - `message.system`, `message.user`,
`message.assistant`, `message.tool_result` against the four roles this
section declares - and the coordinator loop authors one kind per message, so a role
mapping to no kind or to two would put a judgment on the authoring path
that the kind set has already made. The invariant is scoped to the
declared sets rather than claiming either closed: `Role` is non-exhaustive
by this Spec's own election, and a role that joins later joins WITH its
kind, the two sets, the mapping, and this assertion's paragraph moving in
one act, which is what the system role's act itself demonstrates. The
assertion is named for the property rather than for a count, so that
coupled movement renames nothing. An earlier name,
`traits-role-set-three`, carried the count and retired with the system
role's act.

```graph
node: traits-role-kind-one-to-one
kind: assertion
tag: review

edge: asserts
from: weaver-traits
to: traits-role-kind-one-to-one
```


**The licensed combinations are stated, because the shape cannot state them.** A
`System` message carries `Text` blocks: the operator's or the loop's framing
of the field, never a call and never a result. A
`User` message carries `Text` blocks. An `Assistant` message carries `Text`,
`ToolCall`, and `UnrecoveredCall` blocks, in the order the model emitted them. A
`ToolResult` message carries `ToolResult` blocks. Every other pairing is
unlicensed: an `Assistant` message holding a `ToolResult` block, a `User` message
holding a `ToolCall` or an `UnrecoveredCall`, a `ToolResult` message holding prose.
Where a system message may sit in a conversation is the loop's composition and no rule
of this shape.

**The coordinator loop refuses an unlicensed message and the recorder does not.** The
coordinator loop is the sole author and the only party that reads a message as a
message, per `weaver-coordinator-trace-contract`'s vocabulary clause, and a
malformed conversation message is a defect it catches before submitting, per
`weaver-trace-PRD` section 3. The recorder judges the envelope binding and the
octet well-formedness and never the interior, so a rule it cannot see is a rule it
must not be given. This is a behavior rather than a type property, so it takes the
perturbation-verified test of section 7 rather than a pin.

**Content is a sequence of blocks rather than a string, because an assistant turn
is not one.** An assistant turn carries prose and tool calls in one emission, and
a string type would force the coordinator loop to re-parse its own model's output
to find the call, which is the shape the previous tree's emitters got wrong. The
block enum is where a turn's parts stay distinguishable from authoring through to
the trace.

```graph
node: traits-content-is-block-sequence
kind: assertion
tag: review

edge: asserts
from: weaver-traits
to: traits-content-is-block-sequence
```

**`ToolCall` and `ToolResultBlock` are shaped as of the tool workflow's opening,
2026-08-17.** They are the conversation's view of a tool interaction, and their field
lists follow the execution exchange (`weaver-coordinator-gate-contract` section 2):
`ToolCall` carries the name and the arguments exactly as the family parse recovered them
from the emission, `{ name: String, arguments: String }`, the name a primitive, since
this crate is the floor-link `weaver-types` names and no type of that crate can appear
here, and the record holds what the model spoke; and `ToolResultBlock` carries the
content a family renders into the tool-result turn, `{ content: String }`. **Both are
records and neither is a grant**: the block deserializes wherever the conversation
crosses a seam, the decode seam above all, and what it grants is nothing - the
capability to author a tool-result message is `weaver-coordinator-Spec` section 6's
granted value, constructed at the gate exchange's completion alone. The record and the
grant are two types on purpose, which is how the loop closes at the type level while the
conversation still round-trips.

**`UnrecoveredCall` is a call the model attempted and the family parse could not
recover, kept as the model wrote it**, on the operator's ruling of 2026-10-13 on #31.
Before it, such a fragment crossed as nothing, and an assistant turn whose only content
was a malformed call reached the record and every reader of the message kinds as a
turn that said nothing. Its `fragment` is the span as written, from the family's
opening marker through its closing marker or to the end of the emission where none
ends it, per `weaver-spu-Spec` section 5, so the message kinds hold what the model said
whether or not it parsed and agree with the `model.unrecovered_call` event the record
holds beside them. **It is its own variant and never `Text`**, because a fragment
arriving as prose is a failed call the turn reads as success, and never a `ToolCall`,
which names a tool and dispatches. The family renders it back as written, the
fragment's bytes unchanged, so a context rebuilt from the message kinds matches what
the model emitted, per `weaver-spu-Spec` section 5. It grants nothing and dispatches
nothing, the coordinator loop opening no execution exchange for it, per
`weaver-coordinator-Spec` section 6. **The block set grows by addition, under
`weaver-trace-PRD` section 6's rule**, as the kind set does: a reader that skips what it
does not know reads a message holding the block, and one that keys on the closed set
moves with this Spec, as the kind set's consumers do.

**The tagging election follows one mechanical test, stated here and applied
identically in `weaver-types-Spec` so the two floor Specs cannot drift.** A
fieldless enum serializes as a plain renamed string. An enum whose every variant
is struct-shaped or wraps a struct is internally tagged. An enum with any variant
wrapping a primitive, a sequence, or another tagged enum is adjacently tagged,
because internal tagging cannot represent those shapes and fails at
serialization time rather than at compile time. **The same arm takes an enum
with a variant wrapping a struct that carries a spliced member**, per the
finding `weaver-types-Spec` section 4.3 records with its measurement: internal
tagging buffers the content on the read side and the buffer cannot represent
pre-serialized JSON, so the round trip fails at deserialization rather than at
serialization, and the arm extends to the read side's failures rather than the
write side's alone.

`Role` is fieldless, so it takes `#[serde(rename_all = "snake_case")]` and no tag,
serializing as `"user"`. Tagging it would yield `{"type": "user"}`, a nesting
level that buys nothing and costs a level in every recorded message.

```graph
node: traits-role-plain-string
kind: assertion
tag: perturbation

edge: asserts
from: weaver-traits
to: traits-role-plain-string
```

`ContentBlock` passes the second case, `Text` and `UnrecoveredCall` being
struct-shaped and the other two wrapping structs, so it takes `#[serde(tag = "type",
rename_all = "snake_case")]` and a block reads as `{"type": "text", "text": "..."}`
rather than as `{"Text": "..."}`. The election is about the reader: these payloads reach
the operator's tooling through the stream, where a non-Rust consumer keys on a
stable member name, and serde's default external tagging makes the variant name a
key, which is the shape that breaks silently when a variant is renamed.

**`ContentBlock::Text` takes a struct variant rather than a newtype** for the
mechanical reason the test states: internal tagging cannot represent a newtype
variant wrapping a primitive, which is why `UnrecoveredCall` is struct-shaped too.
No variant of either enum wraps a bare primitive,
which is what keeps the second case available here.

```graph
node: traits-content-block-internally-tagged
kind: assertion
tag: perturbation

edge: asserts
from: weaver-traits
to: traits-content-block-internally-tagged
```


**A tool result appears in two positions and the redundancy is only apparent.**
`Role::ToolResult` says which of the four event kinds the message becomes, and
`ContentBlock::ToolResult` carries the result's content. A reader seeing
`tool_result` in both places is reading a kind and a block tag, and the licensed
combinations above are what make the pairing checkable rather than coincidental.

## 4. Permission modes, retired

**Retired by #29** (the operator's rulings of 2026-10-15 and 2026-10-16): the elected
tool set and, for the shell, its compiled command list are the permission
(`weaver-types-Spec` section 2, `weaver-gate-Spec` section 8.1), and a mode that read as
a control where the kernel is the control was the misreading charter section 3.4 warned
of. The enum, its module and its pins left this crate with #29's code act, and the
declaration's `permission-mode` field left with them, so a declaration carrying it
refuses as an unknown field. A policy vocabulary that returns is a charter act before
it is a type.

## 5. The tool contract, removed

The trait `Tool` and its `ToolFailure` left this crate on the operator's approval of
2027-01-01 (#15, #3). The trait waited for a registered service that the agent would
reach through the gate. That service came as shell-con, and the gate reaches it by a
contract of its own (`weaver-gate-shell-con-contract`), with no trait. So no crate ever
implemented or dispatched it. A trait for tools that returns is a charter act before it
is a type, and it carries no safety classification (`weaver-traits-PRD` section 3.1).

## 6. The provider contract, deferred

`Provider` is the abstraction that keeps the engine transport-agnostic, per
charter section 3.2, and its vocabulary is the request, the streamed response, and
the error. No crate implements or injects it: the coordinator loop asks the SPU over the
decode seam, whose shapes are `weaver-types`' (`weaver-types-Spec` section 4.4). So
this Spec fixes the trait's role and defers its signature.

**Three constraints the signature inherits.** The trait is dyn-compatible: the concrete
transport is constructed at the worker composition root and injected, per charter
section 3.2, and injection against a trait object is what lets the composition root be
the only place a wire format is named. Its futures carry `+ Send`, since a future that
cannot cross a thread would bound the executor the composition root may choose, which is
a transport decision leaking onto the floor. And the streamed response is expressed
without a `futures` dependency on the floor, the candidate being a boxed future yielding
a receiver the caller drains, which keeps the floor free of an async ecosystem crate
that everything above would then carry. If that shape is measured to cost latency on the
decode path, the dependency is a decision the act that shapes the trait makes with the
measurement in hand, which is the only ground on which the floor takes a second
dependency.

```graph
node: traits-provider-dyn-compatible
kind: assertion
tag: review

edge: asserts
from: weaver-traits
to: traits-provider-dyn-compatible

node: traits-provider-no-futures-dep
kind: assertion
tag: review

edge: asserts
from: weaver-traits
to: traits-provider-no-futures-dep

edge: grounds
from: traits-provider-no-futures-dep
to: axiom-floor-is-vocabulary-behavior-is-socket
```


## 7. What is enforced, and by which instrument

Per apex section 11, an invariant that is a type property takes a compile-time pin
and an invariant that is a behavior takes a perturbation-verified test. Naming the
instrument matters as much as naming the property, because the compiler enforces
what it errors on and it errors on nothing for a thing that was never written.

**Enforced by the compiler, by construction.**

- The message model's serde representation comes from derives rather than
  hand-written implementations, so a field added to a struct cannot be silently
  dropped from the wire.
- The data derives of section 2 are read by a doctest: a function bounded on
  `Debug`, `Clone`, `PartialEq`, `Serialize`, and `Deserialize` accepts every
  message-model type, so a derive dropped later stops the build rather than a
  behavior. The named bounds are the pinned half of section 2's posture claim,
  the posture itself staying review's, per the split below.

**Enforced by compile-fail tests, because the property is an absence.** Each is a
`compile_fail` doctest asserting that the offending code does not build, which is
how an absence becomes mechanical rather than remembered.

- No `Default` on any type here: a doctest requiring `Message: Default` fails to
  compile. The day someone adds the derive that code starts compiling and the
  `compile_fail` test starts failing, which is the instrument firing.
- The non-exhaustive elections of section 2, pinned from the outside: doctests
  matching `Role` and `ContentBlock` without a wildcard arm fail to compile,
  which is `#[non_exhaustive]` doing its work where a consumer would feel it.
  The attribute's presence is the mechanical half of section 2's election claim,
  the per-charter test staying review's. **The split is two assertions rather
  than one:** a single record tagged for the mechanical half would claim the
  instrument for the whole, which is the overclaim this corpus refuses in prose
  and has no reason to admit in a graph. Any clause naming one instrument for a
  claim's core and another for its periphery divides the same way.

**Enforced by the manifest, with the instrument named rather than assumed.** The
no-internal-dependency rule is gate H2, which reads Cargo edges against the graph.
The no-async-runtime rule is **not** H2, which checks `weaver-*` edges only: it
takes a build-time assertion over the resolved external tree, a `cargo tree` check
in the workspace's own automation, and naming it here is what keeps it from being
a claim nothing runs.

**Which invariant each claim serves, and why most serve none.** Three of the eighteen
carry a `grounds` edge and all three run to
`axiom-floor-is-vocabulary-behavior-is-socket`. The other three axioms take nothing from
this crate: it makes no claim about a turn key, it is not an organ, and the contracts
that draw it draw the message model rather than anything this Spec settles about
representing it. **The test applied is whether the axiom is the reason the claim
exists.** Remove the floor invariant and this crate has no reason to refuse an internal
dependency, no reason to keep an async runtime out of its manifest, and no reason to
hold `futures` off the floor. Remove it and the derive set is still the data derives,
the tagging test still yields the same two shapes, the role set is still four, and the
enums are still non-exhaustive where the charter says the set grows, so those ground in
nothing. **Fifteen claims grounding in no invariant is the expected result and not a
gap**, per Document Format section 4: section 2 of this Spec is named for
representation, a floor crate is mostly that, and representation is what the invariants
are not about.

**The one edge a reader would otherwise have to reconstruct.** The refusal of a
`futures` dependency reads as async-ecosystem preference and is not. An async crate the
floor carries is one everything above carries, which is behavior arriving by linkage
rather than from behind a socket.

**A neighbour that looks like it belongs and does not.** The bar on a format crate sits
beside the bar on an async runtime and grounds in nothing: a format crate does no work,
and the argument against it is that rendering is decided where the rendering happens,
per `weaver-trace-PRD` section 4.2.

**Where the records sit, and the one claim another crate declares.** The
assertion records are at the clauses that argue the claims, across sections 1
through 6, rather than gathered here, per Document Format section 6. Five
claims are argued only in this section and carry their records at the end of
it, among them the two pins divided out of section 2's
posture and election claims, whose remainders are that section's. **The
licensed combinations of section 3 are declared by `weaver-coordinator`,** whose
Spec section 8 carries the test and has
discharged the owing, because an assertion belongs where its test lives. **The
tagging test shared with `weaver-types` is declared there,** node and both
edges, per that Spec's section 4.3 and the pilot's rule: one claim is one node,
and this crate's edge is already stated beside the shared statement rather than
restated here.

**Requiring a perturbation-verified test.**

- The licensed combinations of section 3: the coordinator loop refuses an `Assistant`
  message carrying a `ToolResult` block, confirmed by watching the message reach
  the recorder when the check is removed, and it accepts an `Assistant` message
  carrying an `UnrecoveredCall` block and refuses a `User` message carrying one,
  confirmed by watching the first refused when the acceptance arm is removed and the
  second admitted when the refusal is, the licensing match carrying a wildcard that
  compiles either way. This test lives in the coordinator loop's suite, because the
  coordinator loop is the party the rule binds, and it is named here because the
  rule is stated here.
- A message round-trips through serialization unchanged, block sequence and roles
  intact, an `UnrecoveredCall` block among them, confirmed by watching the test fail
  when a block variant is dropped.
- An unknown tag on deserialization refuses rather than defaulting, confirmed by
  feeding a role this crate does not define.
- `Role` serializes as a plain renamed string, per section 3, confirmed by
  watching `rename_all` dropped from the enum and `User` cross as `"User"` at
  the test's first assertion.
- `ContentBlock` is internally tagged on `type`, per section 3, confirmed by
  watching the tag dropped and serde's external tagging render a text block as
  `{"text":{"text":"hello"}}`.

**The last two moved here from `review` with this act**, per Document Format
section 5's rule of v0.22 that `review` means an instrument was not bought and
never that none exists. Both were cited at `tests/message_model.rs` while their
tags said no instrument stood, which is that rule's sighting, and the file's own
header already called its tests the perturbation-verified tests of this section.
What the act bought is the `Perturbation:` line each now carries: the tags were
the clauses' error and the watches were owed rather than run. **That file holds
six tests under four citations**, the fifth reading the role claim at the arm
the identity door writes and the sixth the `UnrecoveredCall` block, and each names
its watch.

**This crate has no threat walk of its own, and the absence is stated rather than
left blank.** The security mechanisms this program relies on live where processes
and descriptors do, which is not here. The rule that every security mechanism's
Spec names its adversary and derives its test from the attack applies to the
crates that hold them, and a floor of definitions has no adversary beyond a
consumer that ignores the vocabulary, which the compiler handles.

```graph
node: traits-serde-from-derives
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-traits
to: traits-serde-from-derives

node: traits-message-round-trip
kind: assertion
tag: perturbation

edge: asserts
from: weaver-traits
to: traits-message-round-trip

node: traits-unknown-tag-refuses
kind: assertion
tag: perturbation

edge: asserts
from: weaver-traits
to: traits-unknown-tag-refuses

node: traits-derive-set-pinned-by-doctest
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-traits
to: traits-derive-set-pinned-by-doctest

node: traits-non-exhaustive-pinned-by-doctest
kind: assertion
tag: compile-fail

edge: asserts
from: weaver-traits
to: traits-non-exhaustive-pinned-by-doctest
```

## 8. Open elections

Each names what settles it, and none is this Spec's to settle alone.

- **The provider trait's signature, and whether the floor takes a second
  dependency.** Deferred, per section 6. Settled by the act that shapes the trait,
  with a latency measurement on the decode path.
