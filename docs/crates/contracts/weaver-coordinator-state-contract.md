# weaver-coordinator / weaver-state - contract

**Status:** MERGED. In `main` and the source of truth.

**Date filed:** 2026-08-18
**Document ID:** `weaver-coordinator-state-contract`
**Editorial:** Per the Working Rules.
**Landing PR:** #619

---

## Parties

- **`weaver-coordinator`, the feeder and the asker.** Applies the tee of `weaver-trace-PRD`
  section 11 and sends what it elects across this seam. The only party that will ever
  ask, its loop asking through it. Decides what any held fact is worth, when a save
  point is taken or restored, and what to do with an answer, and carries the agent's
  laid schema, the tee's election among it, which Weaver Web writes and nothing on the
  agent's side changes, on the operator's rulings of 2026-12-11. The loop is state
  management, per `weaver-agent-PRD` section 5.5, and its judgments are the
  coordinator loop's to carry and never this seam's to hold an opinion about.
- **`weaver-state`, the custodian.** Receives the distillate, holds it organized in the
  shape the agent's laid schema admits, answers asks, and writes or restores a save
  point when asked. Transforms as part of organizing, per its charter, and decides
  nothing.

No third party reaches this seam. The model has no path to it, per
`weaver-state-PRD` section 2, and no other crate holds an end.

**This seam is a wire.** State crosses a process line, per apex section 9's
re-entry door, so this contract governs a protocol on a transport: a connected
Unix socketpair, stood at load, authenticated by descriptor possession per the
first invariant's rule for a channel with no name, per the operator's ruling of
2026-08-26. Admin creates the pair at the member's spawn and speaks on neither
end: the member inherits its end with its process, the coordinator loop receives the
other inside the enter directive beside the trace sink that already crosses
there, and no name exists for any third party to find, replace, or dial. A
standing of the channel is a load's pair, and a reopened channel is the next
load's new pair.

```graph
node: weaver-coordinator-state-contract
kind: document

edge: party
from: weaver-coordinator-state-contract
to: weaver-coordinator

edge: party
from: weaver-coordinator-state-contract
to: weaver-state
```

## Vocabulary

Every contract names the vocabulary it depends on, grouped by the crate that
defines it. A contract without this clause is not a valid contract, and a group
is stated even when empty.

**From `weaver-trace`.** The `canonical-event`, defined at `weaver-trace-PRD`
section 2.3, and its envelope fields: `session`, `run`, `turn`, `kind`, and
`sequence`, spelled as that crate's canonical form spells them. The distillate
is a projection of the canonical form and never a reshaping of it, so every
name that crosses this seam is a name the record already carries. The coordinator loop
draws it.

**From `weaver-types`.** The schema file's grammar, `weaver-types-Spec` section 2.1, in
which the opener's `schema` is written: the coordinator loop carries the file's bytes
and state parses them. The term is this seam's own and is defined below, so no edge
names a node of that crate. The distillate's shape is this seam's own too, and the floor
carries no member for it, per the custody rule of apex section 5.2: the floor carries
only what the coordinator loop itself consumes, and what crosses here is consumed by
state.

**From `weaver-traits`.** The message model. A pair elected from a message kind's `role`
or `content`, and every pair of a message kind that crosses whole, carries that member
of a conversation message in the shape that crate defines, and this contract does not
redefine it. The coordinator loop renders the message from it and state reads the pair
through it, so the name crosses in both directions. It is floor on the coordinator
loop's own consumption, the coordinator loop being the party that reads a message as a
message, so state drawing it adds no member to the floor, per apex section 5.2.

**From `weaver-spu`.** Three members of the generation measurement, `perplexity`,
`entropies` and `surprisals`, in the spelling and with the absence `weaver-spu-Spec`
section 6 gives them, which is authoritative where this clause and that section
disagree. A pair elected from `model.measurement` at one of the three carries that
reading as the SPU rendered it, and an unproduced reading crosses as no pair at all.
The measurement's other members are the SPU's too and are named here once that
section spells them, until when they cross as values this contract does not name.
State reads the three member by member and the floor carries no measurement shape,
the coordinator loop consuming none of it.

**This seam's own.** Five terms. The `election`: the seam's opener, the session the load
declared, the agent's laid `schema`, and, beside them, three facts the load declared
about what crosses. Whether every kind crosses carrying its envelope or only the kinds
named do, which kinds are named, and the payload key paths elected for each. It is sent
whole at every standing of the channel and never per event. **The same three facts are
written into the record**, on the `load` event's payload per `weaver-trace-Spec` section
3, so a reader of a finished record knows the rule this seam carried without being told
it. **The first of the three is a term of this seam and not a shorthand for the other
two**: a deployment electing every kind and no paths is saying something a list of kinds
cannot say, and the record that flattened it into a list would be recording a different
rule. The record carries the rule and not the session, which rides the opener by the
clause below and reaches a reader from the envelope of every event. That matters to
nobody standing this seam and to everyone replaying it: a replay preloads under the rule
the record names or it preloads a different session under a rule of its own. **The
session rides the opener rather than the ask**, per the operator's ruling of 2026-08-20
on the custody defect: it is a load-declared fact standing for the channel's life, the
same shape as the election it sits beside, and a restarted member relearns it with its
reopened channel exactly as it relearns the election. An asker naming its own session on
every question would put the fact on the wire per ask and would make the asking loop
state something it has no reason to know. What the member does with it is its own, per
section 2: each standing ask answers within the declared session by its own definition,
the store holding no boundary between sessions of its own. The `distillate`: one
distilled event, carrying the envelope whole and the elected payload pairs beside it,
each pair a payload key path and the value the canonical JSON held at it. The `ask`: one
question the coordinator loop puts to the holdings on the standing channel, carrying a
name from the closed vocabulary section 2 enumerates. The `answer`: the custodian's one
reply to one well-formed ask, sent only when asked and at no other time. The `schema`:
the agent's laid schema, the schema file of `weaver-types-Spec` section 2.1 that Weaver
Web writes and admin lays in the agent's territory and carries on the enter, declaring
the tables beside the neutral substrate with their keys and columns, the tee's election
and the named queries, carried in the opener, on the operator's rulings of 2026-12-11
that the agent owns its schema, that nothing on the agent's side changes it, and that a
changed schema is a new agent. **Its content is Weaver Web's and never the loop's, and
this contract names only its carriage**: a schema the custodian cannot stand, a named
query that does not prove among it, refuses the opener rather than standing in part.

```graph
edge: draws
from: weaver-coordinator-state-contract
to: canonical-event

edge: draws
from: weaver-coordinator-state-contract
to: message-model

node: distillate
kind: term

edge: defines
from: weaver-coordinator-state-contract
to: distillate

node: election
kind: term

edge: defines
from: weaver-coordinator-state-contract
to: election

node: ask
kind: term

edge: defines
from: weaver-coordinator-state-contract
to: ask

node: answer
kind: term

edge: defines
from: weaver-coordinator-state-contract
to: answer

node: laid-schema
kind: term

edge: defines
from: weaver-coordinator-state-contract
to: laid-schema
```

## 1. What this contract governs

The one seam between the coordinator loop and its state member: the channel's standing,
the ingest traffic, the serve direction, the save points the coordinator loop asks for,
what each party owes, how the seam fails, and what neither party may do. It is read
alongside `weaver-state-PRD` and neither is complete without the other.

## 2. The traffic

**Ingest, flowing, one direction, and the election opens it.** The first traffic on
every standing of the channel is the election itself, whole: the elected kinds and their
payload key paths, as the load declared them, and the agent's laid schema, its bytes and
their sha256, which the coordinator loop carries from the enter where the enter carried
one, a serving or `Seeding` enter (`weaver-admin-coordinator-contract` section 3). **The
opener is sent blocking, under a send timeout of ten seconds, before the channel turns
nonblocking** (`weaver-trace-Spec` section 11), since the schema grows it by up to 65536
bytes plus their escapes, and an opener that large is never a single nonblocking write.
The timeout bounds each wait for room in the member's buffer, not the whole send: a
member that reads nothing fails the send ten seconds after its buffer fills. Room frees
only as the member reads whole a buffer the send queued, since the socket keeps a partly
read buffer until it is read whole, so a member that reads in small pieces can also meet
the timeout while it is still reading, and the send fails as any other. **A send that
fails, times out or returns short shuts the channel down for both directions**
(`shutdown(2)`), so every clone of the descriptor, the state seam's included, meets the
end: the member never waits on half an opener, and refuses what reached it as a
malformed opener. The whole send is spent inside the load bound admin holds for `Ready`
(`weaver-admin-Spec` section 2, `load-bound-seconds`, 900 by default), and a load bound
below the opener's timeout is the operator's to avoid. Under a diagnostic binding the
coordinator loop's opener carries the default election and no schema, and the preload
door's opener carries no schema in this act, so a diagnostic member stands no declared
table (`weaver-state-Spec` section 4). The custodian needs the election before the first
distillate, because its indexes are built from it and its schema stood from it at load,
and a restarted member receives the identical election with its reopened channel, which
is what keeps the selection deterministic across the processes of one load. After the
opener, the coordinator loop sends a `distillate` per elected event, in sequence order,
and per event the tee carries whole whatever the election: a turnless `message.system`,
a `message.restored` and, as of `weaver-coordinator-loop-contract` version 3, a
`state.write`, the value a loop wrote, whose whole point is to reach the holdings
(`weaver-trace-Spec` section 11), and, as of `state-management-spec-15`, a
`state.append`, a `state.change`, a `state.remove` and a `state.clear`, an action's or a
loop's change of a declared table and the clearing of the nine tables before a
tables-form install lands their rows. Each crosses as the distillate's own shape, one
pair per top-level payload member, so nothing in this seam's vocabulary is added for it.
The coordinator loop is owed nothing back: the fact has one home, state's holdings, and
a confirmation whose one reader would discard it is the retired receipt's error again.
The coordinator loop does not wait, and a distillate is not a turn's work: nothing about
a turn's completion depends on this seam accepting anything.

**Serve, flowing, the second direction, asked and answered on the one
channel.** The cell that stood here closed 2026-08-19: the first asker
arrived as the context-injection loop and the shape below is elected
against its real ask, per `weaver-state-PRD` section 5. After the ingest's
opener, the coordinator loop may put an `ask` on the standing channel at any point
in the stream, and the custodian sends exactly one `answer` per well-formed
ask, in the order the asks arrived, and speaks at no other time. **An ask
is answered against exactly the holdings the seam carried before it**,
which is what makes a served fact attributable to a position in the stream:
every distillate sent ahead of the ask is in the answer's view and nothing
sent after it is. The parked asks of the paragraph below, `replay` and, under a
diagnostic load, the enter's `identity`, are this clause's exceptions, their
view being the seal's position rather than the ask's: they park precisely
because the holdings they are for arrive after them, so every distillate
received through the seal is in their answer's view. The
shape and recall asks keep the pre-ask view without exception.

**Every ask carries a number, and its answer carries it back**, on the operator's
approval of 2027-01-01 (#1120). An answer that comes late is so told from the answer to
the next ask. Three asks say their number in their own body, as their paragraphs state:
`snapshot` with its `acknowledge`, `filtered` and `behind`. **Every other ask carries
`ordinal`**, an integer that counts such asks on this channel from 1. It stands beside
`ask` as the frame's last member, and beside `answer` as the last member of the answer's
frame, one that names a size in place of the answer among them, and it is spelled with
no space, as here:
`{"ask":{"shape":{}},"ordinal":7}` and `{"answer":{"shape":{...}},"ordinal":7}`. The
frames of those asks are written below without it, and the octets that their paragraphs
give are without it too: it adds at most 31. Such an ask without `ordinal` is malformed
and answers nothing. An answer without it is malformed.

| State (one ask, at the coordinator loop) | Event | Next | What holds |
| --- | --- | --- | --- |
| Asked | An answer with this ask's number, inside its bound | Answered | The answer is this ask's |
| Asked | An answer with another number | Asked | It is late. It is dropped and said in the worker's log, and the wait goes on inside the same bound |
| Asked | The bound passes | Missed | The ask has no answer. Where a turn asked, the trace says so: one `fault` `state_unanswered` in that turn for each such ask, with the ask's name and how long it was waited for. The seam stands |
| Missed | The next ask is sent | Asked | The bytes that wait are read and dropped first, and the worker's log counts them |
| Missed | The coordinator loop observes the channel's close, or the tee is lost because the member reads nothing | Lost | One `fault` `state_lost` a run |
| Missed | The agent is unloaded | none | The leave's save point has no answer either, so a graceful `unload` refuses `SavePointNotTaken`, and a `force-unload` ends the member |
| Asked | The channel closes or fails, a frame does not go out whole, or a line is no answer of this section | Lost | The dead peer of section 5. No ask follows on this channel |

**The member is asked again after a miss.** A member that only was slow so loses one
answer and no more. One that hangs for good costs each ask its bound, and each says so
on the trace. Three things end that: an answer inside its bound, the seam's loss, and
the unload.

**State carries across sessions, and each ask's definition says which sessions its
answer reaches**, per the operator's ruling of 2026-10-02 on issue #1, which revises the
session bound of 2026-08-20. The custodian holds one database for the agent across its
runs and its sessions, carried between loads by save point, per `weaver-state-PRD`
section 3, and holds no boundary of its own between sessions. **The asks standing on
that date that read held events, `shape`, `recall`, `replay` and `identity`, answer
within the session the opener declared**, because each was elected to, so holdings of an
earlier session stay outside their view: that bound is each ask's own definition and
never the store's wall. An ask that reaches across sessions enters under section 7 like
any further ask.

**The ask vocabulary is closed and enumerated here, and it holds fourteen names:
`shape`, `recall`, `replay`, `grants`, `identity`, `snapshot`, `restored`, `read`,
`query`, `append`, `tables`, `filtered`, `prepare` and `behind`.** **The live `restore`
ask is
retired**, on the operator's ruling of 2026-10-08 on #99: a restore is a reload of
state, made only at a load through the save point admin hands the member at spawn, and
the live restore belongs to A5 with the decode seam's `Reopen`; a frame naming
`restore` is an unknown ask and answers nothing. The
shape ask carries no members, the session being the opener's, and asks for the session's
shape - what happened, in what order, in which run, which is the phrase the charter uses
for what the default election holds. Its answer carries the session's runs in the order
custody first saw them, each with its run reference and its held event counts by kind,
every name spelled as the envelope spelled it. The counts are organized envelope fact
and carry no judgment: what a kind's count means to a turn is the asking loop's
business, per the three-way division of `weaver-state-PRD` section 2.

**The `recall` ask returns the conversation as custody holds it**, added
2026-08-19 against the context-management loop's need: after a flush the
decode context is empty and the session's knowledge is not, so the loop
asks for the material and composes its own re-entry. The ask carries one
optional member, `last-turns`: a count bounding the answer to the most
recent turns, absent meaning the session whole. A turn counts toward that bound only
where it holds an event of the kinds the answer carries. The answer carries the
events of the four message kinds, and of `message.restored` where a record written
before 2026-10-02 carries it, in landing order,
each with its envelope whole and its elected pairs beside it - the distillate's
own shape served back - so what returns is exactly what the election kept, no
more recallable than it was distillable. Ordering is custody's organizing licence and
every judgment about what to keep, summarize, or drop in the rebuilt context is the
loop's. **An answer that would pass section 3's bound carries the newest whole turns
that fit**, and beside `events` the member `omitted`,
`{"turns":n,"events":n}`, which counts the older turns and events left out. The cut
stops at the first turn that does not fit, so nothing is missing between two turns that
came, and an event of no turn counts as a turn of its own. Where everything fits
`omitted` is absent. **An empty list with `omitted` is not an empty session**: the
newest turn alone did not fit. Only an empty list without it says that the session holds
no message. **The choice of the message kinds is a loop opinion custody holds for now**, per
the operator's ruling of 2026-10-02: it stays custody's until an act moves it, under
section 7, and so does the identity ask's newest-run rule below.

**The `replay` ask returns the session's elected events whole, in landing
order**, added 2026-08-24 against the diagnostic replay loop's need: the
loop walks a preloaded session positionally, and the message kinds the
recall serves are less than a replay reads, the rendered contributions and
the recorded measurements being the point. The ask carries no members and
the answer serves every held event of the declared session as the
distillate's own shape, envelope and pairs, in landing order, no more
replayable than it was distillable.

**On a member standing with the preload door, a replay ask answers only at a seal.** The
preload door of `weaver-analysis-state-contract` seals its stream, and the ask parks
until a seal has landed, whatever the door's transport is doing: not yet dialed, open
mid-stream, or closed without the seal all park it alike. The last is the clause's
point, because a dead driver's channel closes and its prefix then looks exactly like
holdings at rest, and a retry's opener may yet retire that prefix and seal a whole
preload the parked ask should answer against. So the seal is the only fact that answers,
transport openness answers nothing, and an ask on a standing that never seals is
converted by the asker's bound into the missing answer it always was, per section 3's
bounded-wait rule. **Under a diagnostic load the `identity` ask the coordinator loop
sends at the enter parks the same way**, per `weaver-state-PRD` section 3: the replay
stands from holdings the driver has yet to seal, so the enter waits on the seal rather
than reading a store that is empty for a moment, and the identity ask's refusal of the
dead-peer conversion is unchanged, a channel closed unsealed converting to the missed
answer that refuses the enter. A serving load stands no preload door, so its identity
ask of section 2 answers immediately, parking never, on the operator's ruling of
2026-10-06 that the system prompt is state; the record restore of issue #432 and the
parked `recall` it sent retired on the rulings of 2026-10-02 on #58. The replay ask was
the one ask whose answer may wait, and this one joins it under that binding alone, the
waiting is not the custodian initiating, and one answer still follows one ask. **The
parked ask steps out of the arrival order, and that is this clause's stated exception to
section 4's ordering rule**: a shape or recall ask arriving while a replay ask parks is
answered in its own arrival order, against the holdings the stream carried before it,
except the enter's `identity` ask under a diagnostic load, which parks on the seal
itself per the clause above and steps out of the order the same way, and the replay's
answer follows the seal whenever that is, its view the seal's position, every distillate
received through the seal in it. What keeps the pairing unambiguous is that every answer
names the ask it answers, by the answer's own
shape and by its number, and at most one replay ask parks per channel: **a second replay ask arriving
while one parks replaces it**, the first cleared unanswered, the seal answering the
newest alone. Replacement is the retry's whole mechanism, because the asker's bound is
the asker's own and its expiry crosses this seam as nothing at all: the custodian cannot
clear a parked ask on a fact it cannot see, so what clears one is the next ask or the
channel's close, and an asker whose patience ran out retries by asking again rather than
by any un-ask this seam does not carry. The cleared ask's answer is never owed, its
asker's bound having already converted it to the missing answer. An asker that cannot
tell a late replay answer from a prompt shape answer has not read the answer's name, and
no further identity crosses the seam for it. On a member standing without the preload
door, the ask answers immediately, against the holdings the stream carried before it,
like its two siblings.

**The `grants` ask returns the boundary as the store states it**, added 2026-09-04
against the leave clause of `weaver-trace-PRD` section 3.1: the record names what its
state was built into, and the coordinator loop reads the store's grant surface at the
enter and again at the leave so the `unload` event can say whether the boundary moved
inside the session. The ask carries no members. The answer carries one member,
`surface`, an ordered list of strings the custodian renders from its boundary, which
with the store in memory is the member's room: the owner, group and mode of the
territory's `state/`, where it writes its save points, read through the descriptor it
holds for the room and never by path. The lines are spelled so two readings compare as
equal or not and for nothing else: the coordinator loop compares and the record carries
the comparison, and custody states the surface and never judges it, per section
4. The ask answers immediately against the store, holding no event and parking never,
like `shape`.

**The `identity` ask returns the session's seated prefix as custody holds it**, added
2026-09-04, and **it governs every serving and diagnostic load** on the operator's
ruling of 2026-10-06 (#1) that the system prompt is state, which supersedes the
narrowing of 2026-10-02 to the diagnostic load: the coordinator loop asks once at every
enter, after this seam stands, after `restored` at a serving enter, and before the
decode session opens, and seats what custody answers (a `Seeding` run asks it never,
since it seats nothing and enters the new prompt alone, on the operator's answer of
2026-12-02), the prompt admin's `install-state` verb entered and a save point carried,
per `weaver-coordinator-Spec` section 6.1. The ask carries no members. The answer
carries one member, `messages`, the turnless `message.system` events of the declared
session's most recent run that holds any, in landing order, because the install's run
writes the prefix and a load writes no prefix, on the operator's rulings of 2026-10-06
(later, #1) and 2026-12-02, so the newest run holding any is the last seed's run and its
prefix is the one in force, a later seed replacing it, each served as the distillate's
own shape, envelope and pairs, the pairs being the prefix's payload whole because that
kind crosses the tee whole under every election. An empty list is an answer and not a
miss: under a serving load it is an agent not yet seeded, and under a diagnostic load a
preloaded record holding no prefix for the session; the open seats the empty identity.
**This is one of the two asks the dead-peer clause of section 5 does not convert**,
under the serving and diagnostic bindings, `restored` at a serving enter being the
other: a missed answer refuses the enter, because a replay whose bounding cannot be read
is not a replay with no bounding. **Where the preload door stands the ask parks on the
seal**, per the clause on the parked replay ask above, so it never answers from a store
the driver has not yet sealed. Where no door stands it answers immediately, parking
never, like `shape`.

**The `snapshot` ask writes a save point and answers where it stands, and the finished
name follows the coordinator loop's acknowledgement**, added 2026-10-02 on the
operator's ruling on issue #1, shaped by the rulings of the same day on #58, and amended
on the operator's ruling of 2026-10-06 on #1 (A3.0 item 4) to write, answer,
acknowledge: the store initiates nothing, so a save point is taken when the coordinator
loop asks, at every serving leave that is not forced and whose tee still stands, and on
the operator's demand, and never under a diagnostic binding, per
`weaver-coordinator-Spec` section 6. **The ask carries two members, `ask` and `files`,
both always.** `files` is the SHA-256 of the list of the agent's files that the save
point is to name, its format in `weaver-shell-con-Spec` section 11, as 64 lowercase hex,
or `null`; an ask without it, or with another shape, is no ask. The custodian writes it
into the save point's stamp. **`ask` is the coordinator loop's ordinal for the
exchange**, counted per residency from 1 (Codex on #94, round 10), so a late answer is
told from the retry's by its number: the custodian echoes it on the answer and on the
`finished` answer, matches the acknowledgement to the part by number and digest both,
and the coordinator loop drops an answer carrying another number and keeps waiting
inside its bound. **A frame of this protocol is never another ask's answer**: one that
lands while the coordinator loop awaits any other ask is dropped and the wait goes on
inside that ask's bound. **The answer leg's bound is 120 seconds**, on the operator's
ruling of 2026-10-08, since the custodian writes the image before it answers and 120
seconds covers a 1 GiB image; **the `finished` answer is awaited for what is left of the
same 120 seconds, and never less than two**; the ask and the small asks (`shape`,
`recall`, `grants`, `read`, `query`, a serving `identity`) are awaited inside the
coordinator loop's two seconds; `restored` is awaited 120 seconds, and a parked ask
(`replay`, or `identity` under a diagnostic load) 600 seconds, per
`weaver-coordinator-Spec` sections 6 and 6.1. The custodian writes the whole of its
holdings with the schema they stand under as a part in its own room, the territory's
`state/`, never overwriting one that stands, per `weaver-state-PRD` section
4. The answer carries seven members: `ask`, the ordinal echoed, `save-point`, the
   finished name the file will take, `run` and `sequence`, the trace position of the
   last distillate it holds, `turn`, the last turn that run's holdings carry, `digest`,
   the digest of its bytes, and `files`, as the stamp holds it. **An answer whose
   `files` is not what was asked for misses the answer leg**, and is not acknowledged.
   **The coordinator loop then sends `acknowledge`**, the one message on this seam that
   is not an ask, `{"acknowledge":{"snapshot":{"ask":N,"digest":...}}}` naming the
   ordinal and the digest it was answered, and the custodian gives the file its finished
   name and answers `{"answer":{"finished":{"ask":N,"save-point":...}}}`, on which the
   coordinator loop records the `save_point` event of `weaver-trace-PRD` section 3;
   admin publishes finished names alone, at the next load or unload or at once on the
   operator's demand, so a save point whose answer or acknowledgement was lost never has
   a finished name, is never published and is never restored, and the trace names only
   finished files. It answers against the holdings the stream carried before it, like
   `shape`, and parks never. A write that fails is not answered, and neither is any
   `snapshot` after a distillate failed to land on a fault of the store (a schema's
   refusal excepted, but for a declared table's part, whose refusal leaves the install
   in part and counts as such a fault), per `weaver-state-Spec` sections 3 and 4, so no
   save point is taken over holdings that lack what the trace holds; an unanswered write
   leaves no file under a finished name, the asker's bound converting the silence into
   the missing answer of section 5, and the coordinator loop records no save point for
   it; an acknowledgement the custodian cannot honour is answered by nothing and the
   part is removed. The answer is a stamp and never the holdings: no byte of a save
   point crosses this seam.

**At the acknowledgement the member also reads the finished save point back from the
drive** and compares its digest with the one it answered, on the operator's approval of
2026-12-29. One that differs loses its finished name, and the acknowledgement is
answered by nothing, as one that the custodian cannot honour is, so the coordinator loop
meets a leg that did not come and the leave stops. The member says why on standard
error.

**The `restored` ask answers what the load restored**, added 2026-10-02 on the Planner's
ruling on #58's fourth review round, because the opener is one-way and a schema the
member refuses would otherwise have no path to the enter. The coordinator loop sends it
at every serving or `Seeding` enter, after the opener and before it authors `load`, the
`Seeding` enter since the operator's rulings of 2026-12-11, so a named query that does
not prove refuses an install as it refuses a load. The ask carries no members. The
answer carries either `lineage`, the stamp of the save point the member restored, its
digest, run, sequence, last turn and `files`, `null` where it names none, of which the
coordinator loop compares the first four with the same four members of the enter's
lineage and never with the members admin alone resolves, or nothing where it stood empty
with no save point handed to it, or `refused` with a reason string, among them
`schema-mismatch` where the save point's schema is not the opener's, `query-refused:
<name>` where a named query of the laid schema does not prove (`weaver-state-Spec`
section 3), `schema-refused: file` or `schema-refused: <table>` where the laid schema
itself does not stand, and `stamp disagrees with the image` where the image's own last
landing is not the stamp's; the coordinator loop refuses the enter on any reason. The
member judges the save point at the opener, seats it, holds the outcome, and answers it
once that is done, parking never; the coordinator loop waits 120 seconds for the answer
(the operator's ruling of 2026-10-08 on
#99), the
judgment and the seating of an image up to the save point's 1 GiB bound coming first,
and the member judges the image once, its commit running no second whole-image check. **A refusal or a miss
refuses the enter**, on the identity ask's rule that the dead-peer clause of section 5
does not convert it: an enter that cannot say what its state was restored from must not
author a `load` event that says it. The opener stays one-way, and the save point's bytes
never reach this ask, admin having judged them at the inventory.

**`restored` also says whether the queries held as rows prove**, on the operator's
approval of 2026-12-28 (`state-management-spec-15` VB-QUERIES). Where the laid schema
declares `queries`, an answer that is not `refused` carries a second member of that
name: a list of objects of `name` and `sha256`, and `frame_sha256` where the row holds a
`frame`, one for each row in name order, or
`{"refused":"<name>"}` naming the first row that does not prove. A serving enter refuses
on it before `load`. A `Seeding` enter does not judge the rows it restored, since it may
stand to replace them, and asks `restored` once more after its last write where it wrote
`queries`, refusing on what that answer names. The answer under a schema without the
table is as it was.

**The opener may say what is to happen with the changes file**, on the operator's
approval of 2026-12-29 (`weaver-state-Spec` section 3.1): the member `changes`,
`{"land":B,"keep":B}`, both present and each true or false. `land` asks the member to
land what the last run did not save, and `keep` to write this run's changes. The
coordinator loop copies `land` from the enter's `land_changes`, admin's decision, and
sends `keep` true on a serving load with no shell-con granted, and false on one that has
it (`weaver-state-Spec` section 3.1) and on a `Seeding` one. A diagnostic opener
carries no `changes`, and neither does the preload door's, and the member then touches
no changes file. Any other shape refuses the opener.

**`restored` says what was landed from the file**: where a load landed changes, an
answer that is not `refused` carries `changes`, `{"run":R,"count":N,"sequence":S}`, the
run whose change came last, how many were landed and that last one's sequence number.
The coordinator loop writes the three on `load`, and refuses the enter where they stand
and it sent no `land`. A file that is damaged, or a change that does not land again,
answers `refused` with `changes-refused: ` and the reason, and the enter is refused as
on any reason.

**`landing` announces an earlier run's lines**, on the operator's rulings of 2026-12-30
on playing on (`weaver-state-Spec` section 3.2): `{"landing":{"count":N}}`, `N` from 1.
The coordinator loop sends it at a load that plays on, after the opener and before
`restored`, and the next `N` lines are lines of the tee's spelling that an earlier run
of the session authored. They are no distillates of this run. The announcement is no ask
and has no answer of its own: `restored`, asked after the last of them, answers
`changes` with the last line landed, or `refused` with `changes-refused: an earlier
run's lines: ` and the reason. A frame of another shape announces nothing, so `restored`
then carries no `changes`, and the coordinator loop refuses the enter on that. The
opener of such a load asks for neither `land` nor `keep`.

**The `read` ask returns the newest value a loop wrote under a key**, added 2026-12-03
with `weaver-coordinator-loop-contract` version 3, on the planning seat's acceptance of
act 4's plan, against the loop's need to read back on a later turn what it wrote on an
earlier one. The ask carries one member, `key`, the loop's key, a string of 1 to 255
bytes. The custodian finds the held `state.write` events of the declared session whose
`key` pair is the key's canonical JSON, the string the tee carried for it, and answers
the newest by landing order as
`{"answer":{"read":{"found":true,"value":V,"written":{"run":R,"sequence":N,"landed":L}}}}`,
`V` that event's `value` pair spliced exactly as it crossed, as every answer serves a
pair, or as `{"answer":{"read":{"found":false}}}` where it holds none. **A declared
table's rows are no value of a key**: a turnless write of a table's name or of a part's,
brought by the save point the load restored, is passed over (`weaver-state-Spec` section
4), and the `query` ask is the way to a table. **`written` names the write the answer
chose**, on the operator's ruling of 2026-12-09: "State records the order it admits
writes in, as a sequence the trace can replay, even while only one writer exists." `R`
and `N` are that event's run and sequence, which name its `state.write` in the record,
and `L` is its landing ordinal, the event row's `id`, which orders the writes within the
holdings the answer was read from (`weaver-state-Spec` section 3). The coordinator loop
records `written` on the read's `loop.ask`, so a replay reads back the write a read
chose and does not rerun the order that timing produced. **A `Seeding` run asks it
too**, on the operator's ruling of 2026-12-10 (`weaver-coordinator-Spec` section 6.1):
after each of a seed's turnless `state.write` events the coordinator loop reads the key
back and requires the value written under this run and that write's sequence, which
drains the tee's socket between writes. That read is the coordinator loop's own and
records no `loop.ask`, since no loop asked it. The member answers it as any `read`, the
write's turn absent. **Landing order is the member's**, and with one tee it is the order
the recorder sequenced the writes in. The ordinal records it, so a reader of the record
needs no second writer's absence to know which write a read saw. **Keyed, and the newest
wins**, on the operator's ruling of 2026-12-04 between keyed and appended: every write
the member landed stays held as its event row, and the record keeps every write, landed
or not, so the rule chooses what this ask answers and discards nothing. **The
newest-write rule is a loop opinion custody holds for now**, like the recall's choice of
message kinds, and it stays custody's until an act moves it, under section 7. **It
answers within the declared session**, like every reading ask: a save point the member
took carries the holdings across loads, so a value written in one load of the session is
read in the next. A session the preload door landed holds a write only where its
election carries both of the write's pairs, `key` and `value`, that door's contract
drawing the turnless-system exception alone (`weaver-analysis-state-contract` section
3). It answers against the holdings the stream carried before it, like `shape`, so a
write the coordinator loop recorded before the ask, whose feed the tee took and whose
landing it held, is in its view, parks never, and is awaited inside the coordinator
loop's two seconds. A missed answer is the missing answer of section 5, which the coordinator
loop converts into an absence. **`written`'s run is a run id, bounded as a save point
stamp's run is** (`weaver-state-Spec` section 3, on the operator's ruling of 2026-10-08
on #1): at most 128 bytes, each printable ASCII. A found answer whose `written` names a
run outside that bound is malformed, which the coordinator loop converts into the same
absence. Its answer frame is bounded by the value's bound and the run's: a written
value's spelling is at most 61440 bytes, so the frame is at most 61,567 octets with its
newline and the run reference's spelling inside its quotes, at most 256 bytes with each
`"` and `\` escaped in two, so 61,823 at most (`weaver-coordinator-loop-contract`
section 2.2), far inside the mebibyte of section 3.

**The `query` ask runs a named query of the agent's laid schema**, added 2026-12-12 with
`weaver-coordinator-loop-contract` version 4, on the operator's rulings of 2026-12-11
that the agent owns its schema and that named queries are in January, against a loop's
need to read the rows Install state laid in the declared tables. The ask is
`{"ask":"query","name":N,"params":{...}}`, `N` a query's name as the loop sent it and
`params` the loop's parameters by name, both present always. The custodian runs the
query the laid schema declares under that name, or the row of `queries` that holds it
(VB-QUERIES), the statement it proved at open (`weaver-state-Spec` section 3), with the
parameters bound by name, and answers
`{"answer":{"query":{"columns":[...],"rows":[[...],...],"more":B}}}`, or
`{"answer":{"query":{"refused":R}}}`, `R` one of `unknown-query`, `parameters`,
`value-type`, `interrupted`, `bound` and `engine`. **Where the row of `queries` holds a
`frame`, the first form closes with it**, `"frame":S` after `more`, a string counted
inside the value's bound, and no other answer carries the member. `engine` answers an
error the engine raised while the query ran (a text given to `json()` that is not JSON,
an integer overflow, a value grown past the run's length limit), on the planning seat's
ruling of 2026-12-17, so a loop's parameter never retires the seam; a store that failed
answers nothing, as on any ask. These are two of the three forms the loop receives, and
the coordinator loop makes the third, `null`, from a missed answer
(`weaver-coordinator-loop-contract` section 2.2, which states each form, the time bound
and row order). **Declared tables carry no session**, so the query reads the agent's
declared tables whole and not the declared session's: it reaches across sessions by its
definition, as the clause on sessions above admits, and of the store's own tables reads
only `turn`, `event`, `message` and `part`, across every session the store holds, on the
operator's ruling of 2026-12-16 at 18:43 UTC (`weaver-state-Spec` section 3). It holds
no write. It answers against the holdings the stream carried before it, like `shape`,
parks never, and is awaited inside the coordinator loop's two seconds, the member's time
bound of 500 milliseconds from its read of the ask's frame interrupting a query that
would run on (`weaver-state-Spec` section 4, and `weaver-coordinator-loop-contract`
section 2.2 for what that bound does not cover). A missed answer is the missing answer of
section 5, which the coordinator loop converts into an absence, and so is an answer
outside the two forms. Its answer frame is bounded by `QUERY_ANSWER_BOUND`: the value's
spelling, its column names included, is at most 65280 bytes, so the frame is at most
65,322 octets with its newline, the answer's mark included. **A query that reads a table
taking appends or rules answers its mark beside the value**, `"origin":O`, the least
trusted origin any row of those tables has held, one of the six a record carries or
`filter`, and the coordinator loop gives the answer that origin, never one read from its
columns (`weaver-state-Spec` section 4, `state-management-spec-15` VB-APPEND)
(`weaver-coordinator-loop-contract` section 2.2), far inside the mebibyte of section 3.

**The `append` ask answers whether an action's append landed**, added with
`state-management-spec-15` on the operator's approval of 2026-12-16 at 01:06 UTC
(VB-APPEND): a behaviour row or a supervisory rule may append a row to a declared table
through a named append of the laid schema. **The row travels in the record, and the ask
reads the outcome.** The coordinator loop authors `state.append` (`weaver-trace-Spec`
section 3), naming the table, the named append, the values, the origin and the sources.
The tee carries it whole whatever the election. The member lands the event row and the
appended row in one transaction and holds the outcome by the record's `run` and
`sequence` (`weaver-state-Spec` section 4). The coordinator loop then asks
`{"ask":"append","run":R,"sequence":S}` and the member answers `"landed"` or
`{"refused":R}`, `R` one of `landing-refused`, `unknown-append` and `no-record`, each of
which makes the action Failed, `append_refused` (`weaver-trace-Spec` section 3). So the
record of an append always stands before its row, as VB-APPEND requires, and the row
never lands without the record. **A loop's `change_state` takes the same path** (below).
The coordinator loop awaits the answer inside two seconds, as it awaits `query`; a
missed answer is the missing answer of section 5, and the action is Failed,
`append_unanswered`. **The coordinator loop asks each outcome before it authors its next
`state.append`, `state.change` or `state.remove`**, so the member holds at most one
outcome unread. **A missed answer does not say the row is absent**: the row may have
landed, and the record names the append either way, so a reader of the record finds what
was asked and the state the next `query` reads finds what landed.

| State (the coordinator loop's, for one append) | Entered when | Leaves to | What holds |
| --- | --- | --- | --- |
| Recorded | The recorder accepts `state.append` | Asked, when it sends the ask after the record | The record precedes the row; nothing is landed by the coordinator loop |
| Not recorded | The recorder refuses the submission (`weaver-trace-Spec` section 9) | A fault, as every refused submission is (`weaver-coordinator-Spec` section 4); no ask is sent | No record stands and no distillate crosses, so no row lands |
| Asked | The ask is on the channel, behind the record's distillate | Landed, Refused, or Missed at two seconds or a dead peer | The member answers against the holdings carried before the ask, so it has received the distillate |
| Asked, the tee dead when the record was made | The tee was dead as the record was accepted | Missed, when the ask meets the dead peer of section 5 | The record stands in the trace and no distillate crossed, so no row landed, but the coordinator loop cannot tell that from a lost answer, so the action is `append_unanswered` |
| Asked, the channel dead and the tee live | The ask cannot be sent, or its answer cannot be read | Missed, at the dead peer of section 5 | The distillate crossed, so the row may have landed; the action is `append_unanswered`, and the next load's `query` reads what landed |
| Landed | `"landed"` | The action's answer goes on (`state-management-spec-15` VB-MATCH) | The row and its event row committed together |
| Refused | `{"refused":R}` | The action is Failed, `append_refused` | Nothing of the landing stands, or no record reached the member |
| Missed | No answer in two seconds, or the channel dead | The action is Failed, `append_unanswered` | The row may stand; the next `query` reads what did |

The member's side has two events: a `state.append`, `state.change` or `state.remove`
distillate, which lands or rolls back and records its outcome, and the ask, which reads
it. A distillate that does not parse is dropped whole and records no outcome, so its ask
answers `no-record`. The member drops an outcome when its ask reads it, and every such
distillate it records an outcome for, landed or refused, while one stands unread drops
that one, so it holds at most one under every election.

**The `prepare` ask answers what a loop's change would do**, added with version 6 of
`weaver-coordinator-loop-contract` on the operator's approval of 2026-12-28.
`{"ask":"prepare","name":N,"values":{...}}` names an append or a prepared write of the
laid schema, and the values the loop handed over. The member answers what it does, its
table, the columns the coordinator loop fills and the whole old row, or `{"refused":R}`,
`R` one of `unknown-write`, `values`, `no-row` and `row-stands` (`weaver-state-Spec`
section 4). It changes nothing and is awaited inside two seconds. **The ask is made
first so that a change that cannot run leaves no record of one, and so that the record
of one that can holds the old row.** The coordinator loop then records the change as
`state.append`, `state.change` or `state.remove`, and reads its outcome by the `append`
ask.

| State (the coordinator loop's, for one change) | Entered when | Leaves to | What holds |
| --- | --- | --- | --- |
| Not asked | The pass has halted, or no tee stands | Unknown | Nothing is recorded and nothing changed |
| Preparing | The `prepare` ask is on the channel | Refused by its reason, Unknown at two seconds or a dead peer, or Prepared | Nothing is recorded and nothing changed |
| Prepared | The answer names what it does | Refused `values` where the values with the coordinator loop's columns pass 61440 bytes, or Recorded | The old row is in hand, and nothing changed |
| Not recorded | The recorder refuses the submission | The pass is lost (`weaver-coordinator-loop-contract` section 3.2) | No row changed |
| Recorded | The recorder accepts the change | Asked, or Unknown where the tee fell at this record | The record precedes the row |
| Asked | The `append` ask is on the channel, behind the record | Landed; Refused `landing-refused`, whatever reason the member names; or Unknown at two seconds or a dead peer | The member has run the record, or refused it whole |
| Landed | `"landed"` | The loop reads `{"landed": true}` | The change and its event row committed together |
| Refused | A reason | The loop reads `{"refused": r}` | Nothing was changed |
| Unknown | No answer | The loop reads `null` | The change may stand only where it was recorded. The next `query` reads what did |

The coordinator loop serves one turn at a time and answers one ask at a time, so no
other change comes between `prepare` and the record. The member still compares the row
with the record's `before` as it lands, since the record and not the order is what it
trusts.

**The `filtered` ask answers what the operator's rules landed**, added with
`state-management-spec-16` on the operator's approval of 2026-12-17 (goal g18). Every
distillate runs the laid schema's rules after its event row lands, in the same
transaction, and the member numbers and holds each matched rule's outcome until an ask
acknowledges it (`weaver-state-Spec` section 4). A distillate of a kind a rule names
also holds the election's `carried` pairs and any `elided` paths (`weaver-trace-Spec`
section 11), which the member reads for the rules and lands as no field row. The
coordinator loop asks `{"ask":"filtered","run":R,"ordinal":K,"acknowledged":A}`, `K` its
ask ordinal in the run from 1 and `A` the highest outcome number it has recorded, 0 for
none. The member drops what `A` acknowledges and answers
`{"answer":{"filtered":{"ordinal":K,"through":S,"outcomes":[...],"gap":{...}}}}`:
`through` the highest sequence it has landed, each outcome
`{"n":N,"sequence":S,"rule":R,"row":K}` or `{"n":N,"sequence":S,"rule":R,"refused":C}`,
and the gap, where one stands, naming the outcomes past `FILTER_OUTCOME_BOUND`, 1024
held between asks, by their numbers and sequences, as `{"from_n":N1,"through_n":N2,
"from_sequence":S1,"through_sequence":S2,"landed":L,"refused":F}`. **Every number of
this ask and its answer is a JSON number**, a sequence included, as the `append` ask and
the `read` answer spell one; the record's `state.filtered` spells its sequences as
decimal strings, as the canonical form and the distillate's envelope do. `outcomes` is
always present, empty where the member holds none; `through` is absent where the member
has landed no line of the run `R`, and `gap` where none stands. An answer at its widest
stays inside the mebibyte of section 3. **The coordinator loop asks after each serving
turn and once in a leave**, while the tee stands and where the laid schema lays a filter
rule: an agent with none asks nothing and writes no `state.filtered` record, on the
operator's approval of 2026-12-24. It drops an answer whose ordinal is not its ask's,
and authors one `state.filtered` of what is new in it (`weaver-coordinator-Spec` section
4, `weaver-trace-Spec` section 3). It awaits the answer inside two seconds, as it awaits
`query`, and the next frame waits that long at most. A missed answer is recorded as
`unanswered`, and nothing is dropped, so the next answer carries it. **It retires
nothing**: the coordinator loop asks again after the next turn, and tells a late answer
by its ordinal (`weaver-coordinator-Spec` section 4). No turn waits on a rule: the rules
run as the member lands the line, and the ask runs between turns. The state table of one
ask is `state-management-spec-16` TF-RECORD's.

**The `behind` ask answers how far behind the drive is in writing state's changes**
(`weaver-state-Spec` section 3.1), on the operator's approval of 2026-12-29. The
coordinator loop asks `{"ask":"behind","ordinal":K}`, `K` its number of the ask on
this channel from 1. The member answers
`{"answer":{"behind":{"ordinal":K,"changes":{"bytes":B,"count":N,"oldest_ms":A,"stopped":"..."}}}}`:

- `bytes` and `count` are those of the changes not yet synced to the drive.
- `oldest_ms` is the age of the oldest of them, and is absent where none waits.
- `stopped` is why the writer stopped, and is absent where it has not.
- `changes` is absent where the member keeps no changes file.

**The coordinator loop asks it only between turns**, to answer an `Observe`
(`weaver-admin-coordinator-contract` section 3), and awaits the answer inside two
seconds. A missed answer retires nothing, as a missed `filtered` answer does, and a late
one is dropped by its number.

**The `tables` ask returns the nine tables' rows for the coordinator loop's load**,
added with `state-management-spec-15` (VB-TABLES): "The harness reads them once, at
load, across the state seam, and runs every turn from what it read". The ask is
`{"ask":"tables"}`. The member answers each of the nine tables the laid schema declares
with its rows, in key order, or `{"tables":{}}` where the schema declares none, or
`{"tables": {"refused":"bound"}}` past `TABLES_ANSWER_BOUND`, 262144 bytes of the
value's spelling (`weaver-state-Spec` section 4), which no laid set passes, since the
answer leaves out a null column and is no longer than the frame that laid the rows, an
install in a series laying the nine in its first frame alone (`weaver-admin-Spec`
section 4.1). Its frame is at most 262,167 octets with its newline, inside the mebibyte
of section 3. **The coordinator loop asks it once per serving run**, after `restored`
answers a restore or an empty start and before it derives the gate's access rule and
raises the gate (`weaver-coordinator-Spec` section 6.1, written with the admin and
coordinator loop seam). It awaits the answer inside the load bound admin holds for
`Ready` (`weaver-admin-Spec` section 2), and a missed answer, a refusal or an answer
outside its form refuses the load.

| State (the coordinator loop's, at load) | Entered when | Leaves to | What holds |
| --- | --- | --- | --- |
| Restored | `restored` answered a save point or an empty start | Asked | No turn and no gate stand yet |
| Asked | The ask is sent | Read, or Refused at a refusal, the load bound or a dead peer | The answer is the holdings the restore stood, since no distillate of a turn is carried before the gate stands |
| Read | The rows, judged by the floor's checks and the `tools` digests | Serving, once the access rule is derived and the gate raised; Refused where a check fails, naming the table and row, or where the answer holds no `routes` or no row in it, naming `routes` | The coordinator loop runs every turn from these rows, and asks again only at the next load |
| Refused | A check, a refusal or a missed answer | The load refuses | No gate was raised |

A `Seeding` run never asks it: a tables-form run clears and lands the rows and reads
back only its own event (`weaver-coordinator-Spec` section 6.1).

**`state.clear` crosses on the tee as the record**, as `state.write` does, and the
member deletes every row of each table it names in one transaction with its event row
(`weaver-state-Spec` section 4). It names exactly the tables of the nine the schema
declares, in their order: the nine, or `routes` alone where the schema declares none of
the eight vocabulary tables, either followed by `queries` where the schema declares it
(`weaver-trace-Spec` section 3). The member refuses any
other list. Only a tables-form `Seeding` run authors it, and it is
answered by no ask: the run's read-back of its own writes, by their run and sequence,
is what tells the coordinator loop the rows that follow it landed.

A further ask name, or a further message such as `acknowledge`, is a change under
section 7 and does not exist until it merges there.

## 3. What the coordinator loop owes

- **The election applied faithfully.** Every event matching the election crosses, whole
  per the election, in the order the record assigned. The coordinator loop neither thins
  what was elected nor adds what was not, beyond the kinds the tee carries whole
  whatever the election (section 2). **The save-point kinds are outside every
  election**, on the operator's rulings of 2026-10-02 on #58: taking, restoring and
  resetting a save point are provenance about the holdings, authored after the holdings
  they name, so no election matches them, `all_kinds` included, and the tee never sends
  them, per `weaver-trace-PRD` section 3. **`admin.act` is outside every election too**,
  on the operator's word of 2026-12-11: it is admin's record of the agent, which the
  agent's loop must never read back through a holding, so the tee never sends it either
  (`weaver-trace-Spec` section 3).
- **The envelope always.** Every distillate carries all five envelope fields
  as the canonical form spelled them. An unattributable distillate is a
  defect in the sender.
- **Its own judgment reaches the holdings only through the record.** What a fact is
  worth is the loop's business, and where the loop judges, a classification or a ranking
  among them, the coordinator loop records the judgment on the trace and it crosses this
  seam as the distillate of that event and in no other form. No ask carries a judgment
  and no answer is ranked by the custodian: **the custodian serves what its schema
  holds, and the ranking is the loop's**, held as the distillate of the event that
  recorded it.
- **Asks from the enumerated vocabulary only, and a bounded wait.** The
  coordinator loop sends no ask this contract does not name, and it does not wait
  unboundedly for an answer: an answer that has not arrived inside the
  coordinator loop's own bound is a missing answer, as section 2's table and
  section 5, and the turn proceeds without the fact.
- **One answer frame, but the `replay` answer, is bounded at one mebibyte, 1048576
  octets, at both ends.** The custodian sends no answer frame past it. **In its place it
  answers the size**, `{"answer":{"<ask>":{"past-bound":{"bytes":n,"bound":n}}}}`,
  `bytes` the octets of the frame that did not fit, its line feed counted. The ask then
  has no answer, and the seam stands: the member lives, and the next ask is answered. The
  coordinator loop records it as a `fault` `state_answer_past_bound`
  (`weaver-types-Spec` section 4), at each ask whose answer can grow past the bound. A
  `recall` is cut instead, by section 2. The coordinator loop reads no frame past the
  bound, retiring the seam. Each end holds the number as its own constant (`weaver-state`'s
  `ANSWER_BOUND`, `weaver-coordinator`'s `ANSWER_BOUND_BYTES`), each under a watch
  naming this clause, since neither crate sees the other's. **The coordinator loop
  spends the bound where an answer would grow past it at the coordinator loop's own
  hand**: the `identity` answer carries the newest seed run's prompt, so a prompt that
  would carry that answer past the bound refuses at the seed before anything is
  authored, per `weaver-coordinator-Spec` section 6.1, the accounting being the
  canonical rendering of every member the envelope carries, the session and run names as
  the JSON strings the custodian writes with their escapes, so the sum is never under
  the custodian's count, the variable members exact and the envelope's fixed text and
  the frame's own allowed for above (#93 holds the exact measure as a cost with no
  correctness bearing); the other asks are bounded by their own definitions, `recall` by
  section 2's cut, `read` by the bound on a written value, `query` by the bound on its
  answer, and `grants`, `snapshot`, `restored` and `behind` by their shapes. A `shape`
  grows with the session's runs, so it can pass the bound in a session of very many.

## 4. What state owes

- **The `replay` answer has a bound of its own, sixteen mebibytes, 16777216 octets**,
  the planning seat's answer of 2026-12-28. It is a session's elected events whole, so
  it grows with the conversation, and it is a diagnostic load's one read and never a
  turn's. Each end holds the number (`weaver-state`'s `REPLAY_ANSWER_BOUND`,
  `weaver-coordinator`'s `REPLAY_ANSWER_BOUND_BYTES`) under the same two watches. **Past
  it the custodian answers the size and not silence**:
  `{"answer":{"replay":{"past-bound":{"bytes":n,"bound":n}}}}`, `bytes` the octets of
  the frame that did not fit, its line feed counted. The ask waits up to ten minutes for
  a seal, so silence there reads as a driver that never sealed. It is an answer: the
  seam stands, the replay reads no event, and the coordinator loop authors no `recall`.
  No part of the events crosses. **Where the coordinator loop gave the ask up, the late
  answer is still read to this bound and dropped by its number**, though the ask that
  waits then holds its own answer to one mebibyte.
- **Custody whole.** What arrived is held, organized, and attributable by its
  envelope, and nothing that arrived is judged, ranked, or discarded by any
  policy of the custodian's own. Retention is total across runs and sessions in the
  neutral substrate, and the laid schema's declared tables hold the Install state rows
  they admit, a landing whose row a declared table refuses rolling back whole and
  refusing the install that sent it (`weaver-state-Spec` section 4).
- **The save point and the restore faithful.** A save point holds exactly the
  holdings the stream carried before its ask, stamped with the position they cover, and
  is never overwritten. A load from it holds exactly what it holds,
  and a rebuild from the trace through that position, honouring every reset the record
  names, holds the same. **The installed declared tables' rows are excepted** while the
  preload door carries no schema (`weaver-state-Spec` section 4): the record names the
  laid schema by its sha256 and not its bytes, so a rebuild stands no declared table,
  holds none of an install's rows and says on its standard error that it rebuilt no
  declared table, and its save point is refused `schema-mismatch` by a serving load
  under the laid schema (`weaver-state-Spec` section 3). Bringing the schema to the
  preload seam is a later act's. A `state.write` is a second exception until
  `weaver-analysis-state-contract` section 3 draws its floor: a rebuild under an election
  that does not carry both its `key` and its `value` holds the write without what a read
  finds it by.
- **Transformation without judgment.** Derived shapes, aggregates, and
  indexes are custody's work and carry no opinion about what a turn should
  do, per the three-way division of `weaver-state-PRD` section 2.
- **Served as it crossed.** Every pair an answer serves is the value that
  crossed, byte for byte, whatever custody holds it as. A member the
  Vocabulary names may be held typed and every other is held as it crossed,
  and neither changes what an answer spells.
- **The answer, only when asked.** Exactly one answer per well-formed ask,
  in arrival order, each answered against the holdings the stream carried
  before its ask, and no other traffic ever. The one stated exception is
  the parked replay ask of section 2, which later asks lawfully pass. A
  custodian that spoke
  unasked would be initiating, which its charter forbids.

## 5. Failure vocabulary

**A dead peer costs the distillate and never the turn.** If state is gone, the
coordinator loop observes closure, drops what it would have sent, and serves turns
exactly as it did before the leg existed, per the loss clause of `weaver-state-PRD`
section 3. The holdings meanwhile stand in the latest save point and the record, and the
next load resets to the latest published save point and records the reset on the trace,
the distillates landed since it kept by the record and replayed by no default, per
`weaver-state-PRD` section 4. There is no buffering, no retry, and no backpressure onto
the turn path: the derivative is rebuildable from the record, so the cheapest honest
answer to a broken seam is to stop distilling until the next load. **A broken seam takes
no save point** (the operator's ruling of 2026-10-08 on #99): where the tee has stopped
distilling, the holdings miss what came after, so the coordinator loop asks no snapshot;
the save point and the clean unload refuse, and the next load records the reset, never a
stale save point published as whole. **It is said once**, on the operator's approval of
2026-12-28: the turn loses nothing, and what follows is not remembered, so the
coordinator loop authors one `fault` `state_lost` a run after the turn's close that
finds the tee lost or the seam dead (`weaver-coordinator-Spec` section 4).

**The state member writes each distillate that landed to a changes file in its room
while the agent runs**, on the operator's approval of 2026-12-29, and no sender and no
ask waits for that write. The answer of `restored` alone waits, for the making of the
run's first file. After a crash the load lands the file over the save point it follows,
up to the last finished turn
(`weaver-state-Spec` section 3.1). That narrows the loss above.

**A malformed distillate is the sender's defect.** State refuses it by
closing nothing: the event is dropped, the defect is state's to surface when
the serve direction gives it a voice, and the record remains authoritative
for what was elected. The seam does not fault the worker for a bad row.

**A dead or silent peer costs the answer and never the turn.** The serve direction fails
the way the ingest does: where state is gone, or an answer does not arrive inside the
coordinator loop's bound, the coordinator loop proceeds as if nothing were held, the
loop composes its turn without the fact, and that ask is not sent again. **An answer that
is only late leaves the seam standing** (section 2's table), and the next ask is sent and
answered. A malformed ask is dropped by the custodian without an answer, which the
coordinator loop's bound converts into the same missing-answer outcome, and a malformed
answer is dropped by the coordinator loop to the same effect, and retires the seam, as a
closed channel does. In every one of these the record remains whole and the next load's
channel asks again against holdings that never moved. The `filtered` ask is retried on the same standing (section 2), its answer
carrying the ordinal that tells a late one, and so is the `behind` ask. The `identity`
ask of section 2 at a
diagnostic load is the stated exception, ruled 2026-09-04 and narrowed 2026-10-02: its
miss refuses the enter rather than costing an answer, the turn it would cost being every
turn of the replay. The `restored` ask at a serving enter is the second, ruled
2026-10-02 on #58: its miss or refusal refuses the enter, a `load` event naming state
the member never restored being an untrue record.

## 6. What neither party may do

- Neither party writes the trace through this seam, in either direction. The
  distillate is a projection of the record and nothing here flows back.
- Neither party exposes this seam to the model. There is no tool, no verb,
  and no path from the loop's interior to either end.
- Neither party carries state across sessions through this seam. The holdings
  cross by save point, written into the member's room and published by admin, per
  `weaver-state-PRD` section 4, and no byte of a save point crosses here in either
  direction.
- Neither party hands the agent a save point or its own raw trace. What the agent
  receives is what the loop serves it as composed context, per the operator's
  ruling of 2026-10-02.

## 7. Change protocol

A change to the distillate's shape, to the election's semantics, to the
ask vocabulary, or to the answer's shape or its ordering guarantees
touches this contract, and every party merges in the same act. The serve
direction's first shape was a change under this protocol and landed
2026-08-19 with the loop act the charter named, which is the
sentence above kept as the rule it demonstrated: a second ask name enters
by the same door. **The schema's content is not a change under this protocol**: what
the agent's laid schema says is Weaver Web's, and a changed schema, a changed election
among it, is a new agent, on the operator's rulings of 2026-12-11. Its carriage in the
opener is this contract's, and so is any ask that serves what a schema holds.

## 8. Conformance

The ingest direction is testable against the living producer: a real load, a
real election, real events crossing, and the holdings queried for exactly
what the election named, attributable by envelope. The dead-peer clause is
testable by killing the member mid-run and watching the turn path not
notice. Both land with the code act that opens the seam.

The replay ask is testable against the living pair under a diagnostic load:
a preload landed and sealed, the ask answered with every elected event in
landing order, and the same ask observed waiting in all three unsealed
states, before the dial, mid-stream, and after a sealless close, rather
than answering over emptiness or a prefix, which is the perturbation
its assertion in `weaver-state-Spec` section 4 watches. The retry sequence
is its own case: a parked ask outlived by its asker's bound, a second
replay ask replacing it on the same channel, the seal landing, and the
answer arriving once, for the newest ask alone, the replaced one cleared
unanswered.

The serve direction is testable against the living pair: a real load, real
events landed, and the shape ask answered with exactly the runs and counts
the record shows for the session, in first-seen order. The recall ask is
testable the same way: the answer's events are exactly the elected
message-kind rows, in landing order, bounded to the named turn count where
one was given and by section 2's cut, byte-faithful to what the tee carried in. The answered-against
clause is testable in time: asks interleaved with distillates, each answer
holding every count the stream carried before its ask and nothing sent
after it. The serve half of the dead-peer clause is testable by asking with
the member gone and watching the turn complete without the fact inside the
bound. All three land with the loop act that shapes the surface.

The snapshot ask and the load's restore are testable against the living pair: a real
load, real events landed, the snapshot ask answered with the position of the last
distillate it carried before the ask and a name no earlier save point holds, a second
load restoring it through the spawn descriptor holding what the first held at the ask,
and a rebuild from the record through the stamped position holding the same, ask for
ask, the installed declared tables' rows and a `state.write` under an election that
does not carry both its `key` and its `value` excepted as section 4 states. They land
with the code act that stands the store primitive.
