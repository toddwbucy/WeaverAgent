# weaver-state - PRD (crate charter)

**Status:** MERGED. In `main` and the source of truth.

**Date filed:** 2026-08-18
**Document ID:** `weaver-state-PRD`
**Parent:** `weaver-coordinator-PRD`
**Companion contract:** `weaver-coordinator-state-contract`, owed by the act that opens
the seam and named here so the seam cannot open without it.
**Editorial:** Per the Working Rules.
**Landing PR:** #58

---

## 1. What this crate is

`weaver-state` is the store primitive of state management. It stores what it
is handed, organizes what it stores, and serves what it is asked for, and it
does nothing else. The charter is the operator's ruling of 2026-08-18, and the
sentence is short enough to carry whole: the crate holds state, and the
management of state as it concerns context for the decoder belongs to the
harness and its loop, which today is the operator's loop.

**State management is the middle of three layers, and authority runs downward**, per
the operator's rulings of 2026-10-02 on issue #1 and `weaver-agent-PRD` section 2. The
trace is what happened. State management is what is supposed to happen, reconciled
with what did, built only from the tee and rebuildable from the trace. Memory is a
lossy compression of state, written only by sleep-cycle consolidation and out of scope.
Memory proposes and state enforces, and the trace outranks both. **This crate is one of
state management's two primitives, and a primitive is mechanics without motive**: a
contract and a proven connection to a database, which is this crate, beside a contract
and a proven connection to a classifier on the SPU,
`weaver-coordinator-spu-classify-contract`. Neither holds an opinion about what is stored,
how it is judged, or why. The operator's side is the schema, which is enforcement by
construction, what violates it having nowhere to land, and the loop, which is purpose.
**The loop is state management**, per apex section 5.5: the wire file laid in the
agent's loop folder, calling on this crate and on the classifier through the
coordinator loop, organs never linking.

**The store is an in-memory embedded SQLite in this member's own process.** One
database, never more, with no server, no network and no pool, reached by exactly one
peer, the coordinator loop, over one Unix socket. It keeps save points, files each
stamped with the trace position it covers and never overwritten, taken at every
serving unload and on demand, and never under a diagnostic binding. A load restores
one, the latest by default, and with none state is rebuilt from the trace offline, per
section 4.

**Two functions and no third: ingest and serve.** The tee's distillate flows
in and is kept, and what is kept answers asks. The two were not symmetric
at chartering, and the asymmetry was load-bearing for the build order. The
ingest had its producer standing and built whole against real traffic on a
real agent, landing 2026-08-18. The serve half waited for its first asker,
per the reserved-slot rule: a query surface elected against a guess about
its caller is an interface-shaped empty joint, and the fault report's own
history is the precedent, chartered and unshaped rather than absent until
its first real traffic gave it a shape. The asker arrived 2026-08-19 as the
context-injection loop, and the surface was elected against its real ask
rather than ahead of it, which is the rule honored rather than raced.

This is the statefulness leg returning by the door apex section 9 built for it: a
schema extension plus a new socket and contract, never a retrofit. This document is
that return's first paper, and nothing in the base set moved to make room for it,
which is what the door was for. The memory leg stays out and returns by the same
door, reading from this crate's save points when it comes.

```graph
node: weaver-state
kind: crate

edge: parent
from: weaver-state
to: weaver-coordinator
```

**It links `weaver-types` as floor, and that link has its consumers.** That crate is
floor per `weaver-agent-PRD` section 5.1, this crate asks it nothing, so the record is
a `floor-link` and never a `seam`. The member parses the laid schema the first door's
opener carries with that crate's `parse_schema` (`src/main.rs`) and stands the declared
tables from its schema types (`src/engine/sqlite.rs`). The operator's ruling of
2026-09-14 kept the dependency while no source file consumed it, this crate not being
finished.

```graph
edge: floor-link
from: weaver-state
to: weaver-types
```

**It links `weaver-traits` as floor too, and that link has its consumer.** The
typed landing of `weaver-state-Spec` section 3 reads a message kind's `role` and
`content` through the message model that crate defines, the model the coordinator loop
renders them from, so custody holds a message as the floor spells it rather than
under a second definition of its own. `weaver-agent-PRD` section 5.1 rules the
crate floor and Document Format section 4 admits a floor link to a floor crate, and
this crate asks it nothing, so the record is a `floor-link`. The seam's contract
draws the same name in its vocabulary clause, per the operator's ruling of
2026-09-29 that the trace's payload is typed where it is read.

```graph
edge: floor-link
from: weaver-state
to: weaver-traits
```

On the operator's ruling of 2026-09-22, `weaver-trace` is a dev-dependency for
this crate's tests alone, outside H2's edge set per Working Process section 6,
with no production imports, closing section 5's dependency cell without a
state-trace contract.

## 2. What it is not

**It does not manage.** The loop decides what enters the decoder's context, what
leaves it, when a flush is worth its cost, and what any stored fact is worth to the
turn at hand. Every one of those is policy, every one is the loop's, and this crate
answers asks without holding an opinion about why it was asked. **The judging and the
ranking are the loop's, through the SPU**: where a held fact is classified or ordered
by worth, the classifier of `weaver-coordinator-spu-classify-contract` or the decoder makes
the judgment at the loop's call, the coordinator loop records it on the trace, and it
reaches this crate through the tee like any other event, per section 4. The trace
charter drew this line for recording and it holds here for keeping: custody without
policy is the whole of the charter, and a member that judged its own contents would be a
second reasoning loop wearing a filing cabinet's name.

**It does not initiate, and it holds only its schema's shape.** Nothing in this crate
fires on a condition, watches a threshold, or acts unasked, a save point included: the
coordinator loop asks for one, per section 4. A loop that consults state is the laid
loop in the coordinator loop's seat, per the tool boundary ruling's placement of
control loops, and this crate is a place that loop reaches rather than a place one
lives. What it holds is the neutral substrate and what the agent's laid schema admits,
a schema Weaver Web writes and never the loop, on the operator's ruling of 2026-12-11,
so the shape of the holdings is never this crate's own.

**It is not the trace and does not compete with it.** The trace is the primary
artifact and the one authoritative record, per apex section 1, and what this
crate holds is a distillation of the record, never stored back into it, per the
ruling carried at `weaver-trace-PRD` section 3.2. Where the two disagree the
trace is right by construction, because the trace is the account and state is a
working derivative of the account, and every holding is rebuildable from the trace
without re-asking a model, the model-made judgments among them standing in the record
as the events that made them. The rows of the tables an agent's laid schema declares
are the exception for now: the schema file's bytes are not on the record, so a rebuild
reproduces the event and field rows and no declared table's until the preload door
carries the schema (`weaver-state-Spec` section 3), on the operator's rulings of
2026-12-11. The distillation surface is the tee over
the canonical event stream, ruled by the operator 2026-08-12: the mechanism is
`weaver-trace`'s, because what is being tee'd is the trace's own rendering,
and the coordinator loop applies it as the one party that writes. Its output is this
crate's ingress: state receives what the tee elects, holds it organized, and
answers with it.

**The labor divides three ways and each part holds one.** The tee selects and
never computes. This crate transforms as part of organizing, per the
operator's ruling of 2026-08-18: a derived shape, an aggregate, an index are
custody's work on what was selected, and they carry no judgment about what
the turn should do with them. The operator's loop decides. A tee that
computed would smuggle state's work into the trace's crate, and a state that
decided would smuggle the loops' work into custody, and the three-way split
is what keeps each part answerable to its own charter.

**It is not the agent's to reach.** The coordinator loop reads state for its own
assembly and the operator's loop's decisions, and the model receives only what the loop
serves it as composed context, the same wall `weaver-coordinator-PRD` section 5
holds for the trace. There is no model-facing read path and no tool that opens
one. **The agent never reaches its own raw trace or its save points**, per the
operator's ruling of 2026-10-02: a save point is a file the member writes in its
own room, which the agent's uid cannot enter, and admin publishes as root into
`save-points/`, per section 4, and nothing the agent's uid holds names it or opens it.

## 3. The seam

The seam is the apex's own prescription read literally: a schema extension plus
a new socket and contract. State crosses a process line from the coordinator loop under
`weaver-coordinator-state-contract`, initiator first in the name because the
coordinator loop asks and state answers, on a Unix socket that authenticates its peer
per the first invariant. Two kinds of traffic and no third: the tee's
distillate flowing in as the coordinator loop applies its filter, and served answers
flowing back when the coordinator loop or a control loop in its seat asks. Both ride the
one seam, because both are the coordinator loop talking to its member and a second
channel would be a topology fact no need has produced.

**The channel is the seam's own and reuses nothing.** Apex section 9 says a new
socket and this charter reads it literally: the coordination seam keeps its
one kind of traffic, and state's seam is a second, distinct channel. **It has
no name, per the operator's ruling of 2026-08-26.** Admin creates a socketpair
at the member's spawn, this member inherits one end, the coordinator loop receives the
other at the enter, and the channel authenticates its peer by descriptor
possession, per the first invariant's rule for a channel with no name. A name
would have to stand where a dialer can reach, and the one directory the worker
could reach is the one place a name can be replaced before it is dialed, so
the channel that needs no name carries none. How the ends travel is the
contract's mechanics, deliberately absent here.

**A second door stands on this member as of 2026-08-24, under a diagnostic binding,
and for the operator's offline save-point builder**, on the operator's ruling of
2026-10-02 on #58, which retires the serving load that elected a record restore (issue
#432). `weaver-analysis-state-contract` names it, initiator first: the driver, an
operator principal, preloads the holdings from a finished record it parsed outside the
agent, whole under a diagnostic binding and whole or cut for the builder, which writes
the result as a save point, and this member receives on a second socket what a live tee
would have fed on the first, the same distillate shapes drawn from the first door's
contract rather than redefined. The door's judgment is a credential's, this member's one
such judgment since the first door authenticates by possession: it admits the operator
principal and refuses every other peer, the agent's among them. Its name stands in this
member's own territory, per the operator's ruling of 2026-08-26, where the agent's
identity holds nothing. The door itself never stands under a serving load, so the
serving membrane of `weaver-agent-PRD` section 0 is untouched for every agent that
serves, and the builder opens it to the one operator principal the diagnostic binding
already admits and to nobody else. No ask crosses it, ever: the driver is a sender and
never an asker, so section 5's who-else-may-ask cell keeps its answer, the serve
direction having exactly the two ends it had. The door's opener retires the declared
session's prior holdings in the same transaction, per the contract's section 2, so a
preload lands against empty whatever stood, and a retry after a dead driver is a
replacement rather than a double - the recovery invariant stated before the loss clause
leans on it. With that in place the loss clause below covers the new door without
amendment, the preload being rebuildable from the record more directly than any holding
the tee fed. **The door is also where the trace reaches a rebuild**, the member never
reading the record itself: the builder lands the whole record's distillates through
this door, per section 4, honouring every reset the record names, and writes a save
point a load restores. No tail
replays on top of a save point by default. A tail landing on a stamped position is a
door the contract does not yet say, and section 5 names that contract as owed.

Membership of `weaver-coordinator`'s domain carries nothing else, per apex
section 5.4: membership is never process topology, and this member
crossing a process line while the trace links in-process is two right answers
to two different questions. The trace must be unreachable by the agent and is
written by exactly one party, so it lives inside that party. State serves reads
back toward its writer's loops and holds volume the coordinator loop's own process
should not carry, so it stands beside the coordinator loop rather than inside it.

**Across sessions, under custody.** State management accumulates across runs and
across sessions, per the operator's ruling of 2026-10-02 on issue #1, which revises
both the session boundary this paragraph drew on the ruling of 2026-08-18 and apex
section 2's "none across sessions" of 2026-08-01. The trace already persists across
load and unload cycles, and the holdings persist beside it by save point: an unload
retires a run and its member process and takes a save point, which stands in the
operator's custody beside every earlier one, and the next load, of the same session or
of a later one, restores the latest, which admin's `restore` verb sets by name (the
operator's ruling of 2026-12-02).
**Custody is what makes the crossing lawful**: a save point sits where the agent's uid
cannot reach, it is written without a path the agent holds, and it is rebuildable from
a record the agent cannot reach either. Which sessions an answer reaches is the
asking loop's to say, the store holding one database for the agent and no boundary of
its own between its sessions, and the asks standing today keep the session bound their
definitions carry, per `weaver-coordinator-state-contract` section 2. The memory leg, which
will read from these save points, is still out, and nothing here lays in for it: no
export
surface a future act would wish existed, per the no-reserved-slots rule.

**Losing the member loses the derivative and never the account.** State can
die while the session lives, and the session goes on: the trace is the
authoritative record, this crate holds a working derivative of it, and a
coordinator loop whose state member is gone serves turns the way it did before the leg
existed. **The holdings live in memory, so an unclean stop costs what landed since the
latest published save point**, and nothing more: the next load resets to that save
point and records the reset on the trace, which save point and which position, and no
tail replays by default, on the operator's ruling of 2026-10-02. Everything the
holdings distilled is still in the record, and a full rebuild from it honours the
recorded reset, so the reloaded store equals the replay. Whether a member restarted
inside a run is refilled or stands empty is the loop's policy like every other
judgment. What this charter forbids is the inversion: no design in this leg may make
the session's continuation depend on the derivative surviving.

**On the operator's approval of 2026-12-29, each change also reaches the drive while the
agent runs**, and a load after a crash lands the changes again up to the last finished
turn (`weaver-state-Spec` section 3.1). That narrows the cost of an unclean stop stated
above to the changes it does not land.

## 4. Its material

The input is the inspected artifact's lineage: canonical event JSON as the trace renders
it, selected per event by the tee's key-based filter, fixed at load. **The tee's rulings
of 2026-08-18**: the envelope always rides and is not electable, session, run, turn,
kind, and sequence crossing on every distilled event so no election can produce an
unattributable row, and the election ranges over payload keys alone, with three
exceptions in `weaver-trace-PRD` section 11: the identity prefix, ruled 2026-09-04 and
stated below, a restored message, ruled 2026-09-26, and a state write, a value a loop
wrote, as of `weaver-coordinator-loop-contract` version 3. An elected kind with no payload
keys is a meaningful election, because presence itself is state. **The default election
is the envelope of every kind and nothing more**, the operator electing payload keys on
top of it, so a deployment that elects nothing still holds the session's shape - what
happened, in what order, in which turn - and pays for no payload it never asked to keep.
An event the election does not match costs nothing and is dropped at the tee, the trace
remaining complete regardless, because the tee reads the stream and never thins it. The
run identifies itself in that stream since the ruling of 2026-08-14, admin's run
reference having replaced the ordinal, so what state receives is attributable to the run
that produced it without this crate minting any identity of its own.

**The identity is held here and served from here at every load**, on the operator's
ruling of 2026-10-06 (#1) that the system prompt is state, which supersedes the ruling
of 2026-10-02 that the prompt file was authoritative. The system prompt is the first
bounding of the possibility space the decoder samples from, which is to say it is
context, and context is this crate's material: the prompt enters through admin's
`install-state` verb, on the operator's ruling of 2026-12-02 (`weaver-admin-Spec`), the
coordinator loop authors it as the turnless `message.system` event of a run under the
`Seeding` binding, which raises no gate and generates nothing, and the tee lands it
here, every later load asks this crate for it and seats
the answer, authoring nothing, the run's `load` event naming its save point and the
ask's `recall` naming the answer, on the operator's ruling of 2026-10-06 (later, #1)
that a session's trace and the state it loaded from are not tied together once the agent
is unloaded, and a save point carries it across loads. **The rebuild at a load is the
prefix alone, this crate's identity answer, and nothing else is replayed**, on the
operator's clarification of the same day, the rest of the context being the operator's
turn by turn with recall on demand, the save point the seed's run leaves cleanly being
the agent's starting state. It holds the prompt whole, since a turnless `message.system`
crosses the tee under every election, per `weaver-trace-Spec` section 11, and no model
answer, since the seed's run generates nothing. What this crate holds under
`message.system` is the
history of the identities entered and seated, and the newest run's is the one in force.
It decides none of them. **The identity's kind cannot be elected out**: the seated
prefix crosses the tee whole under every election, per `weaver-trace-PRD` section 11,
one of the three exceptions to the key-based rule, so no election produces a load whose
identity this crate never held. Within a residency the prefix is permanent, the decode
seam holding it from open to release, so a revised prompt takes effect at the next load,
or at an SPU session reopened with the new prefix as a live restore that needs one does,
per section 4. An identity rewritten by consolidation is the memory leg's and stays out,
per apex section 9.

**A session branches from a record offline, through a save point**, on the operator's
ruling of 2026-10-02 on #58, which retires the record restore of 2026-09-04 (issue
#432). A restore names a save point and nothing else, by admin's `restore` verb, the
declaration's `restore` retired on the operator's ruling of 2026-12-02. Branching from a
record, a prefix another session produced, is an operator-side step outside the agent:
the builder rebuilds the holdings to a cut through the preload door, whole or through a
named turn, and writes them as a save point, which a load then restores like any other.
The save point names the record and the cut it was built from, so the record that stood
the session is still named on the new record's load, per `weaver-trace-PRD` section 3.1.
Custody is indifferent to how a save point was made: it holds what it was handed and
answers what it is asked, and the ground stays the identity's and the vectors': the
record is the source, and what it conditions is computed from it under the conditions
the load declares.

One member instance serves one run of one agent: it stands with each run, ingests a
stream whose events already carry their session, run, and turn identity, and its
process retires with each unload while its holdings stand in that unload's save point
for the next run, so nothing this crate holds needs an identity it minted itself.

What organizing means at this charter's level: the holdings are queryable by
the facts the record already carries, the run, the turn, the kind, and the
keys the tee elected, and by the tables the agent's laid schema declares, on the
operator's ruling of 2026-12-11. **This crate answers a loop's named query over the
declared tables, read only**, on the operator's rulings of 2026-12-11: the laid schema
declares each query, this crate proves it at open and runs it when asked, and no query
writes (`weaver-state-Spec` sections 3 and 4).

**The schema is the agent's, and this crate builds and enforces it**, on the operator's
ruling of 2026-12-11. Weaver Web writes the schema file, admin lays it in the agent's
territory, and the store stands its declared tables at open beside the neutral substrate
and holds nothing in them that they do not admit. Nothing on the agent's side changes
the schema, the loop included, and a changed schema is a new agent, so the store
migrates nothing, the one exception being its own `turn` table, which an older save
point lacks and adopts empty (`weaver-state-Spec` section 4). That is enforcement by
construction, per the operator's ruling of 2026-10-02: a row a declared table has no
place for has nowhere to land, and the trace
still holds it whole. **The neutral substrate stays custody's**: the event row and its
elected pairs, the envelope and the key paths the tee carried, are a shape with no
opinion in it. **The typed tables and the selection rules this crate holds today are
loop opinions**: the message, part, measurement and series tables of
`weaver-state-Spec` section 3, the recall's choice of message kinds, the identity's
newest-run rule, and the read's newest-write rule. Each was elected here against a real
ask, and each is a judgment about what a turn needs rather than a mechanic of keeping,
so each stays custody's until an act moves it, and until then the store serves them as
it does.

**Save points are custody's mechanics, and their timing is the coordinator loop's ask**,
on the operator's rulings of 2026-10-02 on this act's second and third questions. A save
point is a file of the whole store, stamped with the trace position it covers, the run
and the sequence of the last distillate in it, and **never overwritten**: each is its
own file, and the operator keeps, deletes or archives them. One is taken at every
serving unload, and one on demand, a diagnostic binding taking none because its holdings
are a replay and not the agent's state, when the coordinator loop asks. Who triggers an
on-demand save point, the loop on a setting, a later admin verb or WeaverWeb through
admin-con under a role, is later work, and the primitive supports the ask. **A load
restores a chosen save point, the latest by default**, chosen by name through admin's
`restore` verb, the declaration's `restore` retired on the operator's ruling of
2026-12-02. **After an unclean stop, the load resets to the latest published save
point**, a latest that does not stand refusing the load rather than restoring an older
one, and the reset is recorded on the trace, so a full rebuild honours it, and there is
no tail replay by default. **With no save point, state is rebuilt from the trace**,
by the offline builder landing every distillate the record holds through the preload
door of section 3 and writing a save point the next load restores, so deleting save
points never loses state while the record stands (for an agent with a laid schema, once
the preload door carries the schema, `weaver-state-Spec` section 3), and a fresh state is a new agent, per
the seventh question. **Taking, restoring and resetting each author a trace event**,
which save point by digest and which position, per the fourth question, so the record
says where state came from. A restore and a full rebuild to the same position arrive at
the same holdings by construction, the save point being a cache of what the replay
produces, and `weaver-state-Spec` section 5 names the instrument that holds them equal.

**After a crash the load also lands the changes file** over the latest published save
point, where the file follows that one. A save point that the operator names is loaded
without the file (`weaver-state-Spec` section 3.1).

**A live restore swaps state without unloading**, on the operator's ruling of
2026-10-02.
State lives in this member's process, apart from the models, so a save point restores
while the agent stays loaded: the member's in-memory store is replaced from it, the SPU
stays resident with its decoder and classifier untouched, and the hot KV cache is
flushed with `keep = 0` through `weaver-coordinator-spu-decode-contract`'s existing cut,
which clears everything but the identity prefix, permanent from open to release, and the
next turn's context comes from the restored state. A larger cut that keeps a prefix the
save point and the live context share is the loop's choice through the same two calls,
later. A save point that needs a different system prompt cannot be served by a flush:
it needs the SPU session closed and reopened with the new prefix, one prefix recompute
with the weights resident, never a model reload. The trace records the restore, by
digest, and the flush. **The live restore is A5's**, with the decode seam's `Reopen`,
under the operator's ruling of 2026-10-06 on #1 that a restore is a reload of state: the
`restore` ask that once carried it on `weaver-coordinator-state-contract` is retired on the
operator's ruling of 2026-10-08 on #99, and until A5 lands a restore happens only at a
load, through the descriptor below.

**A save point named at a restore is an input, not derived state.** There is no
operator-supplied save point, on the operator's ruling of 2026-10-06 on #1 (A3.0 item
3): a state the trace never recorded enters only as a restore the operator names through
admin's `restore` verb, judged as any load's save point is, entered in admin's manifest
as named at a restore and marked so on the `load` event's lineage, and the file is kept
as an input. Rebuildable from the trace then holds from the latest recorded save-point
load onward.

**The store is a port, and one engine stands behind it.** This crate's custody holds no
opinion about a query language, and the seam to the coordinator loop names asks and
never a query, which `weaver-coordinator-state-contract` already holds: what crosses the
seam is the same whatever answers it, and the only place this crate spells a database is
the port that integrates one. **The engine is sqlite, embedded and in memory**, on the
operator's ruling of 2026-10-02 on issue #1, and its ground is the election of
2026-08-18 carried one step further: the regime's backend comparison held its
registered prediction that an in-process query is a function call while a service on
loopback pays a round trip per ask, and a store held in the member's own memory pays
neither a round trip nor a disk write per landing. **One database, never more**, with
no server, no network and no pool, and one peer, so the store is one agent's as every
organ is, per `weaver-agent-PRD` section 6. While a fork stands, a second set of tables
lives beside it in memory. It is the fork's alone, is never written to the drive, and is
dropped at its end.

**One writer thread of the member appends each landed change to a file**, and nothing
waits for it (`weaver-state-Spec` section 3.1). Landing a change still costs no wait on
the drive, but for the one that begins a file: it waits once until the file is made. That
is a run's first change, and the first after a save point taken while the agent runs.

**The service engine is retired**, reversing the ruling of 2026-09-04 and its
confirmation of 2026-09-30 on #38, on the operator's ruling of 2026-10-02, because
local-first means one embedded database per agent. **The store sits behind
`weaver-coordinator-state-contract`, the embedded engine is this local-first deployment's
implementation of it, and another deployment may implement the same contract with
another engine**, on the operator's ruling of 2026-10-05 (#86). What the
service engine was elected to buy, a queryable structure that similarity, ranking and
a classifier in front of the selection make cheap, the embedded engine holds too, and
the ranking and the classifying are the loop's through the SPU rather than the store's.
**The port stays as the seam**, so a further engine would arrive as an integration in
its own act, with its own custody clause, and section 5 names that cell without laying
one in.

**Custody is the member's room, the territory's `save-points/`, and the member's process.**
The wall of section 2 is one requirement: the agent's uid reaches no store, because a
store the model's uid could read would hand the model its own state through an ordinary
tool call. **The live store is in the member's memory**, in a process running under the
member's own account, which the agent's uid cannot read or signal. **The member writes
each save point into its own room**, the territory's `state/`, which it owns `0700` and
which the agent's uid cannot enter, on the operator's ruling of 2026-10-02 on #58: a
new file per save point, never one rewritten, so the write needs no handle from admin
and no admin resident. **Admin, as root, publishes each finished save point into the
territory's `save-points/`**, root's and read by the access group, beside the
declaration and the prompt draft, on the operator's ruling of 2026-10-07 on #1, at the
next load or unload or at once on the operator's `save-point`, per `weaver-admin-Spec`
section 6, so a save point taken on demand is readable by the operator at the next
verb, and one that survived an unclean stop is published at the next load. The member
does not hold the access group, so it can read no published copy and writes none; the
one it restores reaches it as the descriptor below, never by a path. **A load
restores through a descriptor**: admin, as root, opens the chosen save point in
`save-points/`, the latest by admin's manifest, one
named at a restore included, and hands the member the open descriptor at spawn, exactly
as it connects the trace sink and hands it down, and for the same reasons. The member
sees its own room and a descriptor and never a path into `save-points/`, and the agent
never reaches either.

The changes file of `weaver-state-Spec` section 3.1 stands in the member's room too,
under the same custody.

**The store is reached through the seam, never as a file and never as a
connection.** A save point opened from two processes would be a seam crossing a process
line without a socket, which the first invariant forbids however convenient the driver
makes it: the member is the one holder of the engine and of its save points, and the
coordinator loop asks the member. The coordinator loop's speed rides the seam's
standing channel, which this workshop has measured well below any control loop's
cadence, and a caller that someday needs faster than the seam is a ruling for that day
rather than a shared file today.

## 5. Open cells

- **What the `weaver-trace` dependency is, or whether it stays. Opened 2026-09-14,
  closed 2026-09-22.** The operator's ruling places it in dev-dependencies for
  tests alone per Working Process section 6, closing this cell with the earlier
  alternatives below retained as history.
  The manifest carries the crate and the graph carries no edge for it, which is the
  H2 breach the audit of 2026-09-13 found. **The `floor-link` branch is closed**:
  `weaver-agent-PRD` section 5.1 rules the floor exactly `weaver-traits` and
  `weaver-types` and rules that crate out of it by name, and Document Format section
  4 admits a floor link only to a floor crate. What is left is a `seam` tagged `link`
  under a contract that does not exist, or the edge coming off.
  **H2's "No dependency on a sibling" stands unanswered against this pair, and this
  charter does not answer it.** That crate is this crate's sibling, both declaring a
  `parent` edge to `weaver-coordinator`. Two readings were put and neither settles it.
  One is that the bar is domain membership, which Document Format section 2 refuses:
  membership "is not a visibility rule, a Cargo boundary, or a claim about who may
  depend on what", and the records settle it instead. **That disposes of
  membership and supplies no licence**, H2's sentence not being about membership.
  The other is that declaring an edge cures it, on `weaver-types-PRD` section 1,
  where two floor crates under one root carry a dependency that "is a floor link and
  not a lateral edge". **That instance does not reach this pair**: H2's own first
  sentence admits a floor link by name, so what licenses it there is the category,
  and this pair is expressly not a floor link. So the sentence applies on its face
  and the cell is open on it.
  **What is measured rather than argued** is that no `link` seam in this corpus runs
  between two members of one domain. Every `link` seam it carries runs from a domain
  root to its member. A seam here would be the first of its shape, which is a reason
  for the operator to rule rather than a rule this charter can read off.
  **What the tree says meanwhile.** Nothing but this crate's own tests reaches that
  crate, so the cheap reading is that the dependency is a test fixture and moves to
  where fixtures live, which needs a prior ruling on whether H2 reaches a
  dev-dependency at all - `WeaverTools-Working-Process` section 6 does not say, and
  `weaver-admin` declares one floor crate in both sections under a single record.
  The dear reading is that a finished ingest calls into it, which makes the seam real
  and owes it a contract, and owes `weaver-agent-PRD` section 5.1 the retirement of
  "the harness is its only caller".
- **Which member of `weaver-types` this crate consumes. Opened 2026-09-14, closed
  by its consumer.** The floor link is declared at section 1. The consumer is written:
  the member parses the laid schema with `parse_schema` and stands the declared tables
  from the crate's schema types (`src/main.rs`, `src/engine/sqlite.rs`).
- **The schema extension.** Apex section 9's door names one and this charter
  does not write it: the shape of the distillate the tee emits is settled with
  `weaver-coordinator-state-contract`, because the schema is the seam's vocabulary
  and a contract is a complete interface or it is not a valid contract. The
  store's internal shape is ruled at section 4 and is not this cell: what the
  seam carries and what the store holds are two facts, and only the first is
  the contract's. **The agent's laid schema is a third fact**, opened 2026-10-02
  and given to the agent on the operator's ruling of 2026-12-11: it crosses this
  seam in the opener, per the contract's section 2, and what it holds is Weaver
  Web's to write and never the loop's, its carriage being all this charter carries.
- **The tee's charter section. Closed 2026-08-19.** The distillation
  surface's mechanism is `weaver-trace`'s, per the ruling of 2026-08-18,
  its paper standing at `weaver-trace-PRD` section 11 since the seam act,
  and the deployment's shape settled with the declaration act: the
  election is the laid schema file's `[election]`, shaped at
  `weaver-types-Spec` section 2.1, riding the enter directive per
  `weaver-admin-coordinator-contract`, absent meaning section 4's ruled
  default.
- **A further engine.** The port admits an engine by an integration of its
  own, and the previous program's graph store is the one most likely to ask,
  having been tied into that program's base code. It arrives as a port
  implementation in its own act, with its own custody clause, and never in the
  base, and it answers section 4's custody ground: one database per agent, reached by one peer, with nothing another
  agent can reach across.
- **The preload door's contract, owed.** Section 3 makes the door the path by
  which the trace reaches a rebuild, landing whole and honouring every reset
  the record names. `weaver-analysis-state-contract` says the door's opener
  retires the declared session's holdings and says nothing of a reset event a
  rebuild must honour, nor of a tail opener keyed to a stamped (run, sequence)
  position, so that contract is owed both, with every party to it, before the
  save-point code act lands.
- **Who else may ask.** Today the coordinator loop is the one peer, and every ask
  arrives through it. Whether a later operator surface reads state directly or
  through an admin verb is a cell for the day such a reader exists, refused
  until then by the seam having exactly two ends.
- **The serve surface's shape. Closed 2026-08-19.** Chartered here and held
  deliberately unshaped until its first asker, which is the fault
  emission's own pattern on the decode seam. The context-injection loop
  arrived and the surface was elected in its act against its real ask: the
  vocabulary in `weaver-coordinator-state-contract` section 2, the
  representation in `weaver-state-Spec` section 4.
- **What a control loop's ask looks like. Closed 2026-08-19.** The loop
  is the laid loop in the coordinator loop's seat, so its asks ride the
  coordinator loop's end of the seam, and the calling shape landed where the loop
  surface is: the seat's state port, `weaver-coordinator-Spec` section 6.
