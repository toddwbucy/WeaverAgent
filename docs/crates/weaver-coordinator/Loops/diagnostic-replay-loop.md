# Diagnostic Replay Loop

**Status:** MERGED, v0.8, proposed 2026-10-29. The workflow for diagnostic replay,
filed under the coordinator loop's `Loops/` container per the Document Format's
container entry. It argues no edges of its own: the seams it walks are declared in the
crate charters, and a graph block here would duplicate a record that already has a home.

**Document ID:** `diagnostic-replay-loop`
**Parent:** `weaver-coordinator-PRD`
**Editorial:** Per the Working Rules.
**Landing PR:** #393

---

## 1. What this loop is

The diagnostic substrate's workflow, per `weaver-diagnostic-PRD` section 3:
the loop that re-executes a finished session's forward passes under a
diagnostic binding, with whatever passive readers the load elected observing.
The null replay of that charter's section 4 is this loop run with no reader
elected, and every certified instrument after it is this loop with a reader
on, which is what the charter means by the class being authored once.

**It runs in the coordinator loop's seat under a diagnostic binding.** The binding's
kind selects the compiled replay at the run's opening rather than on an arriving frame,
because under a diagnostic binding no frame can arrive, there being no gate. **That
entry landed 2026-08-31**: `weaver-coordinator-Spec` section 6.2 carries the second
criterion beside the frame's, the seat granted once at the run's opening on the run
itself as the work, the sealed preload having arrived owed its certification. An earlier
form of this sentence rested it on the precedent the context-injection loop set, which
does not carry it: that loop gained a port on a seat a turn had already granted, and a
turn begins at the gate and nowhere else. The loop composes what the seat grants and
nothing else - the state port, the decode surface, the flush and, since 2026-09-26, the
elision - and it mints no port, per `weaver-coordinator-Spec` section 6.

**It is no exception to the one deployed loop**, per the operator's rulings of
2026-10-02 on issue #1. The loop an agent serves under is state management, the wire
file laid in the agent's loop folder (no loop is compiled into the worker since the
operator's ruling of 2026-11-29), and no declaration elects it. This loop is not elected: it is what
a diagnostic binding runs, the binding's kind selecting it at the load, and it manages
no state, re-executing a finished record rather than composing a new one. The Python
worker and `loop-file` retired on the ruling of 2026-10-20 (#180).

**What it refuses is the substrate's three refusals**, per the charter:
nothing enters from outside, the working structure is preloaded and read
positionally, and nothing writes back to what is under examination.

## 2. The walk

The operator starts three acts, the second while the first still waits, and the loop is
the third:

1. **Load the diagnostic agent.** The declaration admin loads arrives
   already derived, step 2's first half having run before this one, per
   `weaver-analysis-PRD` section 3 as amended 2026-09-01. Admin stands the
   interior without Gate and
   the state member with its preload door, per `weaver-agent-PRD` section 6
   and `weaver-analysis-state-contract`. The run opens, the loop takes its
   seat, and its first act is the replay ask below, so the agent at this
   moment is waiting on custody rather than idle. **This loop's entry is not
   a turn's.** A serving loop runs when work arrives through Gate, and a
   diagnostic binding has no Gate, so nothing arrives to start this one: it
   runs from the run's opening (`weaver-coordinator-Spec` section 6.2), and this
   document records the difference rather
   than inventing a lifecycle event for it, a declared trigger nothing
   raises being the empty joint apex section 9 refuses. **The seat's second
   criterion landed 2026-08-31 in section 6.2**, this loop having been the
   creditor that named the gap: under a diagnostic binding the seat is
   granted once at the run's opening, on the run itself as the work, and
   the two criteria partition by binding with neither widening the other.
2. **Run the driver.** `weaver-analysis` parses the record from Weaver Web's
   store, outside the agent, and writes the election, the distillates and the
   seal to its standard output. The operator carries that stream to the
   preload door (`weaver-analysis-state-contract` section 1). **The driver also
   derives the declaration step one loads**, per `weaver-analysis-PRD`
   section 3 as amended 2026-09-01 on issue #394: every source-run fact
   from the record, the analyst declaring only device placement, the
   readers' elections, and a distinct diagnostic destination. The
   derived declaration and the explicitly diagnostic preload name that same
   destination, while the source facts stay record-derived. Derivation runs before step
   one. **The preload runs beside step one's load and never after it**: the
   load answers only when the door is sealed (`weaver-coordinator-Spec`
   section 6.1), so an operator who waited for the load before the preload
   would hold both until the load refuses at its bound. **What the diagnostic election
   holds is `weaver-analysis-Spec` section 3's**, composed from what this
   loop reads, and what follows sketches its shape rather than fixing the
   set: the message kinds, `model.request` for each turn's rendered
   contribution and template identity, `model.measurement` for the recorded
   token path the certification compares against, and **`load`, without
   which step one of section 3 cannot read the tee's election and no claim
   about the state can stand**. A divergence between this sketch and that
   section is a defect against that section.
3. **The loop replays.** Its replay ask answers at the seal, per
   `weaver-coordinator-state-contract` section 2, returning the session's
   elected events in landing order. The loop walks the turns positionally
   and re-feeds each turn's recorded contribution through the decode seam,
   and the readers elected at the load observe the forward passes.

**The walk's unit is the generation, grouped from the envelope, and a
grouping that does not resolve rejects the replay.** The answer's events
group by run and turn from their envelopes, in landing order. Turn-bearing events feed
the walk, and turnless ones, the seated prefix, the run brackets, a recall, inform input
identity and feed nothing positionally. **A resident edit is a step of the walk**, as of
2026-09-26 (#673 item 1): a flush or an elision the source made between two turns is
driven through the seat's own port with the record's counts before the later turn
re-feeds, so that turn draws on the resident the source's did, and a reproduction whose
counts disagree with the record's closes the pass abandoned at identity, naming both.
**A flush carrying a turn is a pass's own** (`weaver-coordinator-loop-contract` version 2),
and it is reproduced inside that turn's bracket, before the generation that followed it
in the source, or after the turn's last generation and before its close. One that landed
before its pass's first generation falls before that generation, and one naming a pass
that ran no generation falls between brackets, that pass having none to replay. Inside a
bracket a reproduction that ends the pass closes the bracket first, as a re-feed does.
The destination's own flush stays turnless, its recorder refusing a turned one. An edit
landing while a request stands unpaired, holding no counts, or naming a turn another
turn has followed rejects the grouping. The M1 run `m1-002` flushed at 255 and re-entered at 259, and a walk that
passed the flush by re-fed turn 37 onto every earlier turn's tokens and diverged there.
**The prompt is the one event of another run that passes.** A chat's own run holds no
text of its prompt, which the `Seeding` run entered, so the holdings carry that run's
turnless `message.system` beside the chat's events, anywhere in them. The enter's
`identity` ask has seated it already (`weaver-coordinator-state-contract` section 2), by the
same open as a serving load's. **It must be the prompt the source seated**: the digests
of the newest run's turnless `message.system` events, in landing order, equal the
`seated` list of the source's own identity `recall`, or the identity step refuses the
source, naming both lists. So a prompt missing from the holdings refuses too, and is not
met as a divergence. A prompt of another run beside a source whose recall names none
refuses. Any other event of another run refuses, since this pass replays one run. The
elected `recall` therefore carries `seated`, and a source whose recall has no such
member and whose prompt stands in its own run certifies as before. The prompt's token
identifiers are not on the record: the digest holds its text, and the template and the
weights hash are compared as every generation's are.
**A source whose open recorded an `identity_prefix_unrecorded` fault does not certify**:
the identity step refuses it, the input its run opened under being missing from the
record, and a fault of any other case passes by. Within a turn, `model.request` and
`model.measurement` events pair in landing order, each request to the first unpaired
measurement after it, because a turn holds one pair per generation and tool rounds make
several generations of one turn the ordinary case. A measurement with no preceding
unpaired request, a request left unpaired at the turn's end, or counts that disagree
reject the replay before any forward pass, naming the run and turn, and nothing is ever
paired across turns: a replay over a grouping the record does not determine would be a
replay of a conversation that never happened.

**The re-feed is by the record and never by rendering.** The loop feeds the
rendered contribution `model.request` recorded, per the operator's ruling of
2026-08-12 that the record holds the rendered form precisely so a replay
does not re-render through a template that may have changed. Tokenization
identity is verified against the recorded token identifiers of
`model.measurement`, which is `weaver-agent-PRD` section 8's reproducible
claim exercised rather than assumed, and a mismatch is a failed certification and not a
lesser reading. The re-feed carries those identifiers beside the string, so a record
whose outside text spells a marker tokenizes as it was recorded, and what is compared is
still the SPU's own tokenization (`weaver-spu-Spec` section 4.6). **The post-flush input
is the recorded rendered delta**: the re-entry a loop builds after a flush is inside the
later turn's `model.request`, so the replay re-feeds it as it re-feeds any turn, and the
source's `recall` event, which the holdings
carry, names the custody events that re-entry was drawn from. **A post-flush request
with no recall before it does not certify**, as of 2026-09-26 (#690 item C2.10): on a
record new enough to carry the `recall` kind, the identity step requires a recall of the
`recall` verb between each flush and the next `model.request`, and refuses the source,
naming the flush and the turn, where one is missing. The enter's identity recall does
not stand in for it, being the answer to another ask. **A record is new enough when its
holdings carry any `recall`**: the schema carries no format marker, by the versionless
rule, and the kind's presence is what says the record's recorder and seat record
recalls. A record holding none is read as older than the kind and certifies as before,
which is also the case of a run with no state member, whose seat has no recall to make.
**A flush owes no recall once the source's state was lost**, as of 2026-12-28: a recall
answers nothing then, and the `state_lost` fault (`weaver-coordinator-Spec` section 4) says so.
That holds for the turn the fault follows and for every later one. A flush in an earlier
turn still owes its recall.
**The loop's own asks say what a flush owes, where the record holds them** (#933).
`loop.ask` names every ask that the loop was answered. A loop that asks for no recall
between its flush and its next `model.request` put nothing back, so it owes none, and
its run is replayed as it was. One that asked for a recall there, on a record that holds
no `recall` for it, lacks its provenance and is refused as above, a second flush between
the two changing nothing. Holdings with no `loop.ask` are judged by the rule above
alone.
**A flush in a run whose `load` names `turn_context` independent owes no recall**, as of
2026-11-10 (#423), until the code act that retires the election (`weaver-types-Spec`
section 2): context management being the loop's, that act has the replay read whether a
flush owes a recall off the record's own events, not off the declaration. Until then: under that election the source's loop composed no re-entry, each
turn's request carrying its own delta onto the identity prefix per `weaver-coordinator-Spec`
section 6, so no recalled provenance stands to be accounted for, and the walk still
reproduces each flush's counts as it does any resident edit. The identity step reads the
election from the `load` event the replay answer carries, the record's own statement of
it as the diagnostic election carried it across, never inferred from the events that
followed, as section 3 reads the tee's election from the record's statement of it rather
than recovering it from what it produced. The holdings carry the member only where the
diagnostic election names it, per `weaver-analysis-Spec` section 3, which
toddwbucy/WeaverAnalysis#16 asks to name it. **Where the load or its member is absent
the rule stands**, and a source whose flushes have no recall refuses as before. Enforced
by a perturbation-verified test over that shape: it certifies where the load names
`independent` and refuses where it names `continuous`, names nothing and is absent,
watched to fail when the election is dropped and when the exemption is granted under
every load.

**The re-feed exchange landed 2026-08-31 and this walk runs against it.**
The serving seam's append-and-generate samples, and a replay samples
nothing: the drive is the decode contract's sixth exchange under
`weaver-spu-PRD` section 13.14, appending the recorded path, running the
forward passes, computing each draw as a generation would and appending
the recorded token whatever the draw said, answering in its own type with
the recomputed draws in the measurement. An earlier form of this paragraph
named the drive as the one act standing between these papers and a running
null replay, and that act is the one that cleared it.

**A generation that drew nothing is re-fed with its empty path**, on the planning seat's
answer of 2026-12-28, and certifies where its input does. Before, it refused the whole
source. Its pass writes no `residual.column`, there being no drawn token to stand
beside. The record says why nothing was drawn, in that generation's `model.output`:

- `finish` `completed`: the model drew its end mark first.
- `finish` `length`: the generation was bounded at zero tokens.
- `finish` `stopped`, `resident` equal to `capacity`: the input filled the context, and
  nothing could have been drawn, whether or not a stop came too.
- `finish` `stopped`, `resident` below `capacity`: a stop came before the first draw, and
  the turn's close names what sent it.

**Each re-feed carries the sampling values its recorded generation ran
under**, on the operator's ruling of 2026-11-11 (`weaver-spu-Spec` section
8): the six members of the recorded `model.request`'s `sampling` block, and
never the declaration's defaults. The draws a re-feed computes are a
generation's, so they are computed under the values that generation
carried. **It carries the recorded rule's key too**, on the operator's
ruling of 2026-12-09 that the seed is keyed to the loop's ask: where the
block names `seed_rule` 2, the re-feed carries the block's `tag` and `round`
as its `draw`, and where it names none, the SPU derives under the first rule
(`weaver-spu-Spec` section 8.5). Input identity has already required the
block whole (section 3, step 1), its `tag` and `round` included where it
names `seed_rule` 2.

## 3. Certification, walked

Management during the walk follows DIAGNOSTIC-INTERRUPT in weaver-coordinator-Spec
section 6.2. Stop against an open recorded turn ends this pass after the same turn's
accounting, without retrying or proceeding to another generation. A graceful Leave
allows only that turn to finish, and a force, rollback, join or drain expiry can
interrupt it. With no declared drain bound, the graceful drain is unbounded under
the existing lifecycle rule. Management remains responsive and force-unload is the
recourse for a blocked turn. The cancellation interval starts at the accepted
interruption, not at the graceful Leave. That accepted management request admits no
new replay.closed.
An earlier accepted closing event retains its original author and outcome. Stop with
no turn open answers AtRest and
does not cancel the pass. Leave with no turn open ends admission of further work.

The decode seam's RefeedInterrupted result retains a truthful recorded prefix and
settles before Cancel's AtRest. The loop never compares it as a completed generation.
It keeps prior diagnostic observations and closes any open turn with the accepted
management cause, then retains the run for later management or gives its pending Leave
back to lifecycle cleanup. The unclosed replay bracket remains unended. A new
certification is a fresh load, never a continuation of this partial drive.

The charter's section 4 procedure, as this loop performs it:

1. **Input identity first.** The loop establishes, from the answered
   holdings alone, that what it is about to feed is what the record says was fed: the
   rendered contributions, their template identities, the sampling parameters, the model
   identity and weights hash against the binding the load declared, and the prompt-block
   partition. A record missing what its claim requires fails here, before any forward
   pass, which is the completeness-is-claim-relative rule doing its work. Where the
   field is elected, a recorded `top_k` above its depth, or zero, fails here too, naming
   both numbers, because every re-feed of that generation would refuse
   (`weaver-spu-Spec` section 7.5). **The weights and the engine are judged at
   the first answer**, since only the SPU's answer names them: the weights hash, and the
   engine's name, version and commit (`engine.backend`, `engine.build.ggml_version`,
   `engine.build.ggml_commit` of `model.measurement`). A difference ends the pass
   abandoned at identity, naming the member and both values, before a token of that
   answer is judged. An engine built again from one commit is the same engine, though
   its files have other digests. A record that names no engine is replayed, and its
   engine not judged. **A claim
   about the state rests on one fact beyond that list, and it is claim-relative the same
   way**, per the charter's section 4 and `weaver-agent-PRD` section 8: the tee's
   election. It is the rule that decided what the original agent's state held, so a
   projection under a different one builds different holdings. This workflow
   explicitly names that projection as a different diagnostic session, and token-path
   certification does not certify those holdings as the original state. A claim of
   reconstructed state requires a separate comparison under the recorded rule. **The
   loop reads it from the record's `load` event and never from the holdings**, which
   is why the record carries it at all: the holdings are what that rule produced, so
   recovering the rule from them would be
   reading a projection to learn what did the projecting, and a rule that dropped a kind
   entirely leaves nothing behind to read. **A record written before that member existed
   fails a claim about the state and not a claim about the token path**: the null replay
   of step 2 rests on the recorded identifiers alone and stands, and everything resting
   on the holdings does not. The loop says which the record is good for rather than
   replaying under a guess or refusing a run it could have made.
2. **The null replay.** No reader elected. The recorded path re-feeds, the
   recomputed token identifiers match the recorded ones exactly, integers,
   or the certification fails naming the first divergent position, in the
   coordinate `weaver-diagnostic-Spec` section 3.3 states, the resident length
   at the draw, so the divergence and the field row it fell in share a key.
3. **Again, with the reader, as its own load.** The readout election rides
   the declaration and is read at the load, per `weaver-agent-PRD` section
   8, so the reader pass is a second load of the same declaration with the
   election on rather than a later phase of the first: the decode state is
   fresh by construction, each pass runs as its own run with its own run
   reference, and the two passes' records never share a bracket, which is
   what keeps the token-path comparison and the passivity claim clean of
   each other. The token path must match as before, and the reader's
   presence changing
   any token is the read failing its own passivity claim. The reader's
   vectors compare exact within one device model and within the GPU float
   tolerance across models, per the charter's section 4 as measured
   2026-09-01.

**A failed certification refuses the readout and keeps the run.** What was
attempted and where it diverged lands in the run's own record, the
diagnostic-trace this run authors through `weaver-diagnostic`, per
`weaver-agent-PRD` section 6 as ruled 2026-08-24. The record streams to
Weaver Web as every run's does (`weaver-admin-operator-contract` section 8.5), and
`weaver-analysis` reads it from Weaver Web's store and judges there. An earlier form of
this paragraph had the run authoring nothing and the divergence reaching the driver as
an answer, which the same date's ruling replaced. The capture artifact act shapes what
an artifact would have carried. An uncertified replay producing no artifact is the
no-second-instrument rule's floor case: not even the first instrument reads from a
replay that did not certify.

## 4. Failure, in the loop's terms

- **The replay answer is absent, for any of its reasons.** The seat's
  replay port serves nothing alike for a leg that is down, an answer that
  is malformed, and a bound that expired on a seal that never came, per
  `weaver-coordinator-Spec` section 6, and the loop does not tell them apart
  by outcome: none is an empty replay. An empty session is a sealed answer
  carrying zero events and fails input identity in the ordinary way, where
  an absent answer is no answer at all, so the loop ends its run having
  replayed nothing and the account says so in the diagnostic-trace, which is
  how the operator learns it, before unloading and retrying. A dead driver's
  prefix needs no cleanup, the next preload's opener retiring it.
- **The replay answer is past its bound.** The member answers the size and the bound
  (`weaver-coordinator-state-contract` section 3), and the loop closes abandoned at once,
  `replay_answer_past_bound` naming both, with no identity and no `recall`. The remedy is
  the driver's: fewer turns, or fewer elected members.
- **The holdings fail input identity.** The loop refuses at certification
  step one, named above.
- **Management interrupts the pass.** The state table, original cancellation interval
  and failure cleanup are DIAGNOSTIC-INTERRUPT's. No completed-path answer or
  certificate is fabricated. Field and column observations remain true partial
  evidence. Diagnostic Leave still has no save point, gate or wind-down generation.
- **The decode seam refuses mid-replay.** The loop ends the run and the record
  it authors carries where the replay stopped. **The no-write guarantee is the
  third refusal's and does not reach that record**, which is the point of
  authoring one: a partial diagnostic-trace is the honest account of a replay
  that stopped, bracketed and readable, and refusing to write it would leave
  the operator with a silence to interpret. What the guarantee scopes to is
  what a later reading would rest on: no holding and no artifact takes a byte
  from the partial work, and `weaver-analysis` produces nothing downstream of
  a replay that did not certify. The decode context the forwards
  mutated and whatever measurement work was in flight are transient, die
  with the run at the leave, and a retry is a fresh load meeting them
  never, which is the same freshness the certification's two-load split
  already rests on.

## 5. What this document does not carry

The capture artifact - identity, custody, dataset shape, quota - is
`weaver-analysis-PRD` section 4's owed act, that crate holding the reading, and this
loop writes no artifact until that act lands. The re-feed exchange is the decode seam's
owed act, named in section 2. The driver's own shape is `weaver-analysis-Spec`,
landed 2026-08-27.
**The record's shape landed 2026-08-27** in `weaver-diagnostic-Spec`, which carries the
twenty kinds of the record since 2026-10-13, nineteen from 2026-09-26 and seventeen from
2026-08-31, the flush and the elision among them because section 1's grant names both
and the loop reproduces a source's, the recall because the replay port authors one, the
refusal because that grant and section 4's third failure both produce one, the
unrecovered call because a re-feed's answer reports one where the recorded path's parse
refuses a call, and the outcome the certification reaches. The seventeenth,
`residual.column`, is the coordinator loop's authoring from the seam's column stream
rather than an act of this loop, so this loop's own authored set is unchanged by it: the
loop drives the replay and the columns ride the pass where the ask stood, per that
Spec's section 3.2. This document is the workflow that binds them, and it moves when any
of them lands, per the Working Rules on documents that cite owed acts, which is what
this entry records.
