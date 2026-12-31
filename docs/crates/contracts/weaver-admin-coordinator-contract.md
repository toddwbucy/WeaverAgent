# weaver-admin-coordinator-contract

**Status:** MERGED. In `main` and the source of truth. Written with
`weaver-admin-PRD` as one act, per apex section 10, and the two moved together on the
human's ruling of 2026-07-31.

**Date filed:** 2026-07-29
**Document ID:** `weaver-admin-coordinator-contract`
**Parent:** `weaver-agent-PRD`, invariant 5.3
**Editorial:** Per the Working Rules.
**Landing PR:** #398

---

## 0. What this document is

The agreement over the coordination seam: what crosses it, what each crossing means,
what each party may rely on, and how it fails. It is read alongside `weaver-admin-PRD`
and `weaver-coordinator-PRD`, and none of the three is complete without the other two.

**The seam has two initiators at the channel and there is one document for it.** Either
party may open an exchange by the channel's mechanics, and the two-initiator channel is
what makes admin an organ: an organ owns a domain and holds a two-initiator channel with
the coordinator loop, both properties and not either, and admin owns the lifecycle
domain. The property is the channel's rather than the exchange census's, the same
reading the half-chartered organ seams take, so section 3's census, all admin's since
the fault-carrier ruling of 2026-08-01 rerouted the fault to the stream, retires no half
of what makes admin an organ. The invariant is authored in the apex and this document is
downstream of it.

**Two layers meet in this document and the boundary between them is a draw.** Sections 1
and 2 draw `weaver-organ-channel`, which states the channel mechanics once for every
organ the coordinator loop holds a two-initiator channel with, and keep only what is
this seam's own. Sections 3 through 7 are admin's instance, which is the exchange list
and its rules. The layering is the point: the channel does not know what a load
directive is, in the way that IP does not know what a name lookup is. The lift that
document's section 0 records was anticipated here and landed on 2026-07-31.

It carries no representation. The types it names have a definition site and no field
list here, the ordering it fixes is stated as a rule rather than as a state machine,
and how any of it is encoded is the Spec's.

```graph
node: weaver-admin-coordinator-contract
kind: document

edge: party
from: weaver-admin-coordinator-contract
to: weaver-admin

edge: party
from: weaver-admin-coordinator-contract
to: weaver-coordinator
```

**The seam edge is declared once, by the organ rather than by the coordinator loop.**
Under a single-initiator reading the declaring crate was the one that asks, and both ask
now. The rule that replaces it is that the organ declares, because the coordinator loop
is the hub every organ holds its two-initiator channel with and a hub that declared its
own edges would carry the whole seam graph in one crate. Here the organ is
`weaver-admin`. This document names its parties and does not restate that edge.

## 1. The channel has two initiators

`weaver-organ-channel` section 1 states the message layer: two initiators, the exchange
as the unit, identity by opening party and ordinal, the minimal exchange, concurrent
exchanges, the non-guarantees, and delivery. Nothing in that layer is this seam's own
and nothing of it is restated here.

One fact of this seam lands at that layer. Either party may open an exchange on this
channel, the census of chartered exchanges is section 3's, and every one of them is
admin's today, per the fault-carrier ruling of 2026-08-01.

## 2. The channel

`weaver-organ-channel` section 2 states the process-boundary layer for the organ
channels, and this seam draws it in part since the inversion ruling of 2026-08-05. What
lands here unchanged: boundary preservation as a property of the channel, the
non-inheritance split, and closure never read as an answer. What does not: the
unaddressable connected pair, authentication by possession, the holder in transit, and
the channel's life bound to the far process, each departed from below with the departure
stated as this seam's own. The organ channels the coordinator loop creates keep the
drawn shape whole, and this seam is the one that left it.

**The coordinator loop creates the channel, per the inversion ruling of 2026-08-05, and
the creating party is not the initiating party.** Any socket connecting to the
coordinator loop is an internal connection and lives inside the agent's sandbox, so the
coordinator loop binds the coordination socket and listens as its first act, before any
directive can arrive, and admin dials in. The earlier form had admin binding before the
worker started because admin was the only party that existed then, and the inversion
retires the premise: nothing needs to exist before the worker, because the worker brings
its own end.

**How each connection arrives is the dial, one per verb.** Admin is per-invocation,
per `weaver-admin-PRD` sections 1 and 7, so each verb's invocation connects to the
socket the worker holds, is served, and closes with the verb. The bind is the
worker's first act and the dial may arrive before it, so the dialing party retries
within a bound the Spec states, and a bound exceeded is a refusal of the verb
rather than a wait without end. Admin's start step carries no handle of this channel
across the worker's exec: it starts the worker and that is the whole of its part, the
sink crossing in the enter directive below.

**The credential is this seam's authentication, per apex 5.1's first case.** The
invariant reads by credential where the channel has a name and by possession where it
has none, and this channel is addressable, bound by the coordinator loop. **The
coordinator loop verifies the dialing peer's principal at every accept, before any byte,
and refuses every peer that is not the operator's.** The channel is reachable from
inside the sandbox, so that check is what refuses an elected tool holding the agent's
own principal, and it discriminates where the earlier design's credential check could
not: the expected peer is root, which no tool of the agent's holds. The second-opener
case `weaver-organ-channel` section 2 rejects stays rejected, by refusal at accept
rather than by an absent name.

**Admin judges the other direction at its dial** (#98, #140; `weaver-admin-Spec`
section 7): the listener must run under the worker's account and be the process
holding the run lock, judged so that a pid reused since the listener ended is never
taken for it (that section states how). So the
worker binds and listens on this channel in its own process, the one the start step
handed the run lock, and never through a child it forks and execs, whose listener
admin refuses.

**Every process of the agent is contained, and the containment crosses no envelope**
(#111, `weaver-admin-Spec` section 6.1 stating the mechanism). Admin starts the worker
inside the agent's containment, and every process the worker makes stays inside it.
Nothing on this channel names the containment. Each party's obligation:
- **The coordinator loop** delivers an end to every process still in an open tool
  execution's containment when the gate dies, and again at its unwind, before `Left`.
  While serving, where they do not end within the containment bound, or the end cannot
  be delivered, it ends service with that failure recorded. Inside a leave it waits on
  none of them. What it could not end, and a process of the agent's account that moved
  itself out of the execution's containment, is admin's to end at the run's end
  (`weaver-admin-Spec` section 6.1, C1's two stated exceptions).
- **Admin** ends every process of the agent at the run's end, in its conclusion under
  the invocation lock once the run lock frees, before it answers `Unloaded`. So
  `Unloaded` on this seam's far side means no process of the agent stands.

**The worker holds the agent's own principal from its first instruction and makes its
memory unreadable to that principal's other processes after its final image
replacement.** The worker's code never runs above the agent's principal, because admin's
start step drops before the exec, per `weaver-admin-PRD` section 7 as ruled 2026-10-03.
An earlier form of this clause ordered a drop against the handoff, and the ordering had
a subject only while the worker began life holding a higher principal.

**Nothing about the handoff rested on the drop, which is why removing it costs nothing
here.** **What crosses is a capability rather than a name**: the receiver is granted
access to the already-open sink itself, and its own principal is never checked against
what the sink refers to. So the principal the worker held at the moment of receipt was
never what made the handoff safe, and the clause that said the drop does not gate what
may
cross is now a statement about a principal that never changes.

**The worker's memory is unreadable to processes sharing its own principal**, which
is what stops one of them from attaching to the worker and driving this channel and
the trace sink directly, **and it closes the second route by which such a process
could enumerate what the worker holds.** **The property resets when a process replaces
its
image**, so the requirement is stated against the last replacement. This is the whole
of what the removed ordering was protecting and it stands unchanged.

**This section is authoritative for that property.** It is something admin relies on
and cannot verify from outside the process, which is what a contract is for, so
`weaver-admin-PRD` section 7 points here rather than restating it. **What supplies it
is the Spec's.**

**On this seam the non-inheritance obligation of `weaver-organ-channel` section 2
lands on the trace sink, on the state channel's end the enter carries since the
ruling of 2026-08-26, and on this channel's own end.** The property rides the handle
rather than the thing it opens, so **a receiver that does not ask for it at the moment
of receipt accepts a handle its children will inherit**, and every child process a tool
call spawns from that point holds a writable
handle to the trace. Admin can open the sink's connection correctly and still lose the
property at
the receive, so the obligation is the receiver's in section 5 rather than
the sender's. This channel's own handles are the simple case since the
inversion: the listener and every accepted connection are created after the
worker's last image replacement with the flag asked for in the creating and accepting
calls,
so no set-again ordering exists on the worker's side, and admin's dialing end is
flagged at its connect and dies with the verb.

**The listener lives from the worker's start until the seal (S7), and a connection lives
exactly as long as its verb.** The lifetime rule of `weaver-organ-channel` section 2
lands on the listener: bound once at the worker's start, closed by the seal or, short of
it, by the worker's death, shared with no second worker, **and sealed once the leave's
outcome is fixed** (S7), in the steps `weaver-admin-Spec` section 3 gives for the seal:
a join already held is answered at the normal answer point, after the writer's drain,
and a dial after the unlink finds no socket. Each accepted connection is one
invocation's, closed by admin when the verb answers, and the coordinator loop serves one
connection at a time, a second dial waiting at the listener rather than being answered
concurrently, **except while a leave is pending**: every wait of the leave hears the
listener, so a `JoinLeave` is served beside the leave's own connection, per section 3
and `weaver-admin-Spec` section 3, I3, and a dial carrying any other directive
meanwhile, but `Observe` and the `Leave`s section 4 admits, is refused `OutOfOrder`, per
section 4. **An answer the coordinator loop cannot deliver ends nothing** (the
operator's ruling of 2026-10-08 on #99): where the caller went away before its answer,
an operator's interrupt, a connector's own timeout or a killed invocation, the
coordinator loop says so on its standard error and returns to the listener, the run
standing as the directive left it; only the listener's loss ends service, and a run ends
only by the directive that ends it.

## 3. The exchanges

Eight, and no others, all opened by admin. The seventh, answering a held turn, joins
with `state-management-spec-15`, and the eighth, setting a channel's conversation,
with the operator's rulings of 2026-12-16 at 18:42 and 18:43 UTC (below).

**Every exchange of the lifecycle implements a row of the lifecycle state table**
approved by the operator on 2026-10-09, recorded on #1, which `weaver-admin-Spec`
section 3 holds as the one authority: the states S0 to S11, the transitions between
them and the invariants I1 to I9 are its. This section names what each row puts on this
seam and cites the row, never restating it, and where this text and the table disagree
the table holds.

**Save a point**, as of A3.2 on the operator's rulings of 2026-10-06 on #1. `SavePoint`,
opened by admin, carries the cause; the coordinator loop, at rest, asks the member for a
save point through `weaver-coordinator-state-contract` section 2's four legs, authors
the `save_point` event, and answers `SavePointTaken` naming the digest, the finished
name, the position the save point covers, the trace position of the event, its own run
and sequence, `files`, the list of the agent's files that the save point names
(`weaver-shell-con-Spec` section 11), absent where it names none, and `prompt`, the
sha256 of the prompt the run seated at its load or entered as a `Seeding` run, `null`
where it held none, and absent where the save point holds more than one prompt message,
this run's own seedings where it entered any and otherwise what it seated, since no one
sha256 names them (the planning seat's decision of 2026-12-04) (`weaver-admin-Spec`
section 4, the manifest line's `prompt`), and `entries`, `{"count":N,"sha256":"<hex>"}`,
where the run is a state-form or tables-form install's `Seeding` run that wrote and read
back every entry, a count of zero included, absent otherwise (`weaver-admin-Spec`
section 4, the manifest line's `entries`), and `idle_since`, the sha256 of the save
point that the enter's lineage named, where the run did nothing between its enter's end
and its leave, absent otherwise and wherever the coordinator loop cannot say, which
admin reads as a run that did something (`weaver-admin-Spec` section 4, the save points
kept) (`weaver-admin-Spec` section 3, S2 x
save-point and S9 x save-point, a run whose unload stopped at its save point taking one
at rest as any other does). It refuses `ActivityNotAtRest` where a turn runs (S3 x
save-point), `SavePointNotTaken` naming which leg missed, or `OutOfOrder` where the run
takes no save point, a diagnostic binding or a serving run with no member seam, which
has no member to ask and is never reported as the member dead, and wherever a leave is
pending (S4 to S7, and S10): while the leave's invocation lives admin refuses the verb
`InvocationInFlight` before it dials (I1), and where it has died, outside the envelope,
the verb reaches the coordinator loop and is refused here. The legs the coordinator loop
names are the answer, the finished answer, the member dead, a member's failed write
arriving as the answer missed, and `files` with its word, the save of the agent's files
that comes before the member's ask (`weaver-shell-con-Spec` section 12.2); admin
names one of its own, `published`, at the
unload and the `save-point` verb, where the save point was reported and its publication
did not land, or, at the `save-point` verb, where the report names another run than the
one the marker stands open on and its file publishes as recovered, per
`weaver-admin-operator-contract` section 3. **A report is accepted only for the open
marker's run** (#140, S17): the position and order it carries are taken for that run's
save point alone.

**The `Seeding` binding**, on the operator's ruling of 2026-12-02. A third kind beside
serving and diagnostic, which admin's `install-state` verb stands, and its tables form
`install-tables` (below), `seed` renamed on the operator's ruling of 2026-12-11 and kept
as its alias while the service speaks version 8 to 12 (`weaver-admin-Spec` sections 4
and 6). The binding keeps its name. **A prompt-form or state-form enter** carries the
prompt's text, the bytes `install-state` judged, the laid schema as every serving enter
carries it (below), and no gate instruction, no SPU instruction, no loop and no lineage:
the run restores no save point and seats nothing, so the new prompt replaces the old.
The tables form (below) names a lineage and carries no prompt, and every form carries no
gate instruction, no SPU instruction and no loop. The coordinator loop authors `load`,
enters the text as one turnless `message.system` through the identity door, and answers
`Ready`. Admin then directs the clean leave at once. The coordinator loop answers `Left`
with the save point taken, as a serving leave with no turn and no wind-down does, and
its `prompt` is the text's sha256. **A state-form install's enter also names its
entries**, on the operator's ruling of 2026-12-10 (`weaver-admin-Spec` section 4):
`entries`, carrying the `sha256` of their canonical form and their `count`, beside the
prompt. The entries themselves cross not in the envelope but in a memfd the enter
carries as its third `SCM_RIGHTS` descriptor, after the sink and the state channel's
end, holding exactly the canonical form and sealed against every write, growth, shrink
and further seal before it is sent, since the envelope must fit 64 KiB and the prompt
takes up to half of it. The coordinator loop judges the memfd against the enter's two
before `load`, refusing the enter where they differ, and after the prompt writes each
entry as a turnless `state.write`, reading each back before the next and answering
`Ready` only after the last (`weaver-coordinator-Spec` section 6.1). An entry whose key
names a table of the laid schema is written the same way, one turnless `state.write`
carrying that table's rows, which admin judged against the schema before the enter, and
the member lands the rows in that table in the same transaction (`weaver-state-Spec`
section 4). Its `Left` then carries `entries` with the same two values. **An install in
a series enters as a state form does**, on the operator's approval of 2026-12-24
(`weaver-admin-Spec` section 4.1): one enter, one memfd holding the canonical form of
all the series' entries, at most 67108864 bytes, and a `count` of at most 8192, where
one frame's memfd holds at most 262144 bytes and 32 entries. A prompt-form install's
enter names no `entries` and is handed no entries memfd. A refusal at any step is the
load's or the leave's, and admin publishes nothing of the `Seeding` run's at the
`install-state` (`weaver-coordinator-Spec` section 6.1), though a save point the run
took before it ended stays in the member's room and the next recovery publishes it as
any run's (`weaver-admin-Spec` section 4). The save points an `install-state` from S0d
first recovers from an ended run are that recovery's, published before the `Seeding` run
stands, as a `load` from S0d publishes them, and stand whatever the run then answers
(`weaver-admin-Spec` section 6).

**A `Seeding` run writes no changes file**, and ends in a save point of its own
(`weaver-state-Spec` section 3.1).

**A tables-form `Seeding` enter installs the nine tables alone**, on the operator's
ruling of 2026-12-16 at 03:49 UTC (OPEN-10), stood by admin's `install-tables`
(`weaver-admin-Spec` section 4, the nine tables; `weaver-admin-operator-contract`
section 8.18). It is the `Seeding` binding's third form, beside the prompt form and the
state form, and the second verb that stands a `Seeding` run. **It names a lineage**, the
save point the next serving load would seat, which the member restores as a serving
load's does (`restored` answering it). **It carries no prompt**: the restored prompt
stays. Its entries memfd holds the nine tables' rows as entries, one per table the laid
schema declares, keyed by the table's name, as Install state carries a table, and the
enter names their `sha256` and `count` as a state form's does: `SeedEntries` has no
`form` member, and the binding is told from the state form by carrying no prompt and
naming a lineage. After `load` the coordinator loop authors one turnless `state.clear`
naming the tables the laid schema declares among the nine, in their order, and then
`queries` where it declares that table (`weaver-trace-Spec` section 3), then writes each
table as a turnless `state.write` and reads it back before the next, as a state form's
entries are written. **The read-back accepts only this run's own write**, by its `run`
and `sequence` (`weaver-coordinator-Spec` section 6.1), never a restored event of the
same value. Its `Left` carries the save point and `entries`, and its `prompt` is the
sha256 of the prompt the restored save point seated at its load, as `SavePointTaken`
names it (above), since the run entered none: the coordinator loop reads it by one
`identity` ask after `load`, and records no `recall`, since it seats nothing.

| State | Event | Next | Note |
| --- | --- | --- | --- |
| T0, enter received | the memfd judges, and `restored` answers the named lineage | T1 | nothing authored before `load` |
| T0 | either fails | refused before `load` | nothing on the record |
| T1, `load` authored | `identity` answers, then the `state.clear` is recorded | W(k) | the member deletes the named tables' rows with the clear's event row |
| T1 | `identity` is not answered within its bound | refused after `load` | rolled back; the run publishes no save point |
| W(k) | the read answers this run's write k | W(k+1), or `Ready` after the last | the next write only now |
| W(k) | the read answers otherwise, `null`, late, or a restored write | refused after `load` | rolled back; the run publishes no save point |
| W(last), `queries` among the entries | the second `restored` answers a row that does not prove, or nothing | refused after `load`, `ConfigInvalid` naming `queries.<name>`, or `DescriptorsUnusable` | rolled back; the run publishes no save point |

Invariants: the clear precedes every write of the run; no restored row of the nine
tables is read or checked, since the clear replaces them; every other row, entry and
event stays, and so does the prompt; `Ready` follows the last read.

**A serving or `Seeding` enter carries the laid schema**, on the operator's rulings of
2026-12-11 that the agent owns its schema, that nothing on the agent's side changes it,
and that the tee's filter is part of it (`weaver-admin-Spec` section 4, the schema is
judged here too). Where the declaration's `[state-schema]` names a file and the member
stands, under a serving or a `Seeding` binding, the enter names `schema`,
`{"sha256":"<hex>","bytes":N,"version":V,"origin":"<string>"}`, the sha256 and the byte
count of the bytes admin read from the laid file and judged against the declaration's
digest, and the declaration's `version` and `origin`, which the `load` event names
(`weaver-trace-Spec` section 3), and the bytes themselves cross in a memfd holding
exactly them, sealed against every write, growth, shrink and further seal before it is
sent, as the entries memfd is. **It crosses as a memfd and not in the envelope** because
one coordination envelope holds at most 64 KiB (`weaver-types-Spec` section 4), the file
may hold 65536 bytes before any JSON escape, and a `Seeding` enter's prompt takes up to
half of the envelope. Its descriptor follows the sink, the state channel's end and a
state-form install's entries memfd, and precedes the act records' memfd, so the entries
memfd keeps its third place wherever it crosses. The coordinator loop refuses before
`load`, and before reading it, a memfd past 65536 bytes or an enter whose `bytes` is 0
or above 65536, then judges the memfd against the enter's two, refusing the enter where
they differ. It parses nothing in it: it hands the bytes and their sha256 to the member
in its opener (`weaver-coordinator-state-contract` section 2), and the member stands the
declared tables and proves the named queries at its open (`weaver-state-Spec` section
3). The election the tee applies crosses apart, already resolved by admin from the
file's `[election]` (Enter the run, below). An enter whose declaration names no schema
names no `schema` and is handed no schema memfd, which under a serving or `Seeding`
binding does not arise, admin's inventory refusing such a declaration `ConfigInvalid`
naming `state-schema` before the enter (`weaver-admin-Spec` section 4). Every serving
agent stands a member and so needs a laid schema, since a declaration electing the store
`none` refuses at the parse (`weaver-types-Spec` section 2). **A diagnostic enter never
names `schema`**: a diagnostic declaration carries no `[state-schema]`, the parse
refusing one (`weaver-types-Spec` section 2), so its inventory skips the schema's
judgment and resolves the default election. A diagnostic member stands no declared table
and proves no named query, the preload door's opener carrying no schema in this act
(`weaver-state-Spec` section 4). Nothing on this seam writes the file or changes the
schema: admin lays it once through `lay-schema`, outside any run, and writes the
declaration's `[state-schema]` beside it.

**A serving or `Seeding` enter hands admin's queued act records**, on the operator's
word of 2026-12-11 that every admin act on an agent writes a timed record to that
agent's trace (`weaver-admin-Spec` section 8). Where admin's queue holds records, the
enter names `acts`, carrying the `sha256` of the handed records' canonical form and
their `count`, and the records themselves cross in a memfd the enter carries as its last
`SCM_RIGHTS` descriptor, after the sink, the state channel's end where the member
stands, a state-form install's entries memfd and the laid schema's memfd, sealed against
every write, growth, shrink and further seal before it is sent, as the entries memfd is.
**The canonical form is the records in the queue's order, each one compact JSON object
of the floor's `AdminActRecord` (`weaver-types-Spec` section 4.2), each followed by one
line feed.** An enter hands from 1 to 256 records, the queue's oldest, and the rest wait
for the next, so the memfd holds at most 1,048,832 bytes, 256 records of at most 4096
bytes and a line feed each. The coordinator loop refuses before `load`, and before
reading it, a memfd past that bound or an enter whose `count` is 0 or above 256, then
judges the memfd against the enter's two, refusing the enter where they differ, and
authors one `admin.act` per record directly after `load`, in that order, before anything
else the run authors. An enter whose queue is empty names no `acts` and is handed no
memfd, and a diagnostic enter never names one, since a diagnostic run authors no `load`.
**The coordinator loop answers `Ready` only once the writer's committed boundary has
reached the last handed record's sequence** (`weaver-trace-Spec` section 6), so `Ready`
means every handed record was handed to the sink. **Admin removes the handed records
from its queue on `Ready` alone.** On every other outcome, a refusal before or after
`load`, a rollback, or a coordinator loop gone before `Ready`, the records stay queued
and are handed again at the next enter. **A record that passes the floor's judgment is
handed at least once and never dropped unwritten**: a record the coordinator loop had
already written stands twice, and a reader tells the repeat by its `act`. **The one way
a queued line leaves without a trace record is `unhandled`**, a line that fails the
floor's judgment, which admin logs and drops (`weaver-admin-Spec` section 8). Admin
never decides from the trace which records persisted, since the record is the service's
to hold and never admin's to read (`weaver-admin-Spec` sections 5 and 8).

**An enter that replays from a page carries the stream**
(`weaver-admin-operator-contract` section 8.21). It is a diagnostic enter, and it names
`replay`: the `source` (`session`, `run` and `through`), the number of `turns` in the
stream, and the `bytes` and `sha256` of the stream. The stream crosses in a memfd
holding exactly it, at most 64 MiB, sealed as the entries memfd is. **It is the last
descriptor, and no state channel's end is sent**: a replay stands no state member, so
nothing it does can reach the agent's state. The coordinator loop judges the memfd
against the enter's three, and then the stream by the judgment admin made of it
(`weaver-types-Spec` section 4.2), and refuses the enter before it records anything
where either fails. A `Seeding` enter never names `replay`.

**An enter that plays on is a serving enter**
(`weaver-admin-operator-contract` section 8.21.1), and its `replay` has one member more,
`go_on`: the `change`, as the ask gave it, and of the state's stream its
`bytes`, the count of its `lines` between its opener and its seal, and the last one's
`sequence`. That stream follows the first one in the same memfd, and `bytes` and
`sha256` beside `source` are the first one's alone. The enter names the save point in
`restore`, with `built_from` in it, and the state channel's end crosses as at every
serving enter. `land_changes` is false, and no `acts` and no `reset` are named. `Ready`
answers it before a gate stands and before anything is fed (`weaver-coordinator-Spec`
section 6.1).

**Fork beside the run, and end it.** Two directives of admin's, `Fork` and `EndFork`, on
the operator's approval of 2026-12-31 (`weaver-admin-operator-contract` section 8.23).

- **`Fork`** names the side run, `replay` as an enter that plays on carries it, whether
  the tables come from the member or from the second stream, and the lineage with
  `built_from` in it. Its descriptors are, in this order, the side run's sink, the
  sealed memfd of the streams, and the save point. The coordinator
  loop answers `Forking` once the new context stands, and feeds after it. It refuses
  `ActivityNotAtRest` in a turn, `OutOfOrder` in a run that does not serve or that has a
  fork, and `ForkRefused` with its cause. A refusal leaves the run as it was.
- **`EndFork`** carries nothing. `ForkEnded` answers it with the side run, the feeding's
  outcome and `lost`, once the run serves again. It refuses `OutOfOrder` where no fork
  stands, and `ActivityNotAtRest` in a turn.

`Left` carries `fork_cut`, the side run and `lost`, where the leave cut a fork.
`Observe` answers `fork` beside its state while one stands. The states are
`weaver-coordinator-Spec` section 6.3's.

**Enter the run.** Opened by admin. Admin directs the coordinator loop to enter,
supplying the session identity, the run reference, the kind of the binding, the trace
sink handle, which is the record's intake (`weaver-admin-Spec` section 5), the state
channel's end where the member stands, under a state-form install the sealed memfd of
the entries, the sealed memfd of the laid schema with its sha256 and byte count where
the declaration names one and the member stands under a serving or `Seeding` binding,
the sealed memfd of the queued act records where admin hands any, the SPU instruction,
the gate instruction where the kind declares a Gate, the state election the tee applies,
which admin resolves from the laid schema's `[election]` since the declaration's
`[state-election]` retired on the operator's ruling of 2026-12-11, the default election
under a diagnostic binding, the store election the member stands on, resolved to the
embedded engine where the declaration is silent, per `weaver-state-PRD` section 4, the
lineage of the save point the load restores, the manifest's latest, marked where it was
named at a restore, and none where no save point stands, the graceful leave's drain
bound and wind-down bound as the declaration's `[lifecycle]` sets them, each absent
where it is silent and absence meaning unbounded, the coordinator loop's only source for
timing S4 and S5 (`weaver-admin-Spec` section 3, the bounds), the turn-context election,
resolved to `continuous` where the declaration is silent and always present, which the
coordinator loop only records until a code act retires it, context management being the
loop's (`weaver-types-Spec` section 2), the loop admin found standing in the agent's own
folder where one stands under a serving binding, the wire file's path and the sha256 of
the bytes admin read, and none otherwise, and from the loop seam's version 7 every laid
loop in name order, each with its name, path, sha256 and `max_decodes`, as `loops`
(`weaver-types-Spec` section 4, `weaver-coordinator-Spec` section 2.5), and every
channel's current conversation as admin keeps it, each with its `channel`,
`conversation` and `uid`, in `channel` order, `[]` where none is set, as `conversations`
(`weaver-admin-Spec` section 4, a channel's conversation) (`weaver-admin-Spec` section
4, `weaver-types-Spec` section 4), beside it and apart from it the reset, where the
agent's last run did not end in a clean unload or was forced to end and its leave save
point could not be taken, that run and the reason, per `weaver-admin-Spec` section 3,
I4, whether or not a save point stands, the digests of the organ binaries admin started
and of the two it hands the worker to fork, the agent's SPU and the gate, the digest of
the declaration, and the cause, the uid sudo reports, on the operator's rulings on #50.
The state channel's end is the coordinator loop's half of the socketpair admin created
at the member's spawn, per the operator's ruling of 2026-08-26 carried at
`weaver-coordinator-state-contract`: admin couriers it and speaks on it never. Its
absence is the state leg not standing, never a refused load, and the two failure moments
read differently on purpose: a member whose spawn failed puts no end on the enter, and
one that died after the spawn is delivered and discovered as the closed pair the state
contract's dead-peer clause already covers. The instructions and the election are in the
directive because the ruling of `weaver-admin-PRD` section 6 gives admin no channel to
the SPU, the gate, or the state member, so if admin's intent for any of them does not
cross this seam it crosses nowhere. The kind is in the directive on the same argument
one step earlier: it decides which components the fan-out stands up, the fan-out is the
coordinator loop's, and a kind that does not cross here reaches no party that acts on
it. On a diagnostic enter the gate instruction is absent as a matter of shape rather
than omission, because the instruction names what the fan-out is to start and a
diagnostic fan-out starts no Gate. Which refusal catches a directive whose members
disagree with its kind is the Spec round's to place. The coordinator loop stands up an
empty working structure, authors its opening event, `load` on a serving binding and
whatever the diagnostic mechanism's own vocabulary names, which
`weaver-coordinator-Spec` section 9 and `weaver-diagnostic-PRD` section 6 hold open,
asks the SPU to admit against the instruction it was handed, and starts Gate last where
the kind declares one. It answers ready only when every step of the fan-out its kind
declares has confirmed, or it refuses, and a refusal names where the fan-out stopped, so
that admin rolls back what was built without asking a second question. The answer,
either way, closes the exchange and is the aggregate: one directive out, one answer
back, and the organs appear in the answer's content rather than as parties to this seam.

**Leave the run.** Opened by admin. `Leave` carries the cause, as the enter does, which
the coordinator loop records on its closing event, `forced`, and `rollback`, true only
on a load's rollback, each required on the wire with no default. **A leave is never
refused for activity**: one heard mid-turn is pending from that moment and the turn is
handled as below (`weaver-admin-Spec` section 3, S3 x unload and S3 x force-unload).

**Unforced, it is the graceful unload** (`weaver-admin-Spec` section 3, the graceful
unload, steps 2 to 7, and S2 x unload and S3 x unload). Where a tool call is out at the
gate, the coordinator loop first interrupts it (`ToolInterrupt`, the first outcome
winning); then it quiesces the gate (`Quiesce`, answered `GateQuiesced`) and refuses
through the gate each frame the gate flushes to it with `Unloading`, recording each as a
refusal of the leave (S4 x dialer request, I5). A turn in flight finishes what it can
without further input, the interrupted call answered `Killed { by: unload }` and the
turn's answer going to its caller (S4 x tool return and S4 x turn closes). It runs the
wind-down turn (S5). **The drain and the wind-down are unbounded unless the declaration
bounds them** (the operator's ruling of 2026-10-09 recorded on #1, `weaver-types-Spec`
section 2's `[lifecycle]`): past a declared bound the coordinator loop turns the leave
forced from where it stands, with no `forced_by`, the leave's `cause` staying the
graceful caller's, and comes down as a forced leave does. It lowers the gate (`Lower`,
answered `GateStopped`), takes the leave's save point through the four legs of
`weaver-coordinator-state-contract` section 2 and authors `save_point` (S6), then
releases the SPU and the member, authoring a `fault` for an SPU that dies in its release
and any recorder pressure, authors `unload` with `forced` and the release outcome, the
terminal event, drains the writer's queue to the stream, and answers `Left` naming the
save point as `SavePointTaken` does, so admin publishes it under the same ordinal rule,
with the same `forced` (S7). **`forced` is the leave's state at its end, per
`weaver-admin-Spec` section 3's definition** (directed forced, joined, a declared bound
passing, or a dead gate or SPU), the cause staying the graceful caller's where a bound
or a dead organ turned it. **Where the save point of a leave that stayed graceful is not
finished it answers `SavePointNotTaken`** naming the leg, authors nothing more, and
stays entered at rest with the gate lowered, the leave no longer pending (S6 x member
misses a save-point leg, and S9). A later unforced `Leave` from there goes straight to
the save point, the lower being done (S9 x unload).

**Forced, it stops the work and keeps the state** (`weaver-admin-Spec` section 3, the
forced unload, sole, and S10). The gate is lowered at once with no drain, a frame it
holds recorded refused and its connection closed (I5); a turn in flight is cancelled and
closes as a stop with `reason: unload`; no wind-down runs; the leave's save point is
taken as at any leave; the SPU and the member are released and `unload` is authored
last, with `forced` true and the release outcome; and the answer is
`Left` with `forced` true, naming the save point where it was taken and none where it
could not be, the miss then recorded as a refusal of the leave naming the leg.

**The load's rollback is its own row** (`weaver-admin-Spec` section 3, S1 x Leave): a
`Leave` with `rollback` true, which admin sends only to undo its own load, takes no save
point and runs no wind-down in any position, `Entered` included, since a `Ready` can
land just after admin's enter deadline and leave the coordinator loop `Entered` while
admin rolls back; on a serving binding it authors `unload` with `forced` true and the
load's cause, while Diagnostic keeps its own bracket rule (the coordinator loop's Spec
6.1.1). It answers `Left` with none. Admin leaves the marker as section 4's marker-write
rule gives (K1), and the rollback is the exemption I2 names. The directive marks it,
never the coordinator loop's position.

**A Diagnostic rollback can reach a still-pending Enter.** The exception to the ordinary
single-exchange ordering is the load's own forced rollback before Ready, as specified by
the coordinator loop's Spec 6.1.1 DIAGNOSTIC-SETUP-ROLLBACK. The coordinator loop
retains the original Enter and rollback identities. Unless an earlier Enter outcome was
already established, the original Enter closes NoResidency, meaning the aggregate was
withdrawn; that refusal is not a claim that device cleanup has finished. Only the
rollback's later Left confirms its completed cleanup. The two peers may be the same or
different; a lost or blocked Enter answer does not delay cleanup. Pending setup and a
refused partial Diagnostic run answer Observe as InTransition until cleanup, with
SavePoint and Stop OutOfOrder. A before-load refusal retaining no run keeps its existing
BeforeEnter/Unloaded observation. This adds no S1 operator verb, AgentState, wire
variant or timing field. The serving refused-run observation is outside this Diagnostic
election.

**`Left` carries `forced` and `no_state`**, each required on the wire with no default, `no_state` true where the run has no state to keep (every diagnostic binding, graceful or forced, and a serving run with no member seam), so a `Left` with no save point says on the wire whether there was nothing to keep or the save point was not taken; `forced` the leave's state at its
end per `weaver-admin-Spec` section 3's definition (directed forced, joined, a declared bound passing, or a dead gate or SPU), so every
invocation answered `Left` concludes by it, the first closing the marker as the leave
ended and the rest finding it closed (`weaver-admin-Spec` section 3, the conclusion), and the
answer's `forced`, the `unload` event's `forced` and its `forced_by` agree
(`weaver-admin-Spec` section 3, I2, the rollback excepted by name). A `Left` with no save
point is a forced leave whose save point could not be taken, a rollback's leave, a
leave under a diagnostic binding, or a leave of a serving run with no member seam, the
last three taking none. Admin concludes each `Left`, with a save point or none, forced
or not, as `weaver-admin-Spec` section 3's outcome table for the conclusion gives, one
row per combination: a `Left` with `no_state` true, every diagnostic binding and a
serving run with no member seam, closes `Closed`, nothing having been kept to lose, the forced leave whose save point was not taken closes `Forced`, and the
rollback leaves the marker as K1 splits it, `Open` once `load` is on the trace. **After answering left the
worker exits**, its run being its only purpose, and admin reads that exit as the run
lock's release (S8). The stream ends where the run did, finalized by nothing, per the
ruling of 2026-08-01. As with enter, the answer is the aggregate and the organs appear
in its content rather than as parties to this seam.

**Join the leave**, as of the lifecycle act (2026-10-09). Opened by admin's
`force-unload` when another invocation holds the invocation lock, so a force acts beside
the lock's holder only through this exchange or by ending the run's processes
(`weaver-admin-Spec` section 3, the forced unload, joining, and I1). `JoinLeave` carries
the forcing caller's cause and nothing else. **Where a graceful leave is pending** (S4
to S6) the coordinator loop turns it forced from where it stands, skipping what remains
of the drain and the wind-down, and comes down as a forced leave does; the leave's own
`cause` stays the caller who asked for it and the cause of the first force to turn the
still-graceful leave forced is recorded as `forced_by` on `unload`, a join into a leave
a declared bound already turned forced naming none; and the join and the leave's own
dialer are answered with the same `Left`, `forced` true (S4, S5, S6 x force-unload). A
later join receives the same `Left` and is named nowhere. **From S7 on**, the save point
taken or missed and the leave's outcome fixed, a join the coordinator loop holds at the
seal adds nothing to the record and is answered with the `Left` as it stands, its caller
concluding (S7 x force-unload; the conclusion), and a join after the unlink finds no
socket. **Where the pending leave is a force's or a rollback's** (S10, S1) the
`JoinLeave` is refused `OutOfOrder`, a second force having refused `InvocationInFlight`
at admin before it dials (`weaver-admin-Spec` section 3, S10 x force-unload). **A
`Leave` meeting a pending leave is refused `OutOfOrder`**, forced or not: the join is
the one overlap the operating envelope admits (`weaver-agent-PRD` section 6.1), and an
invocation killed mid-command gets admin's conservative answer, never a takeover
(`weaver-admin-Spec` section 3, outside the envelope). **The coordinator loop hears a
join in every wait of the leave**: the wait for `GateQuiesced`, the turn's finish, the
wind-down, the lower, the save point's legs and the unwind after them, so a forced leave
never waits on what remains (I3). **With no leave pending** (S2, S3, S9, or before the
enter) the coordinator loop refuses `OutOfOrder`, which tells admin the unload holding
the lock has not yet directed its leave, and the force retries the join while the lock's
recorded verb is `unload` (`weaver-admin-Spec` section 3, the forced unload, joining). A
join unanswered within the leave's bound (`weaver-admin-Spec` section 3) is a silent
coordinator loop, which admin ends without the lock (S11, and I3); this seam carries
nothing of that escalation.

**Stop the turn.** Opened by admin. Admin conveys the operator's intent to stop, one bit
and no work beside its cause, which the coordinator loop records on the stop's turn
close. A stop that finds no turn in flight closes no turn and changes nothing in the
agent, so admin writes it with its cause to its operations log instead. The coordinator
loop aborts the turn in flight, the turn closes with the stop reason marked in place of
a response, and the run stays open. The coordinator loop answers with the turn's fate,
aborted naming the turn it closed, or at rest because nothing was in flight, and both
are clean closes of the exchange rather than refusals, because the operator's intent is
satisfied by the state either way. The answer is given only after the close event is
placed, which is the announce-after-record discipline. Stop touches no run bracket. It
is the channel the operator interrupt of `weaver-coordinator-PRD` section 2 arrives on,
and it exists on this seam because the operator holds no other crossing. How the abort
lands at the decoder is the coordinator loop's interior and crosses nowhere on this
seam, and since 2026-09-22 the same holds of a tool running when the stop arrives: the
coordinator loop cancels the execution through `weaver-coordinator-gate-contract`
section 2 and answers here after the turn's close is placed, the promise above carrying
no invocation exception. **A stop that finds the turn held** (`state-management-spec-15`
VB-TRIPWIRE and VB-LOOP) writes the turn's `turn.path` `refused`, cause `stop`, before
the turn's close, so the record names why the hold ended
(`weaver-admin-operator-contract` section 8.17's invariants). A fault that closes a held
turn does the same with cause `fault`, before the turn's close, and so does every leave
the coordinator loop receives, graceful or forced, with cause `unload`, before the leave
goes on: a graceful leave aborts no turn, but it ends a hold.

**Answer the held turn**, added with `state-management-spec-15` on the operator's ruling
of 2026-12-16 at 02:54 UTC (OPEN-3): a person releases or refuses a held turn through
Weaver Web, and admin's root lines `release-turn` and `refuse-turn` (`weaver-admin-Spec`
section 4, the held turn) open this exchange. Admin sends `HeldTurn { answer, run, turn,
uid }`, `answer` being `release` or `refuse`, `run` and `turn` the envelope's strings as
the `held` record names them, and `uid` the uid sudo reports (`weaver-admin-Spec`
section 2, the cause), and nothing else: the person's principal never crosses
(`weaver-admin-operator-contract` section 8.17). The coordinator loop answers
`TurnReleased` or `TurnRefused`, naming the run and the turn, once it has authored the
`turn.path` record of that answer (`released`, naming the line of the answer and `uid`,
or `refused` with cause `person`, naming the same), the announce-after-record
discipline. It answers `NotHeld` where no turn of that identity is held in its run, and
`OutOfOrder` while a leave is pending. Admin waits at most 10 seconds for the answer and
answers `Unanswered` past it. **It implements the held turn's state table**, which
`weaver-admin-operator-contract` section 8.17 holds as the one authority:

| State | Event | Next | What the coordinator loop authors |
| --- | --- | --- | --- |
| Held | `HeldTurn` release for this run and turn | Released: the held ask returns to its loop | `turn.path` `released`, then the answer |
| Held | `HeldTurn` refuse | Refused: the pass halts `"held"` | `turn.path` `refused`, cause `person`, then the answer |
| Held | `hold_ms` passes | Refused | `turn.path` `refused`, cause `hold_ms` |
| Held | Stop or fault | Refused, then the turn's close | `turn.path` `refused` naming the cause, before the close |
| Held | A leave, graceful or forced | Refused, then the leave goes on | `turn.path` `refused` naming the unload, before the leave goes on |
| Held | The worker dies, or an escalation ends a worker that does not answer, before any leave reaches it | none: the turn ends with the run | nothing; no record of the hold's end is written |
| Held | `HeldTurn` naming another run or another turn | Held, unchanged | nothing; the answer is `NotHeld` |
| Not held | `HeldTurn` of any kind | unchanged | nothing; the answer is `NotHeld` |

Invariants: one hold ends once, by the first of these events, and a second answer to it
is `NotHeld`; **the deadline is checked first**: the coordinator loop reads its
monotonic clock against `hold_ms` before it honours an answer, so an answer arriving
after `hold_ms` passed, before the timer fired, writes `refused` naming `hold_ms` and
answers `NotHeld`; a held turn never goes on without `released` on the record; no
`turn.path` `refused` is authored after its turn's close; the answer never precedes its
record. The exchange touches no run bracket, opens and closes no turn, and is answered
from inside the held turn, which waits on it, as an observation is.

**Set a channel's conversation**, added on the operator's rulings of 2026-12-16 at 18:42
and 18:43 UTC: admin's root line `set-conversation` (`weaver-admin-Spec` section 4, a
channel's conversation) opens this exchange after it has kept the setting. Admin sends
`SetConversation { channel, conversation, uid }`, `channel` the route's `position`,
`conversation` the name or `null`, and `uid` the uid sudo reports, and nothing else.
The coordinator loop holds each channel's current conversation from the enter's
`conversations` and authors one `conversation.set` for each there (`weaver-trace-Spec`
section 3). On this exchange it replaces or clears the channel's conversation, authors
`conversation.set`, and answers `ConversationTaken` naming the channel, the
announce-after-record discipline. It answers `OutOfOrder` while a leave is pending and
under a `Seeding` binding, which serves no turn. Admin waits at most 10 seconds and
answers `next_load` past it, the setting kept in either case.

| State | Event | Next | What the coordinator loop authors |
| --- | --- | --- | --- |
| Serving, at rest or a turn in flight | `SetConversation` | the channel's conversation is the new one, or none for `null`, from that channel's next `turn.started` | `conversation.set`, then the answer |
| Serving, a leave pending | `SetConversation` | unchanged | nothing; the answer is `OutOfOrder` |
| `Seeding` | `SetConversation` | unchanged | nothing; the answer is `OutOfOrder` |

Invariants: the record precedes the answer; a turn's `conversation` is the one the
coordinator loop holds when it authors that turn's `turn.started`, so a change never
moves a turn in flight; the coordinator loop judges no channel against the routes, since
a channel that no route names starts no turn; admin writes no line of the record, and
the coordinator loop never reads admin's file.

**The coordinator loop's side of these two exchanges is a stub until the loop's code act
D4b** (`weaver-coordinator-Spec` section 2.5): it answers every `HeldTurn` `NotHeld` and
every `SetConversation` `OutOfOrder`, authoring nothing, and carries the enter's
`conversations` unread. Admin's side is whole, so its lines answer `NotHeld` and
`next_load` until then, as the two tables above read for a run that holds no turn and
one whose leave is pending.

**Observe the run.** Opened by admin, added 2026-09-04 per issue #435 as the observation
exchange this contract's parties named as owed on 2026-08-06. Admin asks what stands and
carries nothing. During pending Diagnostic setup or while a refused partial Diagnostic
run is retained for rollback, the coordinator loop answers `InTransition` under the
setup rule above and the coordinator loop's Spec 6.1.1. A before-load refusal retaining
no run keeps `Unloaded`. Outside those setup positions, the coordinator loop answers
`State` from its position: before any enter, `Unloaded` and no load. Entered, `Idle`
where no turn is in flight and `Active` where one is, with the load's facts beside the
state, the session, the run, the declaration's digest as admin read it at the enter, the
artifact, the elections the load stands under, the store the member stands on and
whether its end arrived, and the composing loop by binary and, where it is a file, path
and digest, and the declared drain and wind-down bounds the enter carried, each absent
where the declaration was silent (admin's unload reads its deadline from them,
`weaver-admin-Spec` 3.0, the bounds), the same facts the `load` event was authored from,
read from the run rather than the record. While a leave is pending, `InTransition`;
while the leave's invocation lives `show` answers `InTransition` without dialing, so an
`Observe` reaches a pending leave only where that invocation has died, outside the
envelope (`weaver-admin-Spec` section 3, the ladder). After a leave, `Unloaded` and no
load, the position being terminal. The answer is the coordinator loop's own word and
never a read of the deployment, it touches no bracket and authors no event, and an
observation arriving during a turn is answered from inside it, between tokens, as
`Active` with the load's facts, since 2026-09-05 per issue #441, so the answer is
trustworthy at every moment a dial is accepted, the one bound being the single token
whose decode is in progress. Where no worker answers the dial at all, admin has no
exchange to open and answers by `weaver-admin-Spec` section 3's ladder for `show`:
`InTransition` with the constituents named while the run lock is held, and `Unloaded`
only once it is free and no process of the agent stands, `InTransition` naming those
that do, the one place residency is read.

**An idle run's answer says how far behind the drive is** in writing state's changes
(`weaver-state-Spec` section 3.1), in `State`'s optional `changes` (`weaver-types-Spec`
section 4.2). The worker asks the state member for it as it answers, by the `behind` ask
(`weaver-coordinator-state-contract` section 2), and waits two seconds at most. **During
a turn it asks nothing**, so no turn waits for the figure, and `changes` is absent. It
is absent too where the member keeps no changes file or did not answer.

**There is no alert exchange, per the fault-carrier ruling of 2026-08-01.** A fault
the worker survives is a `fault` event, authored by the coordinator loop into the stream
like every other event, per `weaver-trace-PRD` section 3.1, and the stream is the
program's one fault carrier: the operator's tooling keys on it there and comes back
by running a verb, per the basic loop's section 2. Admin learns nothing of a fault,
holding
custody of the sink and comprehension of nothing. An earlier form of this section
carried the fault to admin as a fourth exchange, the alert, and the ruling retired
it: with one outbound path carrying every event in order, a second carrier for the
same fact was a channel earning nothing.

**A fault the worker does not survive is not a `fault` event.** Death is observed
through closure per section 4, and the coordinator loop does not report its own death.

**The fault's case set is closed**, as `weaver-types-Spec` section 6 records. A fault
reaches the record through the coordinator loop as author. This document binds nothing
of the set, the shape being the event kind's, per `weaver-trace-PRD` section 3.1.

**Handles cross once, in the enter exchange, under either kind.** None is
re-sent, revoked, or replaced. A coordinator loop that needs a handle it was not given
has a failed load rather than a second request to make, because there is no
exchange in which it asks for one. **The sink's count is one and does not
follow the kind**, both kinds authoring a record and the kind selecting the
mechanism the coordinator loop authors through, per `weaver-agent-PRD` section 6 as
ruled 2026-08-24. An act earlier that date had the handle crossing only for a
serving binding, on a reading the ruling replaced, and this sentence is the
correction rather than a second rule beside it. **The state channel's end
follows the leg rather than the kind**, per the operator's ruling of
2026-08-26: it crosses where admin stood the member and is absent where no
member stands, either kind standing the member per `weaver-agent-PRD`
section 6, and its absence reads as the leg not standing at the same site the
dead-peer conversion already covers.

**No exchange carries a path.** Admin sends handles and the coordinator loop never
learns a name, which is the handle discipline of `weaver-coordinator-PRD` section 5
stated as an obligation on the party that could break it.

**No exchange carries work,** in any form and under any framing, in either direction.

## 4. Ordering

- The ordering below is the worker's rather than any connection's: exchange state
  survives a connection closing, because connections come and go with verbs and
  the run does not.
- Enter is first and happens exactly once in a worker's life.
- Stop is valid only between a completed enter and a leave, and a stop arriving at
  rest answers at rest rather than refusing, a run whose unload stopped at its save
  point (`weaver-admin-Spec` section 3, S9) included.
- An organ fault before the enter aggregate is answered is a refusal on the enter
  exchange naming the arm, rather than a `fault` event, the report to admin and
  the account on the stream being two different things.
- Leave is terminal for the worker and is pending at most once. While one is pending
  (`weaver-admin-Spec` section 3, S4 to S7 and S10), every directive but `Observe`,
  answered `InTransition`, `JoinLeave` and a `Leave` is refused `OutOfOrder`. While the
  holder lives, admin's invocation lock refuses those verbs before it dials (I1); where
  it has died, outside the envelope, the coordinator loop refuses them here, admin
  answering conservatively (`weaver-admin-Spec` section 3, outside the envelope). An
  unforced `Leave` meeting a pending forced leave is refused `OutOfOrder`. A leave
  refused `SavePointNotTaken`, one that stayed graceful to its miss (a forced one
  answering `Left` instead), is no longer pending, and the run stands entered at rest
  for a retried or a forced `Leave` (S9).
- `JoinLeave` is valid only while a leave an `unload` directed is pending (S4 to S7),
  turned forced since or not, and is refused `OutOfOrder` otherwise: with no leave
  pending, before the enter included, and against a force's leave (S10) or a rollback's. Admin sends one only where the lock's recorded
  verb is `unload` (`weaver-admin-Spec` section 3, the forced unload, joining), so the
  coordinator loop never tells a force a holder's kind.
- Within the run, the record's order is `weaver-admin-Spec` section 3, I9: the
  coordinator loop authors `save_point` before `unload`, releases the SPU and the member
  before `unload`, any fault of that release and any recorder pressure authored before
  it, and authors `unload` last, nothing after it, per `weaver-trace-Spec` section 3.
- Messages within one exchange are ordered.
- An answer to enter arrives only after the working structure is standing, the
  model is admitted, and Gate is started, so admin may rely on a ready answer meaning
  the interior is serving rather than starting. The reliance is exactly as large as
  the fan-out, per section 3.
- An answer to leave arrives only after the queue is drained, so admin may rely on a
  left answer meaning what was admitted reached the stream. The `Left` a join receives
  is the same answer, sent after the same drain.
- A directive that arrives out of this order is refused and is not queued.

## 5. What each party supplies and guarantees

This section is derived from section 3 rather than prose beside it, because every
exchange payload change is a supplies change by construction, and a Spec writer reads
this list.

**Admin supplies** the session identity and the run reference for the run being entered,
the kind of the binding, resolved to serving where the declaration is silent, the trace
sink handle, the state channel's end where the member stands, the SPU instruction the
fan-out admits, the gate instruction the fan-out starts where the kind declares a Gate,
the state election the tee applies, resolved from the laid schema's `[election]`, every
kind with no payload path where the file carries none and under a diagnostic binding,
the laid schema's bytes in a sealed memfd with their sha256 and byte count where the
declaration names a schema and the member stands under a serving or `Seeding` binding,
none under a diagnostic one, the store election the member stands on, resolved to the
embedded engine where the declaration is silent, the turn-context election, resolved to
`continuous` where the declaration is silent, until a code act retires it
(`weaver-types-Spec` section 2), the loop it found standing, the wire file's path and
the digest of the bytes it read, judged on their descriptors, and none under a
diagnostic binding alone, a serving load with no loop folder standing being refused
`ConfigInvalid` naming `loop` before the enter (`weaver-admin-Spec` section 4), the
lineage of the save point the load restores, its digest, the run, sequence and last turn
it covers, whether it was named at a restore, where the load plays on from a replay the
source's session and the run and turn of its cut, resolved by admin from the save
point's stamp and the manifest's line and never the save point's path, beside it and
apart from it the reset, where the agent's last run did not end in a clean unload or was
forced to end and its leave save point could not be taken, that run and the reason,
whether or not a save point stands, on the operator's rulings of 2026-10-02 on #58, so
the coordinator loop names where its state came from without opening anything, the
digests of the organ binaries admin started and of the agent's SPU and the gate it hands
the worker, keyed by name, the declaration's digest as this crate read the file at the
inventory, so the run and the record can both name what they were built from, the
operator's uid as the root's `operator` key names it, as of 2026-10-06, the cause of
every load, unload, save point and stop, the uid sudo reports, whether a leave is forced
(by `force-unload` or by a load's rollback), whether it is a load's rollback
(`Leave.rollback`, which admin sets and the coordinator loop never infers from its own
position, per section 3), the forcing caller's cause on a join, the engine libraries'
directory where the agent's root names one, and the intent to stop. Admin never writes
the trace: it hands these facts to the coordinator loop, the single writer, as it hands
the declaration's digest, and its own act records the same way, queued and handed at the
next enter (section 3).

**`land_changes` on the enter says whether the state member lands what the last run did
not save**, over the save point that this lineage names, or over an empty store where it
names none (`weaver-admin-Spec` section 4, `weaver-state-Spec` section 3.1). It is
always present. The reset is still named, and the `load` event says in `changes` whose
changes were landed and how many.

**Admin guarantees** that the trace sink handle it passes is a connection to the
weaver-admin service's intake, opened for this run and admitted by the service
(`weaver-admin-Spec` section 5), that a state-form install's memfd is sealed and holds
the entries `install-state` judged, a table's rows judged against the laid schema among
them, that a schema memfd is sealed and holds exactly the bytes the inventory read from
the laid file and judged against the declaration's digest and the floor's schema
grammar, that an act records memfd is sealed and holds only records its queue held that
passed the floor's `AdminActRecord` judgment, in the queue's order, that the run
reference distinguishes this run from every other run of that session, distinctness
being the guarantee rather than any particular rendering of it and the session possibly
spanning agents, and that the boundary the worker runs inside exists and is correct,
because admin verified it before the worker started and is the only party positioned to.
The guarantee is of verification rather than of authorship, since the boundary is the
operator's artifact. It guarantees that no directive carries work of any kind. It
guarantees that a `force-unload` acting beside a holder of the invocation lock acts only
through `JoinLeave` or by ending the run's processes, never through publication or the
marker while the holder holds the lock; that any caller answered `Left` publishes and
writes the marker only once it holds the invocation lock itself (the conclusion); that
where it ends the run's processes it writes the marker `Forced` only after they are
gone; and that every marker write follows `weaver-admin-Spec` section 6's marker-write
rule, under the invocation lock, the marker read first, one another run's or already
closed for this run left alone (`weaver-admin-Spec` section 3, I1 and I3).

**The coordinator loop supplies** its readiness as the aggregate of the enter fan-out,
its confirmation of departure naming the leave's save point where it took one and
whether the leave came down forced, the same confirmation to a join, a save point's
report (digest, finished name, covered position and the event's trace position) or the
leg that missed, the turn's fate on a stop, and its state with the load's facts on an
observation.

**The coordinator loop guarantees** that every connection is credential-checked at its
accept, before any byte is read, and that a peer that is not root is refused, per
section 2. It guarantees that every handle it accepts is accepted withheld from its
children, per section 2, **which is an obligation on the receiving call and cannot be
met by the sender.** It guarantees that it authors the run's bracket events, that it
writes only through the handle it was handed, that it resolves no path, and that a ready
answer is given only after a standing working structure, an admitted model where the
kind declares one (a `Seeding` binding declares no SPU and admits none, section 3), and
every further component the kind declares started, the gate where one is declared. An
enter that plays on is the one exception: its ready answer comes before the feeding, and
its gate starts after it (section 3). It guarantees that a refusal names where the
fan-out stopped, so that admin rolls back on the answer alone. It guarantees that a
fault the worker survives is authored to the stream as a `fault` event, per the
fault-carrier ruling, and that no run blocks on anything downstream of the emission but
at the two points `weaver-coordinator-Spec` section 4 names, the service's hold and its
full buffer. It guarantees that a stop answer follows the close event it reports, so the
record holds the abort before the channel does. It guarantees that `Left`'s `forced`,
the `unload` event's `forced` and its `forced_by` agree (`weaver-admin-Spec` section 3,
I2, the rollback's leave excepted by name), that every wait of a pending leave hears a
join (I3), and that every frame the gate admitted is answered, recorded refused, or
recorded as a turn the unload stopped, before the leave's save point is taken (I5). It
guarantees that an enter naming a wire file runs that loop or refuses, and is never
served by any other loop in its place: a worker handed no launcher, or an enter under a
diagnostic binding, refuses before the load, `ConfigInvalid` naming `loop`. A serving
enter naming no wire file refuses the same before the load, so no serving run turns
without a loop. A loop that does not start, whose launcher refuses or whose `hello` is
not the one expected, refuses after the load, `ConfigInvalid` naming `loop`
(`BindFailed` where the fork itself fails), and the load rolls back
(`weaver-coordinator-Spec` section 2.5).

**Non-inheritance is the receiver's, and only the receiver can supply it.** The flag
rides the handle rather than the open file description, so it does not cross with
a passed handle and the receiving call is the one place it exists. It is a behavior
rather than a type property on the receive path, so it takes the perturbation-verified
test apex section 11 asks for rather than a compile-time pin. What can be pinned is
the shape: one receive site, taking no flag argument, returning a handle the rest of
the crate cannot construct another way.

**Neither party guarantees the stream's tail.** `weaver-trace-PRD` section 4.2
forfeits the writer's queue to process death and bounds the depth by the deployment,
so an answer to leave covers what was drained and an abrupt exit covers nothing. The
service holds what the writer wrote until Weaver Web takes it, in RAM alone, so a
service that stops, or a machine that loses power, loses the lines not yet taken
(`weaver-admin-operator-contract` section 8.5.5).

**The sink carries two flow lines back, and nothing else**, on the operator's approval
of 2026-12-17. The sink is the weaver-admin service's intake (`weaver-admin-Spec`
section 5): the coordinator loop writes the record into it, and the service sends on it
only `{"hold":{}}` and `{"go":{}}`, each one JSON object on one line. **A run starts
unheld.** After `hold` the coordinator loop begins no new turn until it reads `go`: a
frame the gate admits waits for its turn, and a turn already running goes on to its
close (`weaver-coordinator-Spec` section 4). The service sends `hold` only under the
`hold` setting Weaver Web set for the agent, when the lines Weaver Web has not taken
pass the buffer less its last 8 MiB, and `go` when they fall to half the buffer
(`weaver-admin-operator-contract` section 8.5.2). **`hold` stops no write, and a turn
waits on the record at two points and no others**: before it begins, while the service
holds the agent (`hold` until `go`), and inside it, at a record's submit, only where the
service has stopped reading past its full buffer and the recorder's queue has filled
behind it (`weaver-trace-Spec` section 6). Both arise under the `hold` setting alone:
under `mark_gap` the service never holds and never stops reading, and no turn waits
(`weaver-admin-operator-contract` section 8.5.2). A line on the sink that is neither
`hold` nor `go` is a fault the coordinator loop records and otherwise ignores, and the
agent never reads its own record back on it.

## 6. Failure

Refusals are typed and enumerable, and every one of them is the coordinator loop
refusing an ask, because admin answers nothing. The cases:

- the dialing peer's credential is not root, and the connection is refused at the
  accept before any exchange opens
- the sink handle is absent, unusable, or not a connected stream socket,
  the state channel's end being no refusal ground: its absence is the leg not
  standing, per section 3
- a `Seeding` enter naming `entries` whose `count` is above 8192, or whose memfd is
  absent, is past 67108864 bytes, lacks one of its four
  seals, or holds bytes that do not digest to the enter's `sha256` or parse as the
  canonical form with its `count`, refused before `load`; and one whose entry did not
  read back, refused after `load` and before `Ready` (`weaver-coordinator-Spec` section 6.1)
- an enter naming `schema` whose `bytes` is 0 or above 65536, or whose memfd is absent,
  is past 65536 bytes, lacks one of its four seals, or holds bytes whose count or sha256
  is not the enter's or that are not UTF-8, or one naming `schema` under the diagnostic
  binding, refused before `load`, and one whose member refuses the schema at
  its open, a named query it cannot prove among it, refused as the member's refusal
  (`weaver-coordinator-state-contract` section 2)
- an enter naming `acts` whose `count` is 0 or above 256, or whose memfd is absent, is
  past 1,048,832 bytes, lacks one of its four seals, or holds bytes that do not digest to the enter's `sha256` or parse as the canonical form with
  its `count`, or one naming `acts` under the diagnostic binding, refused before `load`
- an enter naming `replay` whose memfd is absent, is past 64 MiB, lacks one of its four
  seals, holds another count of bytes than `bytes`, with `go_on`'s `bytes` added where
  the enter plays on, or whose first `bytes` do not digest to `sha256`, whose stream
  does not judge or holds another number of turns, or one naming `replay` under a
  `Seeding` binding, under a serving one without `go_on`, or with it and no save point,
  refused `Malformed` with nothing recorded
- a sink that did not commit the handed act records within 10 seconds of the last one's
  submit, as where the service, holding the agent past its full buffer, reads none
  (`weaver-admin-operator-contract` section 8.5.2), the drain run directly after them,
  refused after `load` and before `Ready` as `DescriptorsUnusable`, the records staying
  queued (`weaver-coordinator-Spec` section 6.1)
- an organ the enter fans out to refused, and the refusal names which organ and
  carries its reason, so the aggregate answer is one refusal rather than a report to
  parse
- a further model named under `spu-instruction.consults` did not stand, refused
  `ConsultRefused` with its `name` and, as `reason`, what the same failure of the
  decoder gives, after `load` and one turnless `fault` (`weaver-coordinator-Spec`
  section 3)
- a diagnostic enter, or one whose `replay` plays on, whose instruction names a further
  model, refused `ConfigInvalid` naming `spu-instruction.consults` with nothing recorded
- the directive is out of order for the channel's state: a `JoinLeave` with no leave
  pending, or against a force's or a rollback's leave; and, while a leave is pending, any directive but `Observe` (answered
  `InTransition`) and `JoinLeave`, a `Leave` of either kind included
- activity is not at rest, so no save point is taken on demand (`weaver-admin-Spec`
  section 3, S3 x save-point); a leave is never refused for activity
- the leave's save point is not finished on a leave that stayed graceful to its miss
  (one a join, a declared bound or a dead gate or SPU turned forced answers `Left` with none instead), which names the leg and
  leaves the run entered at rest with the gate lowered (S9)

`Unloading` is no refusal on this seam: it is the coordinator loop's answer through the
gate to a request the drain meets, per `weaver-coordinator-gate-contract`.

**A stop at rest is not a refusal.** Nothing was in flight, the intent is satisfied
by the state, and the answer says at rest. The out-of-order case above still covers a
stop before enter or after leave.

What a refusal leaves behind is scoped by the authoring point of the fan-out. Before the
`load` event is authored, a refusal leaves the coordinator loop in the state it was in
before the directive: no run was entered, no bracket was opened, and the stream never
shows a run that was not entered. After the `load` event is authored, a refusal from a
later arm leaves the authored bracket on the stream with no `unload` behind it, a
truthful account of a load that did not complete rather than corruption to repair, per
`weaver-admin-PRD` section 5. The exit itself does not change: the coordinator loop
reports where the fan-out stopped, admin unwinds and publishes no state, and nothing
reaches back to erase what was authored.

**A worker that dies is not a refusal.** Admin observes the process exit and the
channel closure together, and what that leaves on the stream is a run whose `load`
has no `unload`, a truthful account of a death rather than corruption to repair,
per `weaver-admin-PRD` section 5. **The worker's death** while a leave is pending ends
the run with no `Left`, and the marker stays `Open` (`weaver-admin-Spec` section 3, S4 to
S10 x the worker dies, I2 and I4): a run whose record holds no `unload` never answered
`Left`, and a worker's death in S2 to S7, S9 or S10 is S8b as far as admin can tell (`weaver-admin-Spec` section 3: the worker gone, no `Left`, the marker `Open`, S0d once the run lock frees).
**The member's death, the worker alive,** ends nothing: it is the dead peer of
`weaver-coordinator-state-contract` section 5, so in S4 to S6 the leave goes on and its save
point misses `MemberDead` at S6, a leave that stayed graceful answering
`SavePointNotTaken` and standing in S9, a forced one answering `Left` with `forced` true
and no save point; and in S7 a member whose seam is found dead at the release reads
`Unconfirmed` in the `unload` event's release, with no `fault` authored at the release.
A loss found before it, at a turn's close or by the leave's save point, is the one
`fault` `state_lost` (`weaver-coordinator-Spec` section 4; `weaver-admin-Spec` section 3, S4
to S10 x the member dies, the worker alive).

**Nothing on this seam retries, but the join.** A refused directive returns to admin,
which either rolls back or reports. A coordinator loop that retried an author, or an
admin that re-sent a directive after a refusal, would put two attempts behind one
operator intent. The one retry is a `JoinLeave` refused `OutOfOrder` while the lock's
recorded verb is `unload`, the leave not yet directed (`weaver-admin-Spec` section 3,
the forced unload, joining).

## 7. Prohibitions

**On admin.** It sends no work, in any form and under any framing, and a run in progress
narrows nothing about that. It sends no path. It asks for no event to be authored on its
behalf. Into a running turn it conveys the operator's intent to stop or to leave and
nothing narrower, because the abort's mechanics are the coordinator loop's, per
`weaver-admin-PRD` section 3: a graceful leave waits for the turn's close rather than
racing it, and a forced one has the coordinator loop cancel the turn as a stop does
(`weaver-admin-Spec` section 3, S3 x unload and S3 x force-unload).

**On the coordinator loop.** It opens no exchange at all, the alert retired to the
stream by the fault-carrier ruling, and this is the prohibition that replaces the older
one that it initiates nothing. It writes nothing outside an exchange. It does not
resolve a trace path or accept one. It does not report its own death. It announces
nothing it has not first recorded. It asks admin for nothing, because a notification
carrying a request is a control surface wearing a notification's clothes. It does not
treat a directive as authorization for anything beyond the directive, which is the shape
a lifecycle channel would grow a control surface through.

**On both.** Neither party carries a fact about the other's interior. Admin does not
know what a turn contains and the coordinator loop does not know what a boundary is made
of, and the exchanges above are the whole of what either learns.

## 8. Vocabulary

**Drawn from `weaver-types`:** `organ-envelope`, `lifecycle-directive`,
`lifecycle-answer`, `lifecycle-refusal`, `peer-identity` as of the inversion ruling of
2026-08-05, because the identity the coordinator loop reads at every accept is the
floor's, `model-binding` and `residual-readout-election` as of the route act of
2026-08-10, `gate-instruction` as of 2026-08-17, `state-election` as of 2026-08-19,
`field-election` with `surprisal-election` as of 2026-08-21, `binding-kind` as of
2026-08-24, and `HandedActs` with `AdminActRecord` as of the operator's word of
2026-12-11, the shape of the act records an enter hands, which the coordinator loop
re-renders as `admin.act`'s payload. The observation exchange of 2026-09-04 draws
nothing further: its directive is a case of `lifecycle-directive`, its answer the
`State` case of `lifecycle-answer` grown to carry the load's facts, both the floor's.

```graph
edge: draws
from: weaver-admin-coordinator-contract
to: peer-identity

edge: draws
from: weaver-admin-coordinator-contract
to: organ-envelope

edge: draws
from: weaver-admin-coordinator-contract
to: lifecycle-directive

edge: draws
from: weaver-admin-coordinator-contract
to: lifecycle-answer

edge: draws
from: weaver-admin-coordinator-contract
to: lifecycle-refusal
```

**`model-binding` and `residual-readout-election` are drawn as of the route act
of 2026-08-10, and the first was owed from the cut.** The enter directive has
carried the model binding since this contract was written, and a payload term
the clause never named left the interface short of the completeness apex
section 5.3 demands. The election joins it because admin holds no channel to
the SPU, per `weaver-admin-PRD` section 6, so what the SPU judges at admit
crosses this seam first or crosses nowhere. Both are fields of the agent's
configuration, defined at `weaver-types-PRD` section 2.1, and both cross inside
`spu-instruction`, the section `weaver-types-Spec` section 2 shapes. The
section is representation rather than a term of its own, so the draws name the
definitions and not the grouping.

**A lifecycle refusal is clerked where the run stands, 2026-08-22.** Per the
operator's ruling that a refusal is clerked in one kind for every seam. An
enter refused after its bracket has been authored reaches the record as a
`refusal` naming this seam and carrying `lifecycle-refusal`, authored by the
coordinator loop into the run, per `weaver-trace-PRD` section 3.1's twenty-first
kind. The refusal still travels to admin in the answer, unchanged, and the
record gains what the answer alone never left behind.

**The run stays entered and the refusal does not unwind it.** A bracket that
stands is a run in place, and what unwinds it is the operator's `leave`,
arriving later as its own directive: the refused enter leaves a run holding
what it forked, which is why dropping it here would orphan those processes
and leave the bracket unclosed. **So the refusal is an event inside a
standing run rather than a last word before teardown**, and the close that
ends the bracket is the leave's.

**An enter refused before its bracket stands reaches no record at all**, and
this act does not change that. The `load` event opens the run, a refusal
falling earlier has no run to author into, and no later event can carry it.
**The refusal reaches the operator's answer and nothing else**, which is a
hole named here rather than closed, since closing it means authoring into a
run that does not exist.

**`field-election` and `surprisal-election` are drawn as of 2026-08-21, and
the first was owed from the act that defined it.** Both cross inside
`spu-instruction` beside the binding, and both reach the SPU by this seam
first or by none, which is the route act's own argument applied to the two
elections added after it. The field's election was defined on this date and
drawn by neither contract it crosses, so the graph carried a definition no
seam admitted to carrying while the SPU judged its depth at admit. **The
rule that catches this is `weaver-types-PRD`'s**, that a field the SPU
judges is a field that reached it across a seam, and it was stated for the
readout and not applied to what followed.

**`gate-instruction` is drawn as of 2026-08-17, and the route act named it
owed.** It crosses inside the same directive as the two above and had the same
gap: the enter directive has carried it since the fan-out was drawn, per
sections 3 and 5, and a payload term the clause never names leaves the interface short
of the completeness apex section 5.3 demands. The argument is the election's,
one seat over: admin holds no channel to the gate, so the instruction that
names the seams the gate holds crosses this seam first or crosses nowhere, and
the coordinator loop carries it to the gate spawn. The definition is
`weaver-types-PRD` section 2.1's, and this contract is the third to draw it,
after the two gate seams that consume it.

```graph
edge: draws
from: weaver-admin-coordinator-contract
to: model-binding

edge: draws
from: weaver-admin-coordinator-contract
to: residual-readout-election

edge: draws
from: weaver-admin-coordinator-contract
to: field-election

edge: draws
from: weaver-admin-coordinator-contract
to: surprisal-election

edge: draws
from: weaver-admin-coordinator-contract
to: gate-instruction
```

**`state-election` is drawn as of 2026-08-19, with the declaration act that
adds it to the enter.** The argument is the standing one, a third seat over:
admin holds no channel to the state member, so the election the tee applies
crosses this seam first or crosses nowhere, and a payload term the clause
never named would leave the interface short of the completeness apex section
5.3 demands. The definition is `weaver-types-PRD` section 2.1's, the shape is
`weaver-types-Spec` section 2's, and the shape's groupings, `StateElection`
and `ElectedKindConfig`, are representation rather than terms of their own,
per this section's standing rule: the draws name the definitions and not the
grouping. Since the operator's ruling of 2026-12-11 that the tee's filter is part of the
schema, admin resolves the election from the laid schema file's `[election]`, the same
grammar, and the declaration's `[state-election]` is retired (section 3), so the term
crosses unchanged and only its source moves.

```graph
edge: draws
from: weaver-admin-coordinator-contract
to: state-election
```

**`binding-kind` is drawn as of 2026-08-24, with the act that adds it to the
enter.** The standing argument holds in a shorter form than any seat's: the
kind decides which components the fan-out stands up, the fan-out is the
coordinator loop's, and a kind that does not cross this seam reaches no party that acts
on it. The definition is `weaver-types-PRD` section 2.1's, per
`weaver-agent-PRD` section 6 as amended this date, and it crosses at the
directive's top level rather than inside any instruction, because its consumer
is the coordinator loop itself and no organ reads it.

```graph
edge: draws
from: weaver-admin-coordinator-contract
to: binding-kind
```

**Drawn from `weaver-traits`:** nothing. The clause is present with that answer
because `weaver-types-PRD` section 5 asks for it even when it is empty.

**`organ-envelope` belongs to the floor and not to this seam,** because it is the
carrier every organ contract draws rather than a thing admin and the coordinator loop
agreed on between themselves. It is named here because this was the first contract to
need it. The definition stays in `weaver-types` and the mechanics it serves live in
`weaver-organ-channel`, per `weaver-types-PRD` section 2.3.

**`peer-identity` is drawn as of the inversion and `authorization-predicate` still
is not, each stated rather than left to edges.** This seam authenticates by
credential per section 2, and what the coordinator loop reads at accept is the floor's
`peer-identity`. The rule it applies is fixed at root rather than configured, so no
predicate definition is reached and `authorization-predicate` stays undrawn.
`weaver-types-PRD` section 2.2 rested its scoped claim on this contract being the
counterexample to a universal, and this act re-aims that claim in the same batch,
the counterexample having inverted.

**Drawn from `weaver-trace`:** nothing. No event kind, envelope field, or payload
shape crosses this seam, and this contract names no field of the record's envelope.

**The definitions land in `weaver-types` and were owed by the act that wrote this
section, four of them, the fifth having left with `harness-alert`.** `weaver-types-PRD`
section 4 rules that wire vocabulary is absent on demand and that the shared
representation arrives when the first socket contract is written. This is that contract,
so the demand exists now and the definitions belong to the floor rather than to either
party, since admin and the coordinator loop both need them and neither may depend on the
other. The records below belong in `weaver-types-PRD` section 4 and are written unfenced
deliberately, so that a mapper reading this document does not ingest records this
document is not the source of:

    node: organ-envelope
    kind: vocabulary

    node: lifecycle-directive
    kind: vocabulary

    node: lifecycle-answer
    kind: vocabulary

    node: lifecycle-refusal
    kind: vocabulary

    edge: defines
    from: weaver-types
    to: organ-envelope

    edge: defines
    from: weaver-types
    to: lifecycle-directive

    edge: defines
    from: weaver-types
    to: lifecycle-answer

    edge: defines
    from: weaver-types
    to: lifecycle-refusal

Four definitions and no more. A carrier, a directive with its cases, an answer with
its cases, and a refusal with its cases is what sections 1, 3, and 6 demand, and a
fifth added because a fifth felt tidy would be a reserved slot in data form. The
stop exchange adds a case to `lifecycle-directive` and a case to `lifecycle-answer` and
adds no fifth definition, which is the enumeration growing where the shape already
lives, and the join exchange of the lifecycle act does the same: `JoinLeave` is a case
of `lifecycle-directive` and `Left`'s `forced` a required member of a case that stands, per
`weaver-types-Spec` section 4.2. `Quiesce` and `GateQuiesced` are cases of the same two
enumerations that cross the gate's seam and not this one. `harness-alert` was the fifth until the fault-carrier ruling of 2026-08-01
retired the alert exchange, the fault travelling as a `fault` event on the stream,
and the definition left `weaver-types-PRD` section 2.3 in the same act.

## 9. What this document changes elsewhere

Named here because a document whose revision reaches other documents and cannot be read
for the reach is a trap. These are owed by this act and belong in `weaver-admin-PRD`
section 11's register.

- `weaver-admin-PRD`. The seam is bilateral and the charter says so. That is a
  statement about admin being an organ rather than a statement about alerts.
- `weaver-admin-PRD` section 10. The handle cell is unchanged in count, because one
  pair still carries the seam, and unchanged in its exit condition.
- The G4 union grew from three values to five with the duplex rewrite of this
  contract, which drew `organ-envelope` and `harness-alert` where the simplex form
  drew three. The count of contracts is unchanged, both crates remain party to one,
  and an earlier form of this line said the union was unchanged by reading the first
  fact for the second.
- **The union stands at five again by a different route, as of 2026-08-05.** The
  fault-carrier ruling of 2026-08-01 retired `harness-alert` and left four, and the
  inversion of this act adds `peer-identity`, the identity the coordinator loop reads at
  every accept. No definition is owed to the floor by either move: `peer-identity`
  is defined at `weaver-types-PRD` section 2.2 and `harness-alert`'s definition left
  that charter with the exchange. The four definitions section 8 lists unfenced are
  what this contract's own act owed and remain four.

**Three of these landed on 2026-07-31 and are struck rather than deleted, so that a
reader of an earlier revision can tell a closed item from one that was never there.**

- `weaver-types-PRD`. Two definitions were added to the three already owed, and
  `organ-envelope` is marked as floor vocabulary rather than as this seam's. Landed in
  section 2.3, which is where that charter keeps definitions, rather than in section 4,
  which is where this list said they would go and where only the departure argument
  lives.
- `weaver-coordinator-PRD`. The coordinator loop opens exchanges, and the alert emit
  point is not designed on the assumption that the record is its only sink. Landed in
  section 4, beside the seam table the clause describes.
- `weaver-agent-PRD`. The organ definition, its two properties, and the coordinator loop
  as hub rather than spoke. Landed as invariant 5.4, taken early as a named exception to
  Working Process section 7 and recorded as such in apex section 5. This is the one item
  on this list that was registered and not applied under the apex rule, and the
  exception is what released it.

**Landed with the fifth revision, recorded rather than owed,** because the batch of
2026-07-31 carried every party in one act:

- `weaver-admin-PRD` sections 3, 4.1, and 8. The activity-control split, the
  handle payload at load, and the operator surface's stop conveyance.
- `weaver-coordinator-PRD` section 2. The interrupt's citation.
- `weaver-trace-PRD` section 3.1 and `weaver-coordinator-trace-contract` section 3. The
  `turn.closed` payload states its close kind.
- The `weaver-agent-PRD` correction list, deposited at review rather than by this
  act and cited by substance rather than position: the gate binds no network socket,
  restated at the apex re-authoring.
