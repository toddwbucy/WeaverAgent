# weaver-trace - PRD (crate charter)

**Status:** MERGED. In `main` and the source of truth. The crate PRD set is
written together and merged together, and no Spec is written against any member
before the whole set is merged. **Ratification became per-charter on 2026-08-23**, per
Working
Process section 2 as amended, so this document is ratified on its own terms rather
than waiting on the set. The set-wide act of 2026-08-04 established the pattern it
conforms to.

**Date filed:** 2026-07-29
**Document ID:** `weaver-trace-PRD`
**Parent:** `weaver-coordinator-PRD`
**Companion contract:** `weaver-coordinator-trace-contract`, written with this document
**Editorial:** Per the Working Rules.
**Landing PR:** #182

---

## 1. What this crate is

`weaver-trace` defines the primary artifact. It depends on no other Weaver crate,
binds no socket, and holds no cognition.

**It is not a floor crate.** The floor is `weaver-traits` and `weaver-types`, which
every domain draws from and none contains. This crate has one caller. The coordinator
loop authors every event and no other crate submits one, and a reader of a finished
record is downstream of Weaver Web's store rather than a party to this crate. An earlier
reading grouped it with the floor, and that grouping is residue from before sole-writer
collapsed the five-party trace seam to two. Depending on nothing is what this crate has
in common with the floor. Being drawn by everything is what it does not. The
no-dependency claim survives contact with the message kinds only because their payloads
are opaque here, which section 3 states rather than assumes. It defines what an event
is, renders each one to canonical form once, holds that rendering in RAM as the working
structure, and hands the same rendering to the outbound stream.

```graph
node: weaver-trace
kind: crate

edge: parent
from: weaver-trace
to: weaver-coordinator
```

**It does not produce the trace.** The coordinator loop authors. This crate is the
mechanism the coordinator loop authors through, and the distinction is the whole of the
charter. `weaver-trace` decides nothing about what is worth recording, when a session
begins, or what a turn is. Every one of those is policy and every one is the coordinator
loop's. This crate guarantees that what it is handed is recorded faithfully, ordered
correctly, and readable afterward.

The previous tree had no document governing production at all. It had a schema
contract, an access contract, and a draft custody contract, and nothing binding the
sole producer on how it produces. Every defect that corpus records is on the
producer side, which is why this charter is organized around production and why it
is written together with the contract that binds it.

## 2. The artifact

### 2.1 Three nested units

**A turn** is one request through to its end, bounded by `turn.started` and
`turn.closed`: one pass of the loop, which decodes as often as it chooses and declares
the end, on the operator's ruling of 2026-12-02.

**A run** is one residency working on a session, and a session opens with its
first. A run
ends at unload or at process death, and the identifier is a reference admin
mints at the load and distinct within the session, per `weaver-admin-PRD`
section 10, so which run produced an event is answerable from the event alone.
It is not an ordinal: nothing program-side counts runs, because nothing
program-side is alive between two of them.

**A session** is the identity the runs share, and the unit the agent's conversation
belongs to. It is the boundary the proto-stateful definition of apex section 2 is
drawn against, as revised on the operator's ruling of 2026-10-02: what carries across
runs and sessions is state management's holdings, under custody and through save
points, per `weaver-state-PRD` sections 3 and 4, never the working structure or the hot
cache, which begin empty at every run. The stream's account of the session accumulates
in Weaver Web, and the holdings are rebuildable from it.

### 2.2 The session has two materializations

The **working structure** is the session in RAM: the run's admitted events in the same
canonical NDJSON form the stream carries, held in order, per the ruling of 2026-08-01
that retired the relational projection. It is what the coordinator loop reasons over,
which makes it state rather than a report about state, and the loop's reads are
sequential by design, the message sequence and the tool events in the order they landed.
It lives for one run, and it runs ahead of the outbound stream by the depth of the
writer's queue, per section 4.2.

**The working structure is append-only by construction.** It offers no update
surface, no delete surface, and no mechanism a caller could reach to alter an event
after it has landed. This is a structural guarantee rather than a behavioral one.
The agent runs as its own UID with access to a shell, and a mutable in-process store
reachable through any path that UID can touch is a store the agent could alter.
A misconfigured sudoers entry, a future dependency, or a bug in a calling crate
cannot produce a mutation because the structure offers no mutation. The audit trust
property this crate exists to protect requires that guarantee to be architectural,
not a promise that everyone agreed to keep.

The **stream** is the session's outbound account: the same admitted events in the
same canonical NDJSON form, one event per line, in order, written to the sink
`weaver-admin` connects at load, a connected socket into the standing weaver-admin
service's intake. The service holds each line in RAM until Weaver Web has stored it,
and the agent's machine keeps no copy on disk, per `weaver-admin-operator-contract`
section 8.5. The program holds nothing of the stream once it has left the writer.

**The session record is what the stream accumulates, and Weaver Web keeps it.**
The name survives the ruling of 2026-08-01 because the thing it names survives: an
append-only, sequence-faithful, canonical account of the session, outliving process
and run both. What changed is custody. The record lives past the sink: the service
holds it only until Weaver Web has taken it, and Weaver Web stores it and decides what
is kept, on the operator's approval of 2026-12-17. The program neither reads it back
nor vouches for what stands behind the descriptor. The agent has no path to the sink,
per `weaver-coordinator-PRD` section 5, so the custody that matters, the agent's exclusion
from its own account, does not depend on who persists it.

```graph
node: session-record
kind: artifact
```

### 2.3 One rendering, held and handed, and nothing to reconcile

The working structure and the stream carry the same canonical rendering, one held
and one handed, so no reconciliation between them can be owed and none exists.
An earlier version of this section guaranteed a deterministic projection from
events to rows, and the guarantee dissolved with the rows: with one representation
there is nothing a projection version could govern and nothing a divergence could
open between. A consumer of the stream that wants rows, an index, or any other
shape builds a derived view on its own compute from the same bytes, and a derived
view names its source range and is never a durable home, per section 8.

An earlier version of this section also made recreation the session-resume
mechanism, `run1` opening the record, projecting it, and appending. That mechanism
dissolved with the program-owned record under the ruling of 2026-08-01. Every run
begins with an empty working structure, the program promises no resume, and what
continuity across runs becomes, against operator-held storage or the memory round,
is the enter cell `weaver-admin-PRD` section 10 holds.

**The rendering has a name, and two contracts outside this crate draw it.** The
`canonical-event` is one event in the form this section holds and hands, envelope
and payload together, and it is the unit a reader of the record meets.
`weaver-coordinator-state-contract` draws it for the tee's distillate and
`weaver-analysis-state-contract` draws it for the driver's, each of those being a
projection of this form and never a reshaping of it, so both clauses name what this
crate spells rather than spelling it again. It is defined here because the rendering
is this crate's.

**Three nodes stand over one form, and section 3 owns the parts.** `event-envelope`
and `payload-shapes`, declared there, are what an event is made of, the one envelope
every event carries and the payload its kind carries beside it, and `canonical-event`
is the whole the record hands out. The alternative this act weighed was re-pointing
the two state contracts at those two rather than declaring a third node, and it is
declined: each of those seams depends on the event as a unit, its distillate being a
projection of one canonical event with the envelope whole and the elected payload
pairs beside it, so drawing the halves would name the parts and leave the unit the
clause rests on unnamed, and it would overload two nodes
`weaver-coordinator-trace-contract` draws for the recorder's own seam. The relation is
stated here rather than drawn, the format carrying no edge between a meaning and its
parts, so a reader meeting any of the three learns from this paragraph which is
which: section 2.3 owns the whole and section 3 owns the parts.

```graph
node: canonical-event
kind: vocabulary

edge: defines
from: weaver-trace
to: canonical-event
```

### 2.4 Spans

Spans are neither materialization and they are not stored. A span is a view over a range
of events, derived on demand for interoperability with tools that speak spans. It
has no durable home, no residency, and no authority. The previous tree wrote closed
spans into its durable log as events, which made spans a durable primitive, which
inverted its own ruling that a derived span is never the durable home, and which
left a separate span export that was a projection of data already stored in
projected form. Its own crate Spec could not resolve the resulting redundancy. This
charter resolves it by honoring the original rule: events are durable, spans are
derived, and nothing is stored twice.

### 2.5 Schema authority

The single emission is authored against the durable event schema, and that schema
is the only schema. The working structure holds the same canonical form rather
than a second representation, so no projection version exists to govern anything,
per the ruling of 2026-08-01. A change to the durable event schema is the breaking
change, and it is the one version every consumer keys on.

## 3. Events are typed, and that is a safety property

An event carries an envelope and a payload. The envelope identifies the session, the
run, the turn, the sequence, the kind, the producing subsystem, the causal parent,
and **two timestamps**: a session-scoped wall-clock stamp at
millisecond resolution for the calendar question, and a run-scoped monotonic reading
at nanosecond source with a microsecond floor for interval measurement. The two are
not interchangeable and neither answers the other's question, which is why there is no
single occurrence time. `weaver-coordinator-trace-contract` section 3 states which party
stamps them and why the scopes differ. The payload shape is determined by the kind,
and the kind vocabulary is closed.

**Five payload shapes are opaque to this crate.** `message.system`,
`message.user`, `message.assistant`, `message.tool_result`, and `message.restored` carry
conversation messages in the shape `weaver-traits` defines, and this crate neither
defines that shape nor decodes it. It records the octets, sequences them, and carries
them as opaque content. Decoding is the coordinator loop's, which links `weaver-traits`
and is the only party that reads a message as a message.

This is the demand rule rather than a convenience. Section 6 guarantees canonical
byte form, a gapless run-scoped sequence, an interrogable committed boundary, whole
events to the sink, one rendering held and handed, and typed refusal, and not one
of them requires knowing what a message says. A crate that depends on no other
linking a definition it does not need gives up the property for nothing, so the
alternative reading, where
`weaver-trace` floor-links `weaver-traits` to decode three kinds, is refused on the
same grounds section 4 refuses everything else it does not demand.

**What refusal on submit means for these three.** The `payload does not decode for
its kind` case of `weaver-coordinator-trace-contract` section 5 reaches the envelope
binding and the octet well-formedness, not the message's interior. A malformed
conversation message is a defect the coordinator loop catches before submitting, because
the coordinator loop is where a message is a message.

```graph
node: event-envelope
kind: vocabulary

node: event-kind-set
kind: vocabulary

node: payload-shapes
kind: vocabulary

node: commit-boundary-states
kind: vocabulary

node: working-structure
kind: vocabulary

node: failure-vocabulary
kind: vocabulary

edge: defines
from: weaver-trace
to: event-envelope

edge: defines
from: weaver-trace
to: event-kind-set

edge: defines
from: weaver-trace
to: payload-shapes

edge: defines
from: weaver-trace
to: commit-boundary-states

edge: defines
from: weaver-trace
to: working-structure

edge: defines
from: weaver-trace
to: failure-vocabulary
```

These six are what `weaver-coordinator-trace-contract` draws from this crate, so the
union check of G4 runs against this list rather than against a reading. The
`canonical-event` of section 2.3 is this crate's seventh definition and is not among
them, the two state contracts drawing it and that contract drawing these.

**One field is recorder-assigned, the rest supplied by the coordinator loop.** The
sequence is computed by the recorder on admission, because ordering is a property of the
account rather than a fact the coordinator loop holds. The hashes an earlier version
assigned beside it left under ruling B and the cut of 2026-08-01. Everything else is a
fact only the coordinator loop holds and the recorder could not derive.

**The recorder assigns properties of the account. It never authors content.** That
is the line. A sequence is a fact about where an event sits rather than a statement
about what happened. An event is content, which is why the coordinator loop authors
every one of them and why section 3.1 refuses a commit-checkpoint kind. Assigning a
field to an event the coordinator loop authored does not make the recorder an author.
Emitting an event the coordinator loop did not author would.

### 3.1 The closed kind set

The kind vocabulary is closed, and this is where it lives. A set declared closed and
held nowhere cannot be checked against, and the compile-time pin above is argued from
its closure.

**The set is flat, and every kind is recorded when it occurs**, per section 5:

| Kind | Meaning |
|---|---|
| `load` | opens a run |
| `unload` | closes a run |
| `session.closed` | the session will not be resumed |
| `turn.started` / `turn.closed` | the turn bracket, the opening carrying the pass's text and the clean close its reply |
| `flush` | the decode context cut back, the loop's election, the `keep` asked and the resident counts before and after |
| `message.system` | the framing of the field, the loop's or the operator's |
| `message.user` | operator input |
| `message.assistant` | model output as conversation |
| `message.tool_result` | a tool result entering the conversation |
| `tool.call.started` / `tool.call.completed` | the tool bracket |
| `tool.files` | the files that a call changed in shell-con's folder, inside the tool bracket |
| `fault` | a fault the worker survived, reported by an organ and authored by the coordinator loop |
| `model.request` | the decode boundary, request side |
| `model.output` | the decode boundary, response side, with the session's resident count and capacity as the generation closed |
| `model.measurement` | input and output token identifiers, the bytes each output token wrote of the recorded text, entropies, the generation's perplexity, the decode timings, model identity with its weights hash, the resident adapter's identity, the engine and device blocks (the adapter and the two blocks are SPU content the trace does not interpret), the prompt-block partition, and where their elections stand the surprisals and the residual reductions with the two counts that describe their shape |
| `classify.request` | the label seam, request side: the content the loop sent for classification |
| `classify.output` | the label seam, response side: every label of the artifact's head scored |
| `model.field` | one decode position's ranked candidates with their probabilities and the rank the draw landed on, when the field election stands |
| `elision` | an interior span of the decode context made absent, the loop's election, the span it named beside the resident counts either side |
| `refusal` | a typed refusal clerked to the record, one kind for every seam, the organ's case carried opaque as `fault` does |
| `recall` | an answered ask on the state seam, what was asked and the identities of the events custody answered with, never their contents |
| `message.restored` | one message of a restored conversation, the message whole, as records written before 2026-10-02 carry it, and no load authors it now |
| `score` | a task's verdict on its run at the run's close, the predicate answered and whether it held, and the ratio over the task's denominator as its two terms where one exists |
| `save_point` | a save point taken, by digest, with the trace position it covers, the name the member wrote it under and the cause that asked for it, authored after the holdings it names were taken |
| `model.unrecovered_call` | a call the emission attempted that the family parse could not recover: the fragment as written, the parse's reason, and the family grammar that judged it, beside the verbatim `model.output` keeps |
| `loop.ask` | one ask the loop made and the coordinator loop answered: its name, its tag, its arguments and the value returned, each named by its digest and length instead where the line would pass the bound, the value first |
| `state.write` | one value the loop wrote into state under a key: the key and the value whole, bounded so it is never digested, and carried whole by the tee under every election |
| `admin.act` | one act admin ran on the agent, as admin composed it and handed it at a later enter: the verb, the command line its grant names, the caller's uid, its inputs by digest, its answer or refusal, the run and save point it touched, and its start and end on both clocks |
| `model.context` | each context the decode session makes, the load's included: the scale it was attached at and the adapter's identity, or none for a base-only load |
| `turn.path` | one state of a turn's path through its loop, the tripwire's hold and a hold's end among them |
| `match` | one match the lookup made, once, at its end: how it ended, its side, its place in the text and the pair it found |
| `state.clear` | the clearing of the nine tables an install lays, before it writes their rows |
| `state.append` | one row an action or a loop appended to a declared table, with its origin |
| `conversation.set` | a channel's current conversation as the operator set it through admin, at each serving load's opening and at each change |
| `state.filtered` | what the operator's rules landed in state and what they refused, after each turn and once in a leave, where a rule is laid |
| `state.change` | one row of a declared table a loop changed: the new values with their origin, and the whole old row |
| `state.remove` | one row of a declared table a loop removed: its key, and the whole old row |
| `reply.ended` | what became of a reply that went to the gate: `delivered`, on the world's own report, or `failed`, where the send failed |
| `replay.fed` | the turns of an earlier run that the model was fed again before a run that plays on: how many, and whether every token came out again |
| `replay.changed` | what a run that plays on changed at its first turn, by the digest of the message before and after |
| `consult.request` | what the loop asked a further model: its name, the messages as rendered, the sampling and the seed |
| `consult.output` | what the further model answered: its name, the text, how it ended, its resident count and capacity, and its measurement |
| `fork.opened` | a side run was opened beside this one: its name, and what it goes on from |
| `fork.closed` | that side run has ended: how its feeding came out, and how many of its lines were lost |

Forty-six kinds. Adding one is an edit to this charter and to every contract whose
vocabulary clause names the set, because consumers key on the closure.
**`model.field` is the nineteenth**, added 2026-08-21 on `weaver-spu-PRD`
section 13.11's election. It is the first kind recorded per decode position
rather than per turn or per exchange, and the granularity is forced rather
than chosen: the field is the ordering of candidates at one position, and a
per-generation collapse of it would be a single message of megabytes,
past the decode seam's own bound. **It is recorded only while its election
stands**, which is the first kind of which that is true, and the exception
is what the election exists to buy: the volume is an order of magnitude
past everything else the record carries, so a kind always present would
make the record unaffordable rather than complete.

**`elision` is the twentieth and `refusal` the twenty-first**, both of 2026-08-22 and
both argued at their own clauses below - the table and the count word above caught up to
them on 2026-08-26. **`recall` is the twenty-second**, on the operator's ruling of
2026-09-26 under epic #690: the M1 run's post-flush input was drawn from a state-seam
ask the record did not hold, and `weaver-trace-Spec` section 3 argues the shape.
**`message.restored` is the twenty-third**, on the operator's ruling of 2026-09-26 under
the same epic: a branch's record did not hold the conversation its model was opened
with, each restored message refused turnless under its turned kind, and the same section
argues the shape. No load authors it since the operator's rulings of 2026-10-02 on #58,
which retire the record restore it recorded, and it stays in the vocabulary so the
records that carry it stay readable. **`score` is the twenty-fourth**, on the operator's
rulings of 2026-09-09 and 2026-09-26 on issue #523: a task's verdict on a run is a fact
about that run, so the record carries it, and the same section argues the shape.
**`save_point` is the twenty-fifth**, on the operator's ruling of 2026-10-02 on #58's
fourth question and the save-point act of 2026-10-05 that landed its emitter: where
state came from is a fact on the record, so a save point taken is recorded by digest
with the position it covers, and the same section argues the shape.
**`model.unrecovered_call` is the twenty-sixth**, on the operator's ruling of 2026-10-13
on #31: an emission that opened a call the family parse could not recover reached the
SPU's standard error and no record, so a reader could not tell a parse defect from a
model defect, and the message kinds held an empty assistant turn where the model had
written a call. Its emitter is the coordinator loop's turn call, named in
`weaver-coordinator-Spec` section 6.1 in the same act and built by the code act that
answers #31, the window between a merged Spec and the code answering it being gate H1's
ordinary one, so the kind is named with its emitter rather than ahead of it.
`weaver-trace-Spec` section 3 argues the shape.

**`loop.ask` is the twenty-seventh, `state.write` the twenty-eighth and `admin.act` the
twenty-ninth**, each with its charter edit in its own act (`weaver-trace-Spec` section
3). **`model.context` is the thirtieth**, on the operator's approval of 2026-12-15
(`weaver-spu-adapter-scale-Spec-amendment` SCL-4). **`turn.path`, `match`, `state.clear`
and `state.append` are the thirty-first to the thirty-fourth**, on the operator's
approval of 2026-12-15 of `state-management-spec-15` and its rulings of 2026-12-16.
**`conversation.set` is the thirty-fifth**, on the operator's rulings of 2026-12-16 at
18:42 and 18:43 UTC that only the operator sets a channel's current conversation and
that it is on the record. **`state.filtered` is the thirty-sixth**, on the operator's
approval of 2026-12-17 that state fills itself from the trace by rules the operator lays
(`state-management-spec-16`). **`state.change` and `state.remove` are the thirty-seventh
and thirty-eighth**, on the operator's approval of 2026-12-28 that a running agent
changes and removes rows of its own tables, each recorded first with the old value.
**`reply.ended` is the thirty-ninth**, on the operator's approval of 2026-12-29 of the
gate table: the close of a turn says that a reply went out, and nothing said that it
arrived. **`replay.fed` and `replay.changed` are the fortieth and forty-first**, on the
operator's word of 2026-12-30 that a conversation can be played on from an earlier point
(`weaver-admin-operator-contract` section 8.21.1): a reader of the new run must see that
it began in the middle, on what, and what was changed. **`tool.files` is the
forty-second**, on the operator's approval of 2026-12-29 of shell-con
(`weaver-gate-shell-con-contract` section 3): what a program changed in the agent's
files is on the record, and the model is told the count alone. Each was named in
`weaver-trace-Spec` section 3 with its emitter before this table caught up with it, the
gap this edit closes. `weaver-trace-Spec` section 3 argues each shape.

**`consult.request` and `consult.output` are the forty-third and forty-fourth**, on the
operator's approval of 2026-12-30 that an agent's loop can ask a further model by its
name. Neither is a message: the answer goes to the loop, and nothing of it reaches the
context of the model that talks.

**What crosses the gate is named on the record by its exchange ID**, on the same
approval. The ID stands on the lines that a crossing already makes and on `reply.ended`,
so a request and its reply, or a call and its return, are told together by one ID and
never by their order. `weaver-trace-Spec` section 3 names the lines.

**Every judgment the loop makes is a fact on the record**, on the operator's ruling of
2026-10-02 on issue #1, and the kinds above are its precedents. The loop is state
management, per `weaver-agent-PRD` section 5.5, and state is rebuilt from this record
alone, so a judgment the record did not hold would make state unrebuildable without
asking a model again, and a model asked again need not answer the same. The classifier's
verdict already crosses as `classify.request` and `classify.output`, a task's as
`score`, a flush's and an elision's as their own kinds, a recall's answer as `recall`,
and the parse's refusal of an attempted call as `model.unrecovered_call`. **A judgment
with no kind yet, a ranking the loop makes over held facts the first of them, is
recorded as its own kind when the loop act that makes it lands**, and
that act names and shapes it in full and adds it here and to every contract whose
vocabulary names the set. No kind is named ahead of its emitter, per apex section 9's
rule against a reserved slot.

**Where state came from is a fact on the record too**, on the operator's ruling of
2026-10-02 on #58's fourth question. Taking a save point, restoring one at a load, and
resetting to one after an unclean stop each author an event naming which save
point, by digest, and which trace position it covers, so a rebuild from this record
arrives where the store did and honours every reset. There is no operator-supplied save point, on the operator's ruling of 2026-10-06 on #1
(A3.0 item 3): starting from another state is a restore named through admin, judged as
any load's save point is, and the `load` event's lineage marks it as named at a
restore. A live restore, and the KV flush it would record, are A5's with the
decode seam's `Reopen`. Each
of these kinds is named and shaped by the act that lands its emitter, on the rule
above, and added here then. The take landed as `save_point` on 2026-10-05. A restore at
a load is a load and rides the `load` event's lineage with its named-at-restore mark,
and a forced unload is an unload and rides the `unload` event's `forced`, both as of
A3.2 (2026-10-06), a force that joined another account's still-graceful leave, the first
to turn it forced, naming its caller in the optional `forced_by` beside the leave's own
`cause`, a load's rollback writing `forced` as the exemption `weaver-admin-Spec` section
3's I2 names, as of the lifecycle act (2026-10-09, on the lifecycle
state table approved by the operator that day, recorded on #1, which `weaver-admin-Spec`
section 3 holds), no kind being named ahead of its emitter, so the live restore's own
event, a reload within a residency, is the loop act's (A5) to name with its `Reopen`.
The reset rides the `load` event per `weaver-trace-Spec` section 3. **The `save_point`
kind never crosses the tee into state**, whatever the election: it is provenance about
the holdings, authored after the holdings it names were taken, so a save point could
never hold its own event and a rebuild that landed it would hold what no restore holds.
The lineage and the reset ride the `load` event, which crosses as the election says, and
a rebuild reads the reset to decide what to land.

**The record declares the posture it was written in.** Section 3.1's `load`
event carries every diagnostic election of the load by name, because
without it a record holding no field is indistinguishable from a record
whose election stood and produced nothing - a configuration and a fault
wearing the same absence. No election is bundled under a profile name: a
named set drifts as features are added to it, and every earlier record
carrying the name silently becomes a record of something else, which is
the provenance defect this charter exists to prevent.

`classify.request` and `classify.output` are the seventeenth and eighteenth,
added 2026-08-19 with the classifier's charter, per `weaver-spu-PRD` section
15.5's demand: every exchange of the label seam is recorded by the sole
writer, an unrecorded semantic exchange being the precedent that charter
refuses. The pair brackets nothing and each is recorded when it occurs, the
turn member optional because a classify between turns belongs to no turn, a
death mid-exchange authors no fabricated answer, and what a closure means is
the fault custody rule's.
**`classify.output` stopped carrying a refusal 2026-08-22.** Per the
operator's ruling on the refusal class: the outcome the seam scored is one
fact and a refusal is another, and carrying both under one kind made a
reader disambiguate on every read. A refused classify now authors
`classify.request` and then `refusal`, where a scored one authors
`classify.request` and then `classify.output`. **The exchange is still
recorded whole**, which is what section 15.5 of the SPU's charter demands,
and what changed is which kind carries the half that was refused.

**This retires the free-form shape the class was written against.** The
refusal travelled as a string, which is the one thing the ruling of this
date rejects: a consumer dispatches on a declared type rather than parsing
prose, and the one refusal that already reached the record was the one
example of the shape being refused. **Records written before this act carry
the old shape**, and the operator's ruling accepts that: the program is in
development, its traces are rebuilt against each binary, and a permanent
exception in the place the class is meant to be uniform would have cost
more than the discontinuity does.

`flush` is the sixteenth, added 2026-08-19 by the ruling of 2026-08-12's own
condition: a reachable flush adds its event, and the context-management arc
made it reachable. Its payload carries the resident token counts before and
after, so the record accounts for a context that shrank: the model.request
ruling reads the effective context by accumulation, and an unrecorded flush
would break that reading silently.
`message.system` is the fifteenth, added under that rule 2026-08-19 with the
floor's `Role::System`: the slot the system prompt rode user role for since
the control loop's first act. `fault` is
the fourteenth, added under that rule by the fault-carrier ruling of 2026-08-01:
the stream is the program's one fault carrier, so a fault the worker survives is an
event like every other, recorded whenever it occurs because a fault absent from an
account would be the silently partial record this charter forbids. Weaver
Web keys on it from the stream and comes back through the operator
surface with a verb. Its payload names the raising organ and carries what that
organ reported, and the case set behind it closed with the organs' own charters,
per `weaver-spu-PRD` section 10.

**Apex section 8's deterministic re-feed rests on five inputs, and since the
trace act of 2026-08-02 they span two kinds of one turn rather than one
payload.** Replay feeds recorded tokens back through a forward pass rather
than re-sampling, which needs the input token identifiers, the output token
identifiers, the model identity and its weights hash, the prompt-block
partition, and the sampling parameters, five items displayed as five because
the apex splits the identifiers and joins the identity to its hash. **The
first four are `model.measurement`'s and the fifth is `model.request`'s,**
the sampling values having moved to the request in that act because an input
to a decode belongs with what was asked rather than with what was read off
it. The join is the turn: both kinds carry the same
turn in the envelope, so a replay driver reads the pair rather than one
payload, and this sentence exists because a driver built against the earlier
single-payload reading would find four of five and conclude the record does
not support the arrangement every record supports. The prompt-block partition
and the explicit identity were
absent from an earlier version of this row. A payload carrying a weights hash and no
identity says which bytes were loaded without saying what was loaded, which is enough
to detect that two runs differ and not enough to reconstitute either, and a payload
without the partition cannot tell a replay where one block ended and the next began.

**Replay is universal since the levels retired on 2026-08-02, and the apex's
requirement is claim-relative since the correction of the same date.** Every run
carries its measurement payload, so the deterministic re-feed arrangement's
inputs are in every record and every record names the model that served it.
What the apex forbids, per its section 8 as corrected, is a record missing an
input of an arrangement it claims. Which further arrangements a record
supports, stochastic re-entry above all, follows from what the deployment
declared and produced, elections at the source governing production and
production governing the record, which is this charter's own section 5
instrumentation rule read forward.

**There is no `session.started`.** A session begins when its first run begins, so a
separate
kind would fire at the same moment as that run's `load` and mean the same thing. The
same argument retires the description of `weaver-admin`'s initial contact as a
distinct first entry: **the `load` event of the session's first run is that
contact's record.** Admin
authorizes the transition and hands it across, the coordinator loop authors its `load`
on entering the run, and the monotonic origin is captured at that event. There is no
room between those for an earlier entry, and the worker spawn and descriptor handoff
precede the coordinator loop existing at all, so they sit outside the trace by
construction.

**There is no commit-checkpoint kind.** The committed boundary is interrogable from
the recorder's boundary report, per section 4.2, and an event marking it would be
the recorder authoring into an account the coordinator loop is the sole writer of.

**This enumeration appears in the contract as well, deliberately.** A Spec is derived
from its crate's PRD plus every contract that crate is party to, so the writer of
the coordinator loop's Spec reads the contract and never opens this charter. The
contract must therefore carry the field set rather than point at it. The two copies are
not redundant, because this one says what an event **is** and the contract's says what
the coordinator loop **supplies**, but they assert a property of the same thing and can
diverge. **If they ever disagree, this charter is authoritative** for the envelope,
because this crate defines the artifact and consumers outside that contract read the
record. A divergence is a defect to file rather than one a reader resolves by choosing.

**The emission path is typed values, not instrumentation macros.** This is a design
requirement rather than an implementation preference, and the reason is a defect
the previous tree documented against itself. Its span layer took field names as
literal tokens at the emit site, so nothing connected an emitter to the declared
attribute vocabulary. The result was that four of the most operationally valuable
measurements in the system, the decode timing fields, appear nowhere in the
vocabulary at all, and a span kind outside the closed set was emitted at three
sites. The Spec's own conclusion was that the vocabulary could not be read as the
schema.

A typed event with a closed kind and a typed payload cannot carry an invented
field, because the compiler refuses it. The apex asks for compile-time pins where a
runtime test structurally cannot reach. This is one, obtained by construction
rather than by adding a check that someone must remember to run.

Adding an event kind is a change to this charter and to the contract. It is not a
free extension, because consumers key on the closed set.

**`load` and `unload` are event kinds, and they are the run bracket.** Entering a
run writes its `load` event and leaving it writes its `unload` event, both authored
by the coordinator loop. The minimal run is those two events with nothing between, so
**a run cannot be empty**, and that is what makes run numbers verifiable by whoever
reads the account rather than merely declared. The program runs no such check since the
cut of 2026-08-01, the reading being the consumer's, and the property holds either
way because it is a property of what is written.

**The `load` event carries the diagnostic elections of its load, each by
name.** A record has to declare the posture it was written in, per section
3.1: an election that stood and produced nothing and an election that was
never made are the same absence on disk, and the difference between them
is a fault and a configuration. Naming them at the bracket's opening puts
the declaration where a reader meets it before any event it governs, and
costs one event per run rather than one member per event. What it names
is each election individually and never a profile, for the drift reason
section 3.1 states.

**The tee's election is one of them and was left out.** The three the `load` event named
until 2026-08-25 were the readout, the field's depth, and the surprisal, each an
election about what the model reports. The tee's is an election about what leaves the
record for the state member, and the clause above reaches it unchanged: absent the
member, a tee that elected nothing and a tee that was never asked are the same absence
on disk. **From this act they are not**, the rule being written whole on every `load`
this crate authors, the deployment that declared none carrying the default rule
explicitly rather than carrying nothing. Absence means a record older than the member
and is read as the rule being unrecoverable, never as the default. **Without
it the record says what the model did and not what the agent's state was built from**,
which are different because the tee both selects which events cross and projects which
payload paths ride with them, per `weaver-coordinator-state-contract` section 2.

**Which loop composed the run, and whether the state member stood, are two more and were
left out.** Both decide what a record is a record of and neither is an election about
what the model reports. The loop is the party that assembles every prompt the model
sees. The deployed loop is the wire file laid in the agent's loop folder, run behind the
coordinator loop's relay, per `weaver-coordinator-Spec` section 2.5. Historical records
may instead name a file read by the Python worker, retired on 2026-10-20 (#180). Two
loops assemble different prompts from one declaration, so two records that do not say
which loop composed them cannot be compared, and a reissue whose loop injects the
session's past is not byte-comparable with a source whose loop did not, which is the
finding of 2026-09-03 on issues #381 and #382. The state member's standing is the same
shape one leg over: admin elects it from where a binary sits on disk, per issue #381,
and no record said whether it stood, so a record taken with the member standing and one
taken without are not comparable either. **From this act the `load` event names both**,
the loop by the binary that ran it, with the wire file's path and digest where a serving
run composes with a laid loop (a diagnostic run composes none and authors no `load`),
and the member not by that election but by whether its end arrived on the enter, which
is the coordinator loop's own knowledge whatever admin decided from. **The loop's
settings are one more such fact**, on the operator's ruling of 2026-10-02 on issue #1:
the loop's opinions are the operator's to set in the declaration's `[state-management]`
table, per `weaver-agent-PRD` section 5.5, so two records run under different settings
are records of different loops. The `load` event carries every setting's value in
effect, the declared value or the compiled default it fell back to, and the act that
lands the table shapes the member.

**The store the member stands on is a third such fact, as of 2026-09-04.** Per
`weaver-state-PRD` section 4 the engine is the deployment's election, changing only
across the load boundary. What a record was built into decides what can be asked of it
later, so the `load` event names the engine, resolved as the enter carried it. **The
leave reads the boundary back**: the coordinator loop reads the member's grant surface,
its room's owner and mode, through the member at the enter and again at the leave, and
the `unload` event carries the reading as unchanged, varied, or unreadable, the envelope
the confirm drivers already carry for the engine libraries. A grant surface that varied
inside a session is a boundary move the record carries and never absorbs, and one
unreadable at the close is said to be so rather than reported unchanged. Absence means a
record older than the act and is read as those facts being unrecoverable, never as a
default. The record then says what the agent's prompts were built by and what its state
was built into, which the elections alone could not. **The `load` event names its
lineage and its stack as of 2026-09-04**, the lineage reshaped on the operator's rulings
of 2026-10-02 on #58, which retire the record restore of issue #432. Where the load
restores a save point it names the save point by digest, the run, sequence and last turn
it covers, whether it was named at a restore, where the load plays on from a replay the
source's session and the run and turn of its cut, and, apart from the lineage and
whether or not a save point stands, where the agent's last run did not end in a clean
unload, or was forced to end and its leave save point could not be taken, that run and
the reason, so a resume and a branch each say what they came from, and every load names
the digests of the organ binaries that ran it, keyed by name, so a record is sufficient
for its own conditions and the experiment deposits stop being where the stack is
remembered. The record is the canonical form and a save point is a cache of what its
replay produces, so the load event is where the conditions and the lineage of a
session's state are read.

**The record says who changed the agent**, on the operator's rulings of 2026-10-03 on
#50 and #63. The constitution, what shapes what happens inside the agent, is the
declaration and the facts above, and it is the tuple. No file of the agent's names who
may read it from outside: the record's one reader on the agent's machine is the
weaver-admin service, which carries it to Weaver Web (`weaver-admin-operator-contract`
section 8.5), so the boundary file and the `load` event's digest of it retired on the
operator's approval of 2026-12-17. A verb that changes the agent, a load, an unload or a
stop that closes a turn, is recorded with its cause, the uid sudo reports, and which
person asked is WeaverWeb's record and never this one. The coordinator loop writes all
of it from facts admin hands over, and activity that changes nothing in the agent stays
in admin's operations log.
`weaver-trace-Spec` section 3 carries the members.

**The prompt is not such a fact, because it is state**, on the operator's ruling of
2026-10-06 (#1), which supersedes the ruling of 2026-10-02 that made it a file the load
was given. The system prompt enters state management through admin's `seed` verb, on
the operator's ruling of 2026-12-02 (`weaver-admin-Spec`), and is held by the member, so
the record of which prompt was in force is the turnless `message.system` event the
coordinator loop authors in the seed's run, where the prompt entered, and a save point
carries it. A load authors no prefix, on the operator's
ruling of 2026-10-06 (later, #1) that a session's trace and the state it loaded from are
not tied together once the agent is unloaded, but for one tie since his ruling of
2026-12-29: a pack of old traces names the save point it ends at, and the agent keeps
that one, and records its seating as the `recall` of
the identity ask beside the lineage the `load` event names, so a reader of one run
reaches the prefix through the save point the run started from. The `load` event names
the declaration by digest and no prompt. Absence means a record older than the act and
is read as the digest being unrecoverable, never as a default. `weaver-trace-Spec`
section 3 carries the member.

**A replay under the wrong projection does not fail.** It lands, the loop asks,
an answer comes back, and what the run produces is a plausible replay of a
session that never happened. That is the shape this charter's own section 3.1
argues against, and it is why the tee's election belongs at the bracket's
opening beside the other three rather than in the deployment's memory.

**The record carries the rule and not the outcome.** Which events a rule took
is derivable from it, and this charter has already weighed one member per event
against one event per run and taken the second. **It is enough because
the tee to state never sheds single events**: where the member does not keep up, the
tee detaches whole (`weaver-trace-Spec`, "The tee never blocks the turn path"), and
`tee_lost_at` names the first event it did not carry. So up to that event, elected means
handed over. It does not mean taken in: what state had not read when it ended is not
marked, and whether that needs a mark is not settled here. An act that let the tee shed
would owe a mark on each event that crossed.

The bracket is defined here beside the run field deliberately. A run label that
could be stamped without the events existing to verify it against would be an
assertion with nothing behind it, which is the shape of every defect in the previous
tree's attribute vocabulary.

**A run edge is authored, not inferred.** Its boundaries are known at the moment
each bracket event is written, because nothing else writes a boundary and the
envelope's run field is the only place one is recorded. No consumer reconstructs a
run by range analysis.

**A `turn.closed` payload states which kind of close it was.** A clean close carries
its reply: none, a decode of the pass by index, or the loop's own text, by digest and,
up to the Spec's bound, whole. A stopped close carries the stop reason in place of one,
authored by the coordinator loop when the abort of `weaver-admin-coordinator-contract`
section 3's stop exchange lands. Every open has a close and the close says which kind it
was, so a reader never infers an abort from an absence. This adds a field to one payload
shape and no kind to the set, and it edits this charter and the contract in the same
act, per the rule of this section. **A generation cut at the turn's token
limit closes clean**, stated with the `Length` finish of 2026-08-19: the
turn ran to its own end and the bracket closed whole, the cut being a fact
about the generation that `model.output.finish` carries and the answered
close may surface as `finish: "length"` per the world contract. A generation
the SPU stopped at the context's capacity closes clean the same way, `model.output`
reading `finish` `stopped` with its `resident` and `capacity` beside it, and the
answered close surfaces `finish: "capacity"` (the operator's ruling of
2026-12-02), derived from those three, `resident` reaching `capacity` with the
terminator counted, and the turn's clean `turn.closed`. The stopped close stays
reserved for the aborts, the stop directive's, a
fault's, as of 2026-08-22 a refusal's, and as of the lifecycle act of
2026-10-09 an unload's, `reason: unload`, only where the unload ended the
turn, one that finished during an unload closing clean, and a tool call the unload
interrupted completing `by: unload`, so the kinds of ending never share a spelling.

**A turn the loop refused, or whose pass broke, closes `Stopped { reason: loop }`**, on
the operator's answer of 2026-12-02: the end of a turn is the loop's to declare, so a
loop's refusal is a stop of its own, keeping service, and a break is that stop preceded
by a `fault` of the case `loop_broken`, keeping service too: the run goes on, with
no second `load`, under a fresh copy of the loop. Where that copy does not start, a
`loop_not_started` says so, the run stands without a loop, and the next message tries
again. Where a leave is held, none is started. The loop of a load that does not start is
the same fault, and that load is refused. **A pass that had already halted
keeps its halt's close** when it then breaks, a directive's stop or a fault's, with the
`loop_broken` fault directly before it, so a broken pass has one required close
(`weaver-types-Spec` section 4).

**`loop.ask` is the twenty-seventh**, on the operator's ruling of 2026-12-02: "Each ask
writes an event with its name and what it returned." It is authored inside the pass's
turn for every ask the coordinator loop answers, after the ask's own events, so a reader
walks a pass ask by ask without the loop's code. `weaver-trace-Spec` section 3 holds its
shape.

**`state.write` is the twenty-eighth**, on the planning seat's acceptance of 2026-12-03
of act 4's plan, the loop contract's version 3 (`weaver-coordinator-loop-contract` section
2.2). A loop puts a value into state only through the record, since state is built from
the tee, and `loop.ask` crosses the tee by the election like any kind: a value riding it
would reach state only where an operator elected `loop.ask`'s paths, and then every
other ask's value would reach state beside it. So the write is a record of its own, the
key and the value whole, authored before the write's `loop.ask`, and the tee carries it
whole under every election (section 11). Its value is bounded below every line it
crosses, so no form of it is ever a digest, and a save point carries it as it carries
every held event.

**`admin.act` is the twenty-ninth**, on the operator's word of 2026-12-11 that every
admin act on an agent writes a timed record to that agent's trace, so an operator sees
how long each act took. Admin composes the record and the coordinator loop authors it:
admin queues each act's record in the agent's territory when the act ends, and hands the
oldest queued records, at most 256, to the worker at each serving or seeding enter,
which authors one `admin.act` per record directly after
`load` (`weaver-trace-Spec` section 3, `weaver-admin-Spec` section 8), and it never
crosses the tee into state, whatever the election, so the agent's loop never reads
admin's record of it. The coordinator loop stays
the record's single writer, as it is of the `cause` admin hands it at every load and
unload, and admin still links no trace crate. `weaver-trace-Spec` section 3 holds its
shape.

**A turn ended by a seam refusal gains its own stop reason**, per the
operator's ruling on the refusal class. The close had two reasons and a
refused turn matched neither, so it ended under a reason that could only
misreport what ended it. **The close and the refusal event are two records
of two facts rather than one fact twice**, which is the division `fault`
already runs on: the close says the bracket ended and which kind of ending
it was, the event says what happened, and neither is recoverable from the
other. A reader walking brackets needs the first and a reader diagnosing
needs the second.

**`elision` joins the kind set, twentieth, and the record grows where the
state shrinks.** Per `weaver-spu-PRD` section 13.13 as chartered
2026-08-22. The coordinator loop names a span of the SPU's resident sequence, the
SPU makes it absent, and this record gains one event carrying the span that
was elided beside the resident counts either side.

**The span is on the event because the counts cannot stand in for it.** A
flush is fully described by what it leaves, its outcome being a prefix. An
elision removes an interior, so two elisions reporting identical counts can
have removed different positions and left different sequences. **An edit
that does not say where it fell is not replayable**, and the replay below is
this crate's own promise rather than a convenience.

**Nothing is removed from a record, and this is the act that could have
looked like an exception.** The state is a distillation of the record and
is never stored back into it, per section 3.2, and an elision edits the
distillation. What reaches this crate is the fact that it happened and its
extent. **A reader of a trace can therefore see what the model no longer
held**, which a reader of the state cannot, and that asymmetry is the
elision's whole accountability.

**A consumer reconstructing what the model held replays the edits.** The
accumulation of section 3.2 runs from the identity prefix through the
recorded contributions, and it now meets a second kind of edit beside the
flush: a contribution recorded before an elision that covered it was in the
model's context and then was not. **An accumulation that ignores the edits
reconstructs a context no generation ever ran against**, which was true of
the flush already and is easier to trip over here, an elision leaving no
gap in the sequence it edits. **The replay consumes the recorded
coordinates**: the elision event names the span it removed, and a consumer
applies it at those positions rather than inferring an extent from a
difference of counts.

**`refusal` joins the kind set, twenty-first, and it is one kind for every
seam.** Per the operator's ruling of 2026-08-22. A typed refusal crossing
any seam of this program reaches the record here: which ask was refused,
which seam answered, and the seam's own case with the values it carries.

**The ask is named rather than reproduced, and a value rides it only where
no other event holds that value.** A refused flush's cut, a refused
elision's span, and a refused append's sampling set and bound
(`weaver-spu-Spec` section 8) reach no other kind, so they ride. An open's
messages, an append's delta, and a cancel's turn each reach the record
under kinds of their own before the exchange, so the refusal names them
and reproduces none. A refused re-feed's inputs are its recorded
generation's, inside the span the replay's `recall` names. **This
charter's own refusal of derived quantities is the reason**, one fact in
two places being the defect rather than the redundancy being a safety.

**It is not the `fault` kind and the distinction is the contracts' own.** A
refusal is an answerable ask that was wrong, and the party that refused is
well. `fault` says an organ is not well. Clerking a refusal as a fault would
report a healthy session as unwell, which is the misreport the seam
contracts already refuse in their own words, and it would put the record's
consumers on the wrong remediation.

**And it is not a member of the kind that was refused.** One kind meaning
both an operation that happened and one that did not is an overloading a
reader disambiguates on every read, so `elision` says a span went and
`refusal` says a span was turned away.

**The payload is the organ's, carried opaque.** A refusal is produced by the
party that refused, so it splices, per the custody rule of 2026-08-11 that
already governs `fault`. What makes it typed rather than free-form is that
its shape is the floor's: `weaver-types` declares the record and each seam's
case, so a consumer dispatches on a declared type rather than parsing prose.
**This crate neither knows nor versions the seam vocabularies**, which is
what its own no-dependency rule requires and what a typed payload declared
here would have broken.

### 3.2 The payload shapes the token workflow settles

Six of the fifteen kinds the set held at the time carried no chartered
shape, and this subsection settles four of them on the token workflow's
acts of 2026-08-02: `fault` and the three `model.*` kinds. **The fifteen is
the count of that date and not of this document**. The tool bracket's two came with
the tool workflow and are stated at the end of this subsection. What follows is content
and its obligations, which is this document's level. How any of it is
represented is the Spec's.

**`fault` carries the floor's report and this crate defines no second shape.**
`fault-report` is `weaver-types`' definition as of the gate act, one shape for
every reporting seam because what an organ hands the coordinator loop is the same fact
whichever socket carried it. The case set behind it closed the same day across
all three organs, `weaver-spu-PRD` section 13.10, `weaver-gate-PRD` section
13.4, and `weaver-coordinator-PRD` section 5, so this payload is elected against a
closed enumeration rather than a guess. Which subsystem raised it is the
envelope's field and is not repeated in the payload. A fault the worker does
not survive is not this kind, per the contracts, because the party that would
report it is the one that died.

**`model.request` also carries the bound the generation ran under**, per the
ruling of 2026-08-21 on issue #258: the token bound the generation carried
and the stop condition in force, recorded as the sampling values are
(`weaver-spu-Spec` section 8, on the operator's ruling of 2026-11-11). **A
`finish` of `length` is otherwise unreproducible from the record**, because
the bound that produced it is sent by the loop and held nowhere else a
consumer can read, and a re-feed that does not know where the cut fell
observes a generation the run never had. The stop token set travels for the
same reason and closes the same kind of gap: a generation ending on a stop
token is explained by a set the record did not hold.

**`model.request` carries what the model was asked this turn, the turn's rendered
contribution, per the operator's ruling of 2026-08-12.** The turn's delta as the family
library rendered it, the identity of the template that produced it, and the sampling
values the generation carried, per `weaver-spu-PRD` section 13.8 and the operator's
ruling of 2026-11-11 that each event records them. The seam is append-only, so what the
model received grows each turn while only the delta crosses, and the full effective
context is what the record determines rather than what any one event stores: the
accumulation of the recorded contributions under their recorded template identities,
from the identity prefix the run opened under, which the seed's run recorded and the
load's lineage and `recall` name, per section 5. Recording the full
effective prompt per turn would store a derived quantity the record already determines,
one fact in two places, and would grow the account by the square of the conversation,
the resend pathology the append-only seam exists to kill returning as record bloat. The
state is a distillation of the record and is never stored back into it. The rendered
form is here rather than nowhere because of the end-to-end requirement of 2026-08-02:
each model carries its own template, so the turn's contribution exists twice, as the
canonical messages this crate's message kinds hold and as the rendered piece the model
was given, and a record holding only the first forces a replay to re-render through a
template that may have changed since, which observes a forward pass that never happened.
Recording both, with the measurement's token identifiers carrying the exact
tokenization, is what makes apex section 8's rule that tokenization is reproducible from
what is recorded true rather than hopeful. Two conditions ride the ruling, named rather
than slid past. The accumulation reading holds while every operation that moves the
resident context is recorded. **The flush's condition fired 2026-08-19 and was
honored**: the context-management act exposed the flush at the seat and added its event
to the kind set through the front door in the same act, exactly as this sentence
required. The reading therefore survives a flush by the event itself: a reader or a
replay meeting `flush` resets its accumulation to the identity prefix, the payload's
resident counts confirming the reset, so no later turn can be read against pre-flush
context. And a replay's identity prefix is the record's own since the ruling of
2026-09-04: the store preloaded from the record answers the identity ask at the replayed
run's opening, the prefix having crossed the tee whole under every election, so the
record's sufficiency for replay no longer leans on the configuration, and the open
question this ruling once named closes.

**`model.output` carries the emission verbatim, before any parse.** The
model's own family-styled output, the reasoning blocks and channel markers
and tool-call markers exactly as emitted, and how the generation ended:
completed by the model's own stop, stopped from outside mid-stream, or cut
at the turn's token limit, the third case added 2026-08-19 because a cap
that reported itself complete put an ambiguity in the one record whose
reason for existing is that it never lies. **The record holds both layers
and never flattens one into the other:** this payload is the verbatim
reality and the message
kinds hold the canonical parse of it, with the family parsers as the recorded
bridge between them, which is the outbound half of the same end-to-end
requirement. A record that kept only the parse could not answer what the
model said, and one that kept only the verbatim would make every consumer a
parser of every family.

**An attempted call the parse could not recover is its own fact, beside both layers**,
on the operator's ruling of 2026-10-13 on #31. A malformed call happens for one of two
reasons, the model emitted correctly and the parse was wrong, or the model emitted
wrongly, and the remedies differ and cannot be told apart until it happens. So the
record carries what tells them apart: the fragment as the model wrote it, the parse's
reason for refusing it, and the family grammar that judged it, by family and by the
markers it scanned with. The verbatim emission alone is not enough, a reader of it
having to re-run a parser the record does not name to learn what was refused and why.
**It is never operated past unmarked**: the canonical parse keeps the fragment as
written, marked as an unrecovered call, so the message kinds and this kind agree on
what the model said. What the loop does about it, a regeneration, a stop, or another
remediation, is a loop operation and never the SPU's, designed under state management
(#1) on the operator's ruling of 2026-10-13, per `weaver-coordinator-Spec` section 6.1.
Systems working on the record, WeaverWeb and analysis among them, alert on it.

**It carries the session's two counts beside them: `resident`, the count as
this generation closed, and `capacity`, the ceiling the load resolved.** The
closing count includes the turn terminator, per `weaver-types-Spec` section 4.4
as of 2026-08-19, because it is taken after the terminator lands, one token, per
`weaver-spu-Spec` section 4 as of 2026-09-05, and
the measurement's token identifiers beside it are the turn's rather than the
session's, the input the turn's delta with the identity prefix outside it and
the output the drawn tokens with the terminator outside them, per that Spec's
section 6. A reader deriving where a generation's first draw sat subtracts the
drawn tokens and the terminator from the closing count, and a reader adding
the delta to the previous closing count is wrong on the first generation by the
prefix, which no delta carries and no measurement member counts. The
pair is the overflow refusal's exactly, the two numbers that refusal names
after the wall. **It is not the flush's pair and the difference is worth
holding**, because both sections speak of resident counts and a reader who
merged them would look for a capacity the flush does not carry: `flush`
records `resident_before` and `resident_after`, two counts of the same
quantity bracketing one cut, where this payload records one count and the
ceiling it is measured against. What the two have in common is the occasion
rather than the shape. A generation moves the resident context exactly as a
flush does, and the accumulation ruling above holds only while every
operation that moves it is recorded. The counts are what make the accumulation checkable
rather than merely reconstructible, and the difference is the whole reason to spend two
integers on it. Neither is recoverable from the events around them.
Reconstructing the resident count means re-tokenizing every recorded
contribution through the template that rendered it, which needs the artifact
in hand and answers only where the artifact still exists. The capacity is
worse and is why it is named here rather than left implied: it is the load's
resolved ceiling and no turn states it, so no accumulation over the other
events reaches it at all, and recording it in this payload is the only place
a reader learns it.

**This does not reopen the derived-quantity refusal above, and the
distinction is exact.** What that ruling refused was recording the full
effective prompt, a quantity the record determines and whose storage grows
by the square of the conversation. Two integers per generation grow by the
turn and are a reading rather than a restatement: the number the decoder
held, as it held it, which no accumulation over the record can confirm
without repeating the tokenization the measurement already performed. The
refusal was of bloat and duplication, and neither reaches a count.

**The forcing case is an analysis that must place a turn in the context.**
An agent asked in a late turn for a fact stated in an early one is answering
either from resident context or from custody, and which of the two it was is
the finding, not a detail. Without the counts, the record dates a turn
relative to a flush and no closer, so two probes at opposite ends of a full
context read identically, and any comparison whose treatment shortens the
context cannot separate the mechanism from the length. **A reading taken at
the seam and not written down cannot be recovered from the finished record**,
which is the property this crate exists to prevent and is why the pair lands
now rather than when an experiment wants it.

**`model.measurement` carries the instrument readings, and its field list is
section 3.1's row as this act corrects it.** The row loses the sampler
parameters, which move to the request above because an input to a decode is
part of what was asked, and gains the surprisals and the decode timings, which
were readings the row had never named. **The row separates the
readings that carry an election from those that do not, as of
2026-08-21**: the surprisals and the residual reductions are produced where
their elections stand, while the entropies and the perplexity carry no
election and are produced wherever a distribution was read. **Carrying no
election is not the same as always present**, a backend serving no
distribution measuring nothing and the generation still answering, per
`weaver-spu-Spec` section 6. What this
subsection adds is the producing obligations that make those readings
trustworthy, stated as content because a reading
produced wrongly is not the same fact recorded imperfectly. The per-token
signals are computed against the pre-sampler distribution, because a signal
taken after the sampler measures the sampler. They are positionally paired
with the token identifiers, so a consumer joins by position rather than by
inference. And an unproduced reading is absent rather than zero, because an
empty vector and a confident model are different facts and a zero that means
neither is the silently partial account this charter forbids everywhere else.
The residual reductions appear exactly when the residency was admitted with
readout elected, per `weaver-spu-PRD` section 13.7, and a tap that failed
while elected is a fault rather than an absence. **They arrive with the two
counts that describe them**, how many layers a forward folded and how many
forwards were folded, because figures alone leave a consumer deriving the
shape from the token count and an election that taps a subset would make that
derivation wrong without making it wrong visibly. A reading whose
decomposition depends on a fact outside the record is a reading this charter
cannot claim is joinable by position.

**The tool bracket carries the call and its outcome.** `tool.call.started` carries
`name` and `arguments`, as the family's parse recovered them from the emission.
`tool.call.completed` carries the outcome under `outcome`, one of four: `result` with the
tool's `content`, `refused` with the `reason` nothing ran, `errored` with the `detail` of
the machinery that failed, and `killed` with `by`, what ended the call, and `partial`,
the output drained before it or `null`.

## 4. What producing the trace requires

### 4.1 Open

The sink is connected by `weaver-admin` under root, the role's principal: admin's start
step connects to the weaver-admin service's socket under the purpose `intake`, per
`weaver-admin-Spec` section 5, and the connected socket is passed to a worker that has
held the agent uid from its first instruction, because admin's start step drops before
the exec and there is no drop of the worker's to order, per
`weaver-admin-coordinator-contract` section 2. The receiving uid confers nothing either
way: a descriptor crossing a Unix socket is a capability and the kernel rechecks no
permission at receipt. `weaver-admin` resolves which session is being loaded. The
coordinator loop never learns a path, and the service sends it nothing on the sink but
the two flow lines of `weaver-admin-coordinator-contract` section 5, so the agent cannot
read its record back.

**Every run begins empty.** The working structure starts with nothing, the run's
first authored event is its `load`, and the stream continues into the intake admin
connected for the run. There is no resume path, per the cut of 2026-08-01, no projection
of prior history, and no reconstruction from anything, the enter cell of
`weaver-admin-PRD` section 10 holding what continuity may later become.

**This crate's write surface accepts descriptors, never paths.** That is the API
consequence of the custody model, and stating it here is what makes custody
expressible rather than merely intended. A crate that offers a path-taking write
function offers a way around the boundary, and the previous tree carried exactly
that: a trace-root resolver with zero production callers whose layout described a
path no artifact ever used, while the security invariant three other documents
cited was specified against it.

Every descriptor this crate writes through is close-on-exec, which keeps tool
subprocesses from inheriting a writable handle. The sink is a connected socket, which
has no seek to forbid, so no append-only flag is owed.

**Close-on-exec does not travel.** It rides the descriptor rather than the open file
description, so it does not cross a Unix socket, and the receiving call is the only
place it can be supplied. `weaver-admin` cannot confer it on a descriptor it hands
over. The coordinator loop supplies it at the receive, and
`weaver-admin-coordinator-contract` section 5 holds that.

**What is pinnable at compile time is the shape and not the flag.** A behavior on
the receive path is not a type property, so no pin reaches the flag. What a pin
does reach is one receive site, taking no flag argument, returning a handle the rest
of the crate cannot construct another way. The flag itself takes the
perturbation-verified test of apex section 11, and the test is confirmed by watching
it fail when the flag is removed.

### 4.2 Update

One emission per event, and one emission reaches two sinks. The order is fixed and
is not an implementation detail, because the failure it prevents is a working
structure holding an event the stream never received:

1. the coordinator loop submits an authored event,
2. this crate admits it or refuses it with a typed failure,
3. an admitted event is assigned its sequence and rendered to canonical bytes once,
4. that one rendering fans out, appended to the working structure and handed to
   the stream writer in the same act.

**Refusal sits at admission, ahead of the fan-out.** An event that fails validation
reaches neither sink and an event that passes reaches both, so there is no state in
which one materialization holds what the other refused. What the recorder may judge
is bounded by section 3, reaching the envelope binding and the octet well-formedness
and never the interior of a payload.

**The working structure lands first and is the acknowledgment.** It is in-process
memory and the sink is not, so the append completes and the turn proceeds while
the stream write is still in flight. Reads are served at memory latency and the
stream trails. This is a trade the architecture makes deliberately rather than a gap
in it.

**The stream trails by the depth of the write queue.** Process death forfeits
whatever the writer had not yet handed to the sink. While the service reads the
intake as fast as the worker writes, that tail is effectively one event. Where the
service's buffer is full and it stops reading the worker, the queue is deeper and so
is the loss. **The bound is a property of the deployment, not of this crate.** This
crate offers no policy field to tune it and no flush cadence to elect, because a
periodic flush is an interruption on a path whose purpose is to never have one. What
happens under sustained pressure is the full-buffer setting of
`weaver-admin-operator-contract` sections 8.5.2 and 8.5.4, which Weaver Web owns and
the agent obeys, and nothing here widens it.

**Past the writer, a line lives in RAM until Weaver Web takes it.** No copy of the
record stands on the agent's disk, so every line the worker has written and Weaver
Web has not yet taken is lost where the weaver-admin service stops or dies or the
machine loses power, per `weaver-admin-operator-contract` section 8.5.5. That loss is
the service's and not this crate's, and Weaver Web sees it as a new instance whose
feed begins again.

**What reaches the sink is whole.** The writer hands the sink complete events and
never a partial one, so a consumer's account truncates at an event boundary rather
than holding a corrupted middle.

The three states of the commit boundary describe where an event sits in that
fan-out. **Committed** has been handed to the sink and has left the agent: the
service holds it until Weaver Web takes it. **Pending** has been admitted and appended
and is still in the writer's queue, so it is the loss window, whose depth the deployment
sets rather than an election. **Failed** is a stream write that errored against a live
process, and it is surfaced.

**Silent shed is forbidden while the process lives.** A stream write that fails
under a running process is named and surfaced and never swallowed, because the
process is there to report it. A tail lost to process death is a different failure,
unreportable by the thing that died, and the account must not present the two as
one. A trace is measurement data, and a silently partial account does not produce a
gap a reader can see. It produces a coherent account of a session that did not
happen.

**The turn path waits on the sink only under the service's `hold` setting.** The
coordinator loop reads the working structure in RAM. The stream write runs off the hot
path, and a failing sink never slows the interior read. The two are failure-isolated.
**A turn waits on the record at two points and no others**: before it begins, while the
service holds the agent (`hold` until `go`), and inside it, at a record's submit, only
where the service has stopped reading past its full buffer and the recorder's queue has
filled behind it (`weaver-trace-Spec` section 6; `weaver-coordinator-Spec` section 4).
Both arise under the `hold` setting alone: under `mark_gap` the service never holds and
never stops reading, and no turn waits (`weaver-admin-operator-contract` section 8.5.2).

**Canonical form is one mechanism, used everywhere.** Integer fields that can exceed
the double-safe range serialize as decimal strings. Nanosecond values exceed it by
roughly two hundred times, so a reader parsing them as doubles gets a silently
different number with no error and no way back. The previous tree got this right in
its record and wrong in its span export, which is what happens when two artifacts
carry the same field under two rules.

**The reason is resolution, not overflow.** Read as overflow avoidance the rule
looks like defensive rounding, and the natural response is to store fewer digits.
That response destroys the measurement. The monotonic clock resolves to nanoseconds
with a microsecond floor because the coordinator loop runs orders of magnitude faster
than the decoder, which pays network-class millisecond latency, and local latency is the
reason the model was brought next to the services in the first place. A record that
cannot resolve finer than the fastest thing it measures makes that advantage
invisible. This is systems-architecture timing, not network timing, and the decimal
string exists to carry the digits rather than to dodge an exception.

### 4.3 Drain

A run ends at unload or at process death. At unload the writer's queue is drained,
so a left answer on the coordination seam means everything admitted reached the
sink, per `weaver-admin-coordinator-contract` section 4. At process death the queue's
tail is forfeited, per section 4.2, and nothing drains it.

That is the whole of maintenance since the cut of 2026-08-01. There is no
finalization, no checksum, and no manifest, because the program owns no artifact to
finalize: what shape the account takes at rest, how it is stored, indexed or kept, is
Weaver Web's business past the sink. `session.closed` is content, authored by the
coordinator loop like every other event, and the stream simply ends where the session
did.

## 5. Instrumentation

**The trace carries no recording level, and the recorder filters nothing.** Per the
human's ruling of 2026-08-02: whatever the agent produces reaches the record, and
what an operator elects at load is what the program *does* rather than what it
writes down. There is no floor and no ceiling here, because those named a filter
between the working structure and the stream, and the stream is a copy of the
working structure rather than a selection from it.

**The ruling follows the one that placed durability with the operator.** The cut of
2026-08-01 ended this program's obligation at the tee and left retention to the
party that owns the storage. A recording level is that same decision taken one
layer earlier, the program choosing what an operator is permitted to keep before
the operator chooses what to keep. Removing it is the durable-record ruling read
consistently rather than a new position.

**Elections live at the source, and the residual readout is the reference case.**
It is elected per agent in the config file, read at load, fixed for the life of the
run, and what it changes is what the SPU computes. When it is on, the reductions
exist and are recorded. When it is off, there are none to record. That is the shape
every instrumentation election takes: it governs production, and production governs
the record.

**What this dissolves is an ambiguity rather than only a mechanism.** An earlier
version of this section had the coordinator loop author each run's level into the run's
own events, because elected brevity and silent loss otherwise looked identical to a
consumer. With no level to elect, anything missing from an account is loss, which
is a stronger property than a reader consulting a recorded level to interpret a
gap.

**Two consequences follow, both improvements.** Every run is replayable, because
the token identifiers apex section 8 rests replay on are in every run's
measurement payload rather than in an elected subset, with the sampling
parameters in the same turn's request payload since the trace act of
2026-08-02, per section 3.1. And every record
names the model that served it, along with its weights hash, which closes the cell
`weaver-spu-PRD` section 10 held open on the premise that a floor run named
neither.

**The cost is stated rather than prevented.** Measurement payloads are per-token,
so every run grows the working structure at the rate an elected run grew it before,
and RAM is the one thing an operator cannot reclaim downstream. The lever is the
production election, which is the honest place for a lever: not producing a
measurement is cheaper than producing and discarding it, and discarding it after
the fact is the operator's to do on the operator's own compute.

**The record sorts into three tiers, and what sorts a member is which
arrangement needs it rather than what it costs.** Per the operator's rulings
of 2026-08-21 on issue #258. The first tier is apex section 8's enumeration
for deterministic re-feed, read rather than designed here: input token
identifiers, output token identifiers, model identity and weights hash,
sampling parameters, and the prompt-block partition. The second is
navigation. The third is diagnostic, elected at the source per section 5's
own rule and produced only while its election stands. **No tier is a
recording level and none reaches the recorder,** which still filters
nothing: a tier names why a member is produced, and production governs the
record exactly as it did before this sort.

**Navigation is a tier because aiming an instrumented run is work the
ordinary record has to do.** The diagnostic cycle starts from a failure in a
run that carried no election, so the trace of that run is what says which
turn deserves reloading with the field on. Entropy across position is what
says it. The tier's members are recoverable by a re-feed rather than lost
without them, so what carrying them buys is the aiming step, and what
dropping them costs is a forward pass over the whole run before the search
can begin. Decode timings sit in the tier for a different reason: a splice
win is priced by paired timings across two arms, and a member that could be
absent from one arm prices nothing.

**The identity prefix is recorded where it enters, as the message it is.**
Section 3.2 determines the full effective context by accumulating the
recorded contributions from the identity prefix, and before the act of
2026-09-04 that prefix lived in the configuration alone, so a consumer handed
the record could not perform the accumulation this charter promises. **The
remedy is a contribution rather than a new shape.** The prefix is a system
message and section 3.1 already carries `message.system`, so the prefix is
written as the kind it is, turnless, through the coordinator loop's identity door: on
the operator's ruling of 2026-12-02 the prompt enters the agent's state through
admin's `seed` verb, as the turnless `message.system` of a run under the
`Seeding` binding, and that event is the prefix's one appearance on the trace.
**A load records its seating and not the text**,
on the operator's
ruling of 2026-10-06 (later, #1) that a session's trace and the state it loaded from are
not tied together once the agent is unloaded, but for one tie since his ruling of
2026-12-29: a pack of old traces names the save point it ends at, and the agent keeps
that one: the `load` event's lineage names the save point the
session started from, the `recall` of the identity ask names the events the
member handed back, and the text stands in that save point and in its seed's
run. This retires the rule of 2026-09-04 that each run's record carries its
own prefix text. The accumulation for a run that seated a prefix starts from
what the lineage and the recall name, reached through the save point. The
event belongs to no turn, on the precedent the classify pair set, because a
prefix precedes every turn of every residency that seats it, and the assembled
structure takes it from the record as the prefix and never as a message, so
a recorded prefix enters no later prompt twice.

**It is recorded as text rather than as token identifiers.** Apex section 8
asks for tokenization reproducible from what is recorded rather than for the
tokens themselves, and the model identity, the weights hash, and the template
identity ride in every measurement already. The identifiers are the SPU's and
reach the record by the partition span `weaver-spu-Spec` section 6 names as
owed, which this act does not deliver and does not need.

**A measurement's input member is the turn's delta and not the generation's
input.** The distinction is this charter's own, per section 3.2: the seam is
append-only, only the delta crosses, and the effective context is what the
record determines rather than what any one event stores. It is stated here
because the member reads as apex section 8's first enumerated input to a
consumer who has not read that rule, and a driver feeding the delta where
the input belongs observes a forward pass that never happened. The remedy is
not to store the input per generation, which is the derived quantity section
3.2 refuses and would grow the account by the square of the conversation.
The input at any position is the seated prefix followed by every recorded
delta and output in order, and this act closes that chain by recording its
first link. **The member's name is owed a correction** in the crate that
renders it, which is where the name is declared.

**The surprisal's election joins the load's declaration**, per section
3.1's rule that each is named individually and none bundled. The reading it
governs is the SPU's to produce, so what this crate holds is the flag and
what the SPU holds is the consequence, which is the same division the field
and the readout already run on.

**Emission is required by no arrangement, and the training target is not an
arrangement.** Per the operator's ruling of 2026-08-21: apex section 9 puts
training out of scope entirely, so no arrangement of section 8 rests on the
record serving as a training corpus, and `model.output`'s emission is not
held by the first tier on that ground. What holds it instead is the
end-to-end requirement of 2026-08-02 already stated in section 3.2, the
model's own rendering being a different fact from the coordinator loop's canonical
message even where the two agree byte for byte. **Where they disagree the
disagreement is the finding**, so neither is dropped in favor of the other
and a divergence is filed rather than resolved by preferring one.

**What this sort rules, and where it landed.** The surprisal vector belongs
to no arrangement and is an election rather than a default, per the operator
of 2026-08-21, with a per-generation perplexity kept in navigation so a cold
record stays rankable without carrying a reading per position. **The
election landed in the act of this date that added it**, `weaver-spu-PRD`
section 13.12, which is where it had to land: that election is a member of the
SPU instruction and reaches this crate across two contracts, so every party
merged together rather than this charter ruling ahead of them. **The route is
per election rather than general**: the three the model reports ride the
instruction, and the tee's is a sibling of it on the enter payload, per
`weaver-types-Spec` section 4.

**The load's elections are four and the tier is the reason they are named
one by one.** A record whose posture is recoverable from itself is what
section 3.1's refusal of a profile name buys, and two of the four can be
absent while their subject is present: the surprisal, in every record written
before its election existed, and the tee's, in every record written before
2026-08-25. A consumer therefore reads the absence of the flag
as a record predating the election rather than as an election declined,
which is a distinction the flag's presence makes and its absence cannot.

## 6. What this crate guarantees

- Canonical byte form, one rule, all artifacts.
- A strictly increasing, gapless sequence over admitted events, **scoped to the
  run**. Session-wide order is the pair of admin's run reference and the sequence,
  assembled by the consumer, because the program holds nothing across a residency
  since the cut of 2026-08-01. The reference orders runs as the operator's clock
  saw them rather than as a monotonic sequence, per `weaver-admin-PRD` section
  10, so a consumer that needs strict order has it inside a run and calendar
  order between runs. The word monotonic is reserved in this charter for
  the clock of section 4.2. The sequence is the order and the clock is the
  instrument, and reading either for the other's job is an error the contract names
  explicitly.
- An explicit committed boundary, interrogable while the process lives: what was
  handed to the sink, what the queue still holds, and what failed. It is not a
  promise that nothing is lost, because section 4.2 forfeits the writer's queue to
  process death and bounds that queue by the deployment rather than by this crate, and
  a line past the sink lives in the service's RAM until Weaver Web takes it
  (`weaver-admin-operator-contract` section 8.5.5).
- Whole events to the sink, never a partial one, so a consumer's account truncates
  at an event boundary.
- One rendering, held and handed: the working structure and the stream carry the
  same canonical bytes, so no reconciliation between them exists to owe.
- Typed failure for every refusal. Nothing fails silently and nothing returns a
  partial result with a success status.
- **Additive evolution, so any vintage of the record reads under any later
  vocabulary.** Argued below, because the guarantee is the reason no version
  member is carried and a bullet cannot hold both.

**The record's compatibility is additive evolution, and that is why it carries
no version.** Apex section 3 makes a change to the durable event schema the
breaking change and names it the one version every consumer keys on, and apex
section 9 fixes how the schema moves in the meantime: versioned once, extending
additively, adding event kinds and payload shapes and not reshaping the ones
that stand. Those two are the whole compatibility model, and the consequence is
stated here rather than left to be discovered by whoever first reads an old
record. **While the schema only extends, a reader needs no version to key on**,
every vintage being the one schema met at a different moment. A reader that
finds a kind it does not know skips it, a reader that finds a payload member it
does not know ignores it, and neither changes what it makes of the records it
does know. What a reader may never do is let either decide a grouping, because
a grouping resting on what the reader failed to recognise is a wrong answer
rather than a missing one, and a wrong answer here is silent.

**Adding a member to an existing payload is extension and not reshaping**, and
the corpus has already done it: the measurement payload gained its layer and
forward counts in the act that closed the layer-count defect, beside the
figures already standing and displacing none. Reshaping is renaming a member,
changing its type, removing it, or changing what one already there means. The
line is drawn because adding a member feels smaller than adding a kind and is
the same operation seen from a reader's side.

**The guarantee runs both directions, and the second one is where the damage
lands.** The paragraph above covers an old reader meeting a new record. The
other case is a current reader meeting an old record, where the member it
expects is **absent**, and the two are not symmetric: ignoring something extra
costs a reader nothing, while a member it counted on and did not get is a hole
it has to do something about. So an added member is **optional at the read, and
the act that adds it says what its absence means**, on exactly the rule
`weaver-types-Spec` section 2 already runs for the declaration: absence is
never read as a default unless the document says a field may be absent and says
what the absence signifies. A reader may not reject a record for a member added
after it was written, that record being valid under the schema it was written
under and the schema being one.

**The absence must never be papered over by derivation**, which is the specific
error this project has already made once. The layer-count defect had a reader
recovering the layer count by dividing the norm array by the token count plus
one, an arithmetic that held only while every forward tapped every layer, and
the counts were added precisely so nothing had to infer it. A reader that meets
a record without those counts has one honest move, which is to say it does not
know, and one silent failure, which is to infer. **Deriving a missing member
from the members around it is the reshaping this section forbids, performed by
the reader instead of the writer**, and it turns an old record into a wrong
answer rather than a partial one.

**No version member is carried, and carrying one today would be the error apex
section 9 names.** A version whose only reader is unbuilt is a reserved slot,
and that section's own sentence has a data field reserving a slot as readily as
an interface does. So the mechanism for a break is stated rather than built:
**a breaking change to the durable event schema is an apex act, and the act
that breaks the schema is the act that adds the marker consumers key on.**
Until such an act every record is of the one schema, and a reader that skips
what it does not know reads any of them. This paragraph is the authority for
that claim and a divergence anywhere else is a defect against it, per G5.

What left this list on 2026-08-01, deliberately rather than by drift: exact
recreation, run integrity on read, mechanical validity on read, and the per-turn
hash. Each presupposed a program-owned record to read back, and the ruling recorded
at `weaver-admin-operator-contract` section 3 places the record with the operator.

## 7. The seam

The production seam is bound by `weaver-coordinator-trace-contract`: the two exchanges,
what each party supplies and guarantees, the ordering rule that admission precedes
the fan-out, the failure vocabulary, and the prohibitions on both sides. It is read
alongside this charter and neither is complete without the other.

The seam edge is declared once, by the crate that asks, which is the coordinator loop.
This charter points at the contract and does not restate the edge.

This section was a list of what the contract had to settle, written before the
contract existed. It is now a third partial copy of a document that says it better,
so it is a pointer instead.

## 8. What does not cross

**The stored span export.** Spans are derived on demand. There is no second
artifact.

**The reserved span kinds.** The previous tree retained sleep and reconciliation
kinds so its enum could keep parsing archived artifacts. There are no archived
artifacts here, so the reason does not transfer and the kinds do not cross. This is
consistent with the apex rule against carrying slots for designs not yet written,
and it is a different reason than that rule gives.

**The attribute-name vocabulary as a convention.** Typed payloads replace a module
of name constants that emitters were free to ignore.

**Post-hoc annotation by consumers.** The previous tree let its analysis crate write
spans into a finished trace after the run, which meant a reader could not assume
every span in an artifact came from the producing process. The coordinator loop is the
sole writer, and an analysis artifact is a separate file.

**Memory, in every form.** No consolidation events, no belief vocabulary, no
substrate. The event kinds that serve those exist when their emitters do.

**Redaction, at write time.** The recorder never filters, so it never scrubs. The
coordinator loop authors what it authors and the recorder never filters, so a recorder
that dropped or altered content because it judged the payload would have taken policy
the coordinator loop holds. There is no third
place on the write path where redaction could occur, so the record is raw by
construction rather than by an unmade decision. Scrubbing, if ever wanted, is a
formatter election on export and downstream of everything here. What an operator
does with a delivered artifact is theirs.

**Embeddings.** Nothing in the proto-stateful turn retrieves by similarity, so a vector
recorded here would have no consumer. A payload field whose only reader is unbuilt
is a reserved slot in data form, and the schema is where that rule is easiest to
break, because adding a field feels smaller than adding an interface. Embeddings
enter the record when something reads them.

## 9. Staged requirements

A staged requirement is recognized work with an entry condition that holds it out of
the current pass. It is written here rather than carried in conversation so that its
disposition is a decision made at ratification rather than a thing remembered. This
document is living, so an item leaves this section by being built rather than by
being rediscovered.

**This section is authoritative for staged work belonging to this crate.** A working
list of open items holds deferred work too, and the two placements need one of them
named. A staged requirement with a crate to belong to lives in that crate's charter,
because it travels with the crate and because a Spec is derived from the charter plus
its contracts and never from a working list. A working list holds what has no owner
yet, and an item moves into a charter the moment it acquires one. That list is never
ratified and shrinks toward empty, so work parked only there is work that evaporates.

**The in-RAM representation.** Whether the working structure holds canonical lines
parsed on read or typed events rendered to their line once, and how the loop's
sequential reads are served, are the Spec's, bounded by section 2.2: one canonical
structure, append-only, no second authoritative form and no mutation surface. The
relational engine this item used to stage, a hand-rolled typed query builder that
existed because `rusqlite` was ruled out on append-only grounds, dissolved under
the ruling of 2026-08-01: nothing chartered reads relationally, the loop's reads
are sequential, and a consumer wanting an index builds a derived view. Recall over
past runs, when the memory round takes it, is similarity through the SPU's encode
side over the NDJSON account rather than a relational query, per the proposed
reading the enter cell of `weaver-admin-PRD` section 10 carries. **Entry
condition:** the Spec pass.

**The weight of the previous durability implementation.** The previous tree's
`event_log.rs` is 2,773 lines carrying canonical byte encoding, payload hashing,
sequence-gap detection, a committed-versus-pending boundary, and commit-pressure
policy. The obligation it would be read against shrank under the cut of 2026-08-01,
so the examination is now whether anything beyond canonical encoding, the boundary,
and pressure surfacing survives at all. **Entry condition:** the Spec pass.

**Sink durability, owed.** State management's duty starts at the tap. Its residue
is the admitted material copied there, which the trace also carries. Whether that
line later lands at the sink belongs to this charter, not to the state-management
PRD. Past the sink the delivery and durability boundary is the service's, stated in
`weaver-admin-operator-contract` sections 8.5.2 and 8.5.5: a line is held in RAM until
Weaver Web reports it taken. The trace Spec owes the disposition of pending writes and
the response to sink failure across the admin handoff. Reason: the tap's consumer
cannot establish or own delivery after that crossing. This stages the trace obligation
and does not elect a new sink acknowledgment or persistence mechanism. **Entry
condition:** the trace Spec pass. Source: second State Management PRD review return of
2026-10-16, A5, carried by [state management PRD
v0.6](../state-management/state-management-primitives-prd-v0_6.md), FLOW-6.

## 10. Open ruling

**The interoperability target.** Spans are derived for tools that speak spans, and
the previous tree's format borrowed OTLP field names without being OTLP, then
carried a claim that a trivial converter could bridge them which turned out to be
untrue and unverified. Whether the derived view targets OTLP specifically, and what
conformance record backs that claim, is not settled here.

## 11. The tee

**The distillation surface is this crate's mechanism, because what is tee'd
is this crate's own rendering.** The canonical form of section 2 is rendered
once per event, and the tee is a second reader of that one rendering: the
recorder hands the same canonical JSON to the outbound stream, to the working
structure, and now to a selection whose output feeds the state seam under
`weaver-coordinator-state-contract`. The coordinator loop applies the tee as the sole
writer, per the custody rule of apex section 5.2, and this crate holds the
mechanism the way it holds every other: without policy.

**The tee selects and never computes**, per the operator's ruling of 2026-08-18. The
selection is per event and key-based: the envelope crosses whole on every distilled
event and is not electable, session, run, turn, kind, and sequence, so no election can
produce an unattributable row, and the election ranges over payload keys alone, named as
paths into the canonical JSON. An elected kind with no payload keys is a meaningful
election, presence itself being state. **Three events cross whole under every election:
the identity prefix**, the turnless `message.system` the seed's run authors, per
the operator's rulings of 2026-09-04 on issue #422, of 2026-10-06 (#1) and of
2026-12-02, **a restored message**, the
conversation a branch's run opened under, as of 2026-09-26 (#697), **and a state
write**, the value a loop put into state, as of the loop contract's version 3
(section 3.1), whose whole point is to reach the store. The prefix is the
session's first bounding and the store is its custodian from that ruling on, so an
election that could drop its payload could produce a session whose identity the store
never held and a replay that could not rebuild it. The exception is stated here because
the rule it excepts is stated here, and it stays selection: the prefix's payload crosses
as the record rendered it, and no election adds to or subtracts from it. Transformation
of what was selected is `weaver-state`'s work and decision about what it means is the
operator's loop's, and a tee that computed would smuggle the first into this crate.
**This charter declares no assertion node.** It argues the claim and Document Format
section 4 gives the declaration to the Spec, which declares
`trace-tee-selects-never-computes` at `weaver-trace-Spec` section 11, where the rule it
rests on is stated.

**The election is fixed at load and arrives with the declaration.** What the
operator elected is thereby a load condition the record carries like any
other. The default election is the envelope of every kind and nothing more,
so a deployment that elects nothing still distills the session's shape and
pays for no payload it never asked to keep.

**A miss costs nothing.** An event the election does not match is dropped at
the tee and the trace remains complete regardless, because the tee reads the
stream and never thins it. No account of the record, canonical, outbound, or
working, changes because a tee stands beside it, and an act that trimmed the
trace to what the tee keeps would have inverted the derivative and the
account.
