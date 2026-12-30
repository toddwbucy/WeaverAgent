# State management Spec 16 - The operator's trace filter

**Status:** MERGED.

**Landing PR:** #838

**Version:** 0.1 **Date filed:** 2026-12-17 **Document ID:** state-management-spec-16
**Parent:** state-management-primitives-PRD

## 0. What this document is

**TF-0.** This Spec defines the operator's trace filter. The operator lays rules with
the agent's schema, and each rule copies members of one kind of event into a declared
table, so state fills itself from the trace as the agent runs. The loop never runs a
rule. It rests on the operator's approval of 2026-12-17 (goal g18), and on his words of
the same day:

- State "gets updated as soon as it hits the trace. It gets teed off and it
  automatically gets updated."
- "We need to have a block that literally like, what filters, what fields are you
  automatically pulling from the trace that need to be put into state."
- "What's in state when the agent queries is what's in state. What gets put into state
  is completely up to the operator and is set up automatically."

**What exists before it.**

- The tee's election picks payload members of each kind into the store's `event` and
  `field` rows (`weaver-trace-Spec` section 11, `weaver-state-Spec` section 4).
- A named append fills a declared table only when an action fires it or a loop names it
  (`weaver-coordinator-loop-contract` section 2.2, `change_state`). The member lands
  it and holds its outcome for the `append` ask (`weaver-state-Spec` section 4,
  `state-management-spec-15` VB-APPEND). The behaviour rows and the lookup that fire it
  belong to act S15-C, and before then a `state.append` is a loop's alone.
- The store's own `turn` table is the one fixed projection of an event into a table
  (`weaver-state-Spec` section 3).

So no general mapping from the trace's members into the operator's declared tables
exists. This Spec specifies one.

## 1. The design in one view

1. The operator writes `[[rule]]` sections in the agent's `schema.toml` (TF-RULE). Admin
   lays them with the file, so a changed rule is a new agent (TF-SCHEMA).
2. At each load admin resolves `carried` beside the operator's election: every rule's
   kind and paths, so the tee carries what the rules read, within bounds that keep any
   one frame a rule adds to from losing the tee (TF-CARRY).
3. The recorder accepts and sequences each line, feeds it to the tee and enqueues it to
   the record's sink, as it does today.
4. The member lands the line's event row, then runs every rule whose kind and conditions
   match it. Each rule's row lands, or is refused alone (TF-RUN).
5. Each row names the event it came from, by run and sequence (TF-ROW).
6. After each turn, and once in a leave, the coordinator loop asks the member for the
   rules' outcomes and authors one `state.filtered` record naming them, how far the member
   has seen, any outcomes it could not hold, and the tee's loss. The member drops an outcome
   only once an ask says it was recorded (TF-RECORD).

**The tee selects and the member computes.** The tee never computes (`weaver-trace-Spec`
section 11, the assertion `trace-tee-selects-never-computes`), and organizing what it
holds is the state member's (`weaver-state-PRD`). So the rules run in the state member
as it lands each line. That is inside the agent, on every line the recorder accepts,
beside the line's way to the record's sink, and never in the loop.

## 2. The rule

**TF-RULE. A rule is a name, an `about`, one event kind, its conditions, one declared
table and its copies**, from 0 to 32 rules a file (`SCHEMA_RULE_BOUND`), in the laid
schema's `[[rule]]` list (`weaver-types-Spec` section 2.1):

```toml
[[rule]]
name = "chat_turns"
about = "Each turn the chat loop opened: who dialed and what was asked."
kind = "turn.started"
table = "chat_turns"
match = [{ path = "loop", equals = "chat" }]
copy = [
  { column = "dialer", path = "source.dialer" },
  { column = "request", path = "request" },
  { column = "turn", path = "envelope.turn" },
]
```

- **`name`** is an identifier under section 2.1's rule. Query, append and rule names are
  unique in the file together.
- **`kind`** names one kind of the trace's vocabulary, else `BadValue` naming
  `rule.<n>.kind`. The floor holds the vocabulary's spellings as `TRACE_KINDS`, listed
  in `weaver-types-Spec` section 2.1, which Weaver Web reads to check a rule before it
  lays one, and the parse judges the kind against it. The floor links no trace crate, so
  a coordinator loop test pins `TRACE_KINDS` to the trace's kinds (`weaver-trace-Spec`
  section 3), and the coordinator loop judges each rule's kind again at the enter as the
  backstop (`weaver-coordinator-Spec` section 6.1). So a misspelled kind never lays, and
  never stands a rule that silently matches nothing. It names none of these: - `save_point`
  and `admin.act`, which the tee never carries; - `state.write`, `state.append`,
  `state.change`, `state.remove`, `state.clear` and `state.filtered`, which are
  themselves state's records (TF-WRITE).
- **`match`** lists 0 to 8 conditions (`RULE_MATCH_BOUND`), and the rule matches an
  event only where every condition holds. A condition is a `path` and an `equals`. - The
  path names a member of the event's payload, in the election's path grammar
  (`weaver-types-Spec` section 2). A path absent from the event fails its condition. -
  **A path only where the tee can carry it**, else `BadValue` naming the path: a rule on
  `turn.path` or `match` names no payload path, since no election carries their payloads
  (`weaver-trace-Spec` section 3), and copies only the envelope's members; a rule on
  `message.system` names top-level members alone, since a turnless `message.system`
  crosses as top-level pairs (`weaver-trace-Spec` section 11). No kind's payload holds a
  member `envelope`, so a condition's path never begins there, and a copy's only as one
  of the five below. - `equals` is a TOML
  string, integer or boolean. It holds where the member is a JSON value of the same type
  and equal value. A string never equals a number, and a member that is an object or an
  array equals nothing. - An empty `match` matches every event of the kind.
- **`table`** names a declared table of the file, else `BadValue` naming
  `rule.<n>.table`. It names none of the nine tables (`state-management-spec-15` section
  8), no table a named append names, and no table with a search index
  (`weaver-types-Spec` section 2.1), else the same refusal. So a table takes rows from
  rules or from appends, never from both (TF-BESIDE).
- **`copy`** lists, for each column the rule fills, the member it copies: `column`, a
  column of the table, and `path`. The path names a payload member, as a condition's
  does, or one of the envelope's members the tee carries: `envelope.session`,
  `envelope.run`, `envelope.turn`, `envelope.kind` and `envelope.sequence`. A column
  copied twice, or naming no column of the table, refuses `BadValue` naming
  `rule.<n>.copy.<m>.column`.

**The table's shape is the rule's to meet**, judged at the parse, each failure refusing
`BadValue` naming `rule.<n>.table`:

- Its key is one `integer` column, and no rule copies it. The store assigns it, as the
  engine's rowid, as for an append's table.
- It carries three required `text` columns the member fills and no rule copies:
  `event_run`, `event_sequence` and `origin` (TF-ROW).
- Every other required column has a copy, so no row can fail for a column the rule
  leaves empty unless its member is absent from the event.

**A rule is no free SQL.** The file carries no statement. The member builds the one
`INSERT` from the copies and proves it at open as it proves a named append: an `INSERT`
into that one table and nothing else (`weaver-state-Spec` section 3).

## 3. Where a rule runs

**TF-CARRY. The tee carries what the rules read, apart from the operator's election.**
At each inventory admin resolves the tee's election from the laid file as today, and
resolves beside it `carried`: for each rule's kind, every payload path its conditions
and copies name, by the floor's `SchemaFile::carried` (`weaver-admin-Spec` section 4,
`weaver-types-Spec` section 2.1). **Every condition's path of a kind goes before any
copy's**, on the planning seat's answer of 2026-12-25. `keys` is unchanged, so the operator's election means
what it meant. **The rendering of the election with `carried` stays inside
`SCHEMA_ELECTION_BOUND`**, judged at the parse, else `BadValue` naming `rule`.

**The tee bounds what the rules add to a frame** (`weaver-trace-Spec` section 11). For a
line of a carried kind it adds the carried paths' pairs in a frame member of their own,
`carried`, beside `pairs`, and adds none whose raw spelling passes 61,440 bytes, whose
addition would take the carried pairs past `CARRY_FRAME_BOUND`, 131,072 bytes, or whose
addition would take the whole frame past `CARRYING_FRAME_BOUND`, 204,800 bytes with its
newline and every name it may leave out.
Each path it leaves out for size is named in the frame's `elided`. A path the operator's
election already names crosses in `pairs` as today, and the rule reads it there. **A
frame whose envelope and elected pairs alone pass `CARRYING_ELECTED_BOUND`, 196,608
bytes with the newline, is the election's own to the byte**: the tee adds nothing and
names nothing. So no one frame loses the tee by a rule's addition: a frame the rules add
to goes whole into the tee socket's default send buffer of 212,992 bytes where nothing
large is unread there, and one that passes the buffer does so by the operator's
election, as before this Spec. This is selection by a size the tee measures, never a
value it computes.

**A burst can still lose the tee, and a rule's copies make that likelier.** The buffer
holds every frame the member has not yet read, and a frame that does not fit beside them
detaches the tee, whatever filled them. `weaver-trace-Spec` section 11 gives the sizes
measured: with 65,536 bytes unread the next frame fits up to 146,176, and with 196,608
unread up to 36,544. An operator whose rules copy large members of kinds that come close
together should expect it. The loss is on the record (TF-RECORD's `tee_lost_at`).

**A copy is left out before a condition is**, since the tee spends the frame's bound in
`carried`'s order. A copy left out refuses its row, `row-too-large`, on the record.
**Past 196,608 bytes of envelope and elected pairs the frame names none, so the member
tells it by its length** and refuses every row with a copy the frame does not hold,
`row-too-large`. There a member the line never held reads the same as one left out, and
its row is refused too: a refusal on the record, where a null would claim the line held
nothing. A
condition left out makes its rule not match, and nothing records it. Where the member
alone passes 61,440 bytes that answer is right for every value under 10,240 bytes, since
none spells that long. **What is left is two cases, both unseen:** an event whose
conditions' own members pass the carried pairs' room together, 131,072 bytes, or less
where the envelope and the elected pairs pass 65,536, so a later condition's member is
left out; and an event whose envelope and elected pairs alone pass 196,608 bytes, where
every condition on a member the operator did not elect is. In each a rule that would
have matched does not, and nothing on the record says so. An operator who elects large
members of a kind a rule names elects the rule's condition members too, which then cross
in `pairs` whatever the size.

**Every line that crosses lands its event row, and carried pairs land as no field
row.** The event row holds the envelope's members and lands for every line that crosses,
one that crossed only because a rule names its kind included, so a rule's row always has
the event it names (section 5). The field rows are the operator's election and nothing
more: the member reads the carried pairs for the rules and drops them, so recall serves
no member the operator's election left out (`weaver-state-Spec` section 4). A line that
crossed for a rule alone therefore leaves an event row with its envelope and no field
row.

**TF-RUN. The member runs the rules as it lands each line**:

1. It lands the event row and its field rows, as today.
2. It runs, in the file's order, every rule whose `kind` is the line's kind and whose
   `match` holds on the line's pairs and carried pairs.
3. For each, it binds every copied column from those pairs or the envelope, and the
   three filled columns (TF-ROW), and inserts the row inside a nested save point of the
   landing's transaction.
4. A rule whose row is refused rolls back to its save point alone, and its outcome is
   held as refused. The event row and every other rule's row stand.
5. The landing commits as one transaction, as today.

**The copy's types.** Each copied value is the pair's JSON value, judged against the
column's type:

| Column type | A value it takes | Else |
| --- | --- | --- |
| `text` | a JSON string, stored as its text | `type-mismatch` |
| `integer` | a JSON integer within a signed 64-bit integer, or a string of decimal digits within it, the canonical form's spelling of a large integer | `type-mismatch` |
| `boolean` | `true` or `false` | `type-mismatch` |
| `json` | any JSON value, stored in its compact spelling as carried | never |

A copied member absent from the line is `NULL`, and a required column left `NULL` that
way refuses the row, `missing-member`. A copied member the frame names in `elided`
refuses the row, `row-too-large`, since its value alone passes the row's bound or the
frame's, and so does one absent from a frame past `CARRYING_ELECTED_BOUND` (TF-CARRY).

**The trace line is never at a rule's mercy.** The recorder accepts and sequences the
line, feeds the tee, and enqueues the line to the record's sink whatever the feed did
(`weaver-trace-Spec` sections 5 and 11). The tee never blocks the turn path
(`weaver-trace-Spec` section 11), the rules run in another process after the feed, and a
dead member costs the distillate and never the turn (`weaver-coordinator-state-contract`
section 5). So no rule can lose, change or delay a trace line. No one frame a rule adds
to detaches the tee, and a burst of them can (TF-CARRY).

**What waits.** A turn never waits on a rule. The serve loop does: after each turn's
close, the next frame waits for TF-RECORD's answer, at most two seconds, and the member
answers it once it has landed every line the stream carried before the ask, rules
included.

**A rule runs once per line, in landing order.** The member lands lines in the order the
tee sent them, which is the record's order, so rows land in sequence order, and the
declared tables' rebuild, when it lands, lands the same rows from a record with no loss
(TF-RAM, TF-LOSS).

## 4. The row and its event

**TF-ROW. Each row names the event it came from.** The member fills three columns no
rule copies:

- `event_run`: the event's run, from the envelope;
- `event_sequence`: the event's sequence, the decimal string the record carries;
- `origin`: `filter`.

The run and the sequence name one record of the agent's trace, so a reader joins a row
to its event, and the agent page marks the event caught and shows the row.

**A rule's row is marked `filter`, a mark of its own**, on the operator's ruling of
2026-12-17 (`state-management-spec-15` VB-ORIGIN). A rule copies the record's text, and
the member does not judge which process produced it: a `message.user` holds the world's
words, and a `model.output` holds the model's. So a reader tells a copied row from gate
input by its mark: gate input is `external` or `operator`, and a row a rule copied is
`filter`, whatever text it holds.

- **In the order of trust, `filter` stands after `external` and before `tool`**, since a
  copied row may hold the world's words. A mix holding any gate input is `external`, and
  a mix of copied rows and the agent's own items is `filter`.
- A named query that reads a rule's table selects its `origin` column, as one reading an
  append's table does, and its answer is marked by that order (`weaver-state-Spec`
  section 4).
- **An answer marked `filter` follows its query's `translate_returns` switch** as one
  marked `external` does (VB-TOOLS), since it may hold the world's words.

**Only the rules write a rule's table.** No named append names it (TF-RULE), and admin's
Install state refuses an entry for it, or a part of one, `PromptRefused` naming
`entries` (`weaver-admin-Spec` section 4), so no row of it carries an `event_run`,
`event_sequence` or `origin` the member did not fill.

## 5. What records a rule's write

**TF-RECORD. The member holds each rule's outcome until the coordinator loop has
recorded it.** `state.filtered` names every row that landed and every refusal, with the gap
and `through` for the bound, on the operator's approval of 2026-12-17, so the agent page's
marks come from the trace alone.

**The member's holding.** It numbers the outcomes of each run from 1, `n`, one per rule
that matched a line, in landing order, and holds each:

- `{"n":N,"sequence":S,"rule":R,"row":K}` where the row landed, `K` the key the store
  assigned;
- `{"n":N,"sequence":S,"rule":R,"refused":C}` where it did not. `C` is `type-mismatch`,
  `missing-member`, `row-too-large`, `tables-full` (TF-BOUND) or `landing-refused`,
  where the table refused the row for a constraint.

It holds at most `FILTER_OUTCOME_BOUND`, 1024 outcomes the coordinator loop has not
acknowledged, between asks and not per run. **Past that it holds a gap**: the numbers and
the event sequences of the first and the last outcome it did not hold, and how many of them
landed and how many were refused. The holding stays full until an ask acknowledges it, so
the outcomes it did not hold are one contiguous run of numbers, and one gap at a time names
them. It also keeps `through`, the highest sequence it has landed in the run, a line of
any kind. A store that fails under a landing records no outcome and does not move
`through`, and the member's existing fault stands for the store (`weaver-state-Spec`
section 4).

**The `filtered` ask** is `{"ask":"filtered","run":R,"ordinal":K,"acknowledged":A}`: `K`
the coordinator loop's ask ordinal in the run, from 1, and `A` the highest outcome
number the coordinator loop has recorded, 0 for none. The member first drops every outcome
numbered `A` or
lower, and the gap if its last number is `A` or lower, then answers
`{"answer":{"filtered":{"ordinal":K,"through":S,"outcomes":[...],"gap":{...}}}}` with
every outcome it still holds, in number order, and the gap where one stands. It answers
against the holdings the stream carried before the ask, at once, and never parks. An
outcome leaves the member only once an ask says the coordinator loop recorded it, so a
late answer loses nothing. The answer is one line within the state seam's answer bound of 1
MiB: 1024 outcomes take far less.

**The `state.filtered` record.** The coordinator loop asks after each serving turn, once
the turn's last record is authored and its close sent to the dialer, and before the serve
loop takes the next frame. It asks once more in a leave, before the leave's `snapshot`
ask, so turnless lines are covered too. It drops an answer whose ordinal is not its
ask's, a late answer to an earlier ask. From an answer it authors one `state.filtered`
carrying `through`, every outcome numbered above its `acknowledged`, and the gap where
it is new (`weaver-trace-Spec` section 3). Once the recorder accepts that record,
`acknowledged` becomes the highest number it names, the gap's included. It is turnless,
since it follows the turn's close and a record inside a closed turn's bracket would
break it, and each entry names its event by sequence. An answer holding no new outcome,
no new gap and a `through` already recorded authors nothing. **An agent with no filter
rule laid asks nothing**, after a turn or in a leave, and writes no `state.filtered`
record, on the operator's approval of 2026-12-24: no rule ran, so there is no outcome to
tell.

**A missed answer is recorded.** The coordinator loop awaits the answer inside two
seconds, as it awaits `query` and `append`. Where none comes it authors `state.filtered`
with `unanswered` true, and `acknowledged` does not move, so the next answer carries what
this one would have.

**The tee's loss is recorded.** Where the recorder's tee has detached
(`weaver-trace-Spec` section 11), the next `state.filtered` carries `tee_lost_at`, the
first sequence the tee did not carry, and the coordinator loop sends no further
`filtered` ask in that load: the tee never reattaches within a load, so no later line
reaches a rule. The state seam shares the tee's socket, so a member that dies loses both,
and the record names that loss the same way, after the `unanswered` its ask meets.

The coordinator loop's side of one ask:

| State | Entered when | Leaves to | What holds |
| --- | --- | --- | --- |
| Idle | A turn opens, or the last ask was read or missed | Asked, after a turn's close or in a leave, while the tee stands | No ask is outstanding; `acknowledged` names the last outcome recorded |
| Asked | The ask is on the channel, behind every distillate before it | Read, or Missed at two seconds or a dead peer | The member answers against the lines carried before the ask |
| Read | An answer with the ask's ordinal arrives | Idle, after authoring `state.filtered` where it holds anything new | Each outcome is recorded once: only numbers above `acknowledged` are recorded, and the member drops only what an ask acknowledged |
| Missed | No answer in two seconds, or the seam dead | Idle, after authoring `state.filtered` `unanswered` | The member's outcomes stay held; a late answer is dropped by its ordinal |
| Lost | The tee has detached | none in this load | `tee_lost_at` is recorded once, and no ask follows |

**What a reader tells from the record.** For an event of a kind some rule names:

- an outcome naming its sequence says what each rule did;
- a sequence inside a gap's range says a rule may have matched it and its outcome was
  not held;
- a sequence at or below the latest `through`, with neither, says no rule matched it;
- a sequence above the latest `through`, or at or above `tee_lost_at`, says no rule saw
  it.

**The invariants.**

- A rule's row never lands without its event row, which lands in the same transaction.
- No rule runs on a line the recorder did not accept, since the tee carries accepted
  lines alone.
- Each outcome is recorded at most once, and none is dropped before it is recorded,
  while the member stands.
- Every record a `state.filtered` names precedes it in the record.

## 6. Bounds, failure, loss and RAM

**TF-BOUND.**

| Bound | Value | Home | Past it |
| --- | --- | --- | --- |
| Rules a file | 32, `SCHEMA_RULE_BOUND` | `weaver-types` | `BadValue` naming `rule` at the parse |
| Conditions a rule | 8, `RULE_MATCH_BOUND` | `weaver-types` | `BadValue` naming `rule.<n>.match` |
| Copies a rule | the table's columns, at most 32 | `weaver-types` | `BadValue` naming `rule.<n>.copy` |
| The election with `carried` | `SCHEMA_ELECTION_BOUND`, 8192 bytes rendered | `weaver-types` | `BadValue` naming `rule` |
| One carried pair | 61,440 bytes of raw spelling | `weaver-trace` | elided, and a row copying it `row-too-large` |
| A frame's carried pairs | 131,072 bytes, `CARRY_FRAME_BOUND` | `weaver-trace` | the rest elided |
| A frame the rules add to, whole | 204,800 bytes with its newline, `CARRYING_FRAME_BOUND` | `weaver-trace` | the rest elided |
| The envelope and elected pairs of a frame the rules add to | 196,608 bytes with the newline, `CARRYING_ELECTED_BOUND` | `weaver-trace`, and `weaver-types` for the member | nothing carried and nothing named, and a row copying a member the frame does not hold `row-too-large` |
| One row's copied values | 61,440 bytes, the sum of each value's JSON spelling as carried, `STATE_WRITE_VALUE_BOUND` | `weaver-state` | the row refused, `row-too-large` |
| Every rule table's copied values together | 268,435,456 bytes, `RULE_TABLES_BOUND` | `weaver-state` | the row refused, `tables-full` |
| Outcomes held between asks | 1024, `FILTER_OUTCOME_BOUND` | `weaver-state` | a gap, its range named |

`RULE_TABLES_BOUND` keeps the rules' rows from exhausting the member's RAM: the member
sums the copied values' spellings of every rule table, from the restored rows at open
and by each row it lands, and refuses a row that would pass the sum.

**A failing rule.** A rule's refusal costs that rule's row and nothing else. It never
refuses the line, the event row, another rule's row, the turn or the trace line. A
refusal is recorded by TF-RECORD and is no fault. A store that fails is the member's
existing fault, as it is for any landing.

**TF-LOSS. Where the record's reader holds less than the recorder accepted.** The rules
run on every line the recorder accepted, before its sink. A line can be accepted and
still never reach the record's reader: records still queued when the worker dies are
forfeited (`weaver-trace-PRD`), and a sink that names a gap in what it delivered loses
the lines in it. The record claims no more than the member said: a `state.filtered`
names outcomes of lines the member landed, and its reader judges them against what it
holds.

- **An outcome naming a sequence the reader lacks** is a row in state from an event the
  reader never received. The reader shows the row and marks its event missing, never
  caught.
- **A `state.filtered` the reader lacks** takes its outcomes with it, and the member has
  dropped them, since the coordinator loop recorded them. The reader marks the events
  between the `through` of the last `state.filtered` it holds and the `through` of the next
  one unknown, the gap in its own holdings naming the range.
- **The declared tables' rebuild** lands the same rows only from a record with no such
  loss (TF-RAM).

**TF-RAM. The rows are in RAM only while the agent runs.** A rule's table is a declared
table of the in-memory store (`weaver-state-Spec` section 3). A save point holds it, and
a restore loads it, as for every declared table. Rows landed since the last save point
are lost on an unclean stop, as an append's are, and a reset or a restore replaces them.
**A reader tells a recorded row that no longer stands** by the next load's `lineage`
(`weaver-trace-Spec` section 3): a row whose event is later in its run than the save
point that load restored, or in a run no load's lineage reaches, is not in the state
that load stands. A rule is a function of the record's lines and the laid schema, so
when the declared tables' rebuild from the record lands (`weaver-state-Spec` section 3,
a later act's), it stands a rule's rows by running the rules over the record's lines in
order, and lands the same rows from a record with no loss. Until then the rebuild stands
no declared table, a rule's included.

## 7. The schema is the agent

**TF-SCHEMA.** The rules are part of the laid schema, so they are judged with it, laid
with it and digested with it, on the operator's ruling of 2026-12-11 that the tee's
filter is part of the schema and a changed schema makes a new agent. A changed rule
changes the file's sha256, so the declaration's `[state-schema]` digest no longer
matches, and a save point taken under the old file refuses `schema-mismatch`
(`weaver-state-Spec` section 4). The agent cannot change its own rules: no ask, no loop
and no action writes the schema.

## 8. Beside named appends and behaviour rows

**TF-BESIDE. Rules sit beside named appends and behaviour rows, and replace neither**,
on the operator's approval of 2026-12-17. A table takes rows from one or the other,
never both. The reasons:

1. **Different triggers.** A behaviour row fires on the model's stated intent, a verb
   and noun pair the lookup matches (`state-management-spec-15` section 5). A rule fires
   on what happened, on every line of its kind, whatever the model said.
2. **Different inputs.** An append binds what the coordinator loop computes for an
   action: the received text, the noun, the turn, the time and the origin. A rule copies the
   record's members verbatim.
3. **Different provenance.** An append's row carries the origin the coordinator loop
   computed (VB-ORIGIN). A rule's row carries its event's run and sequence and the mark
   `filter`. One table takes rows from one of the two, so its rows' provenance is uniform
   and a query reading it knows which.
4. **Different owners of the moment.** An append is the agent's act inside a turn, with
   chains, budgets and a Failed outcome the match acts on (VB-MATCH). A rule is the
   operator's standing projection, and its outcome changes no turn.

A behaviour row cannot name a rule, and a rule cannot fire an action. The store's own
`turn` table stays as it is. It could later be stated as a rule, but that is not this
Spec's change.

## 9. The loop's keyed write

**TF-WRITE. The loop keeps its keyed `write` ask**, on the operator's pick of
2026-12-17, and the filter leaves it as it is. A rule never names `state.write`, so
under the cut of 2026-12-11 a loop's write still never lands in a declared table
(`weaver-state-Spec` section 4), whatever rules the operator lays. The other state kinds
are refused for the same reason: a `state.append`, a `state.change`, a `state.remove`
and a `state.clear` are already state's records, and a rule on `state.filtered` would
record its own outcomes.

## 10. What is enforced, and by which instrument

The code act buys each instrument below. Each is perturbation-verified before that act
claims it.

| Clause | Instrument | The perturbation it must catch |
| --- | --- | --- |
| TF-RULE | The parse's tests, a coordinator loop test pinning `TRACE_KINDS`, and the enter's tests | A rule naming a refused kind or a kind outside `TRACE_KINDS`, a payload path on `turn.path` or `match`, a dotted path on `message.system`, a table of the nine or an append's table, a copy naming the key, `event_run`, `event_sequence` or `origin`, a required column left uncopied, a ninth condition or a thirty-third rule, is parsed; `TRACE_KINDS` differs from the trace's kinds |
| TF-CARRY | Admin's inventory tests and the tee's distill tests | A rule's path is missing from `carried`, a copy's path goes before a condition's of its kind, `keys` changes by a rule, an election with `carried` past 8192 bytes is laid; a carried pair past 61,440 bytes crosses, the carried pairs of one frame pass 131,072 bytes, a frame the rules add to passes 204,800 or does not go whole into a socket's default buffer, one past 196,608 of envelope and elected pairs gains a byte, an elided path goes unnamed; a carried pair lands as a field row |
| TF-RUN | The member's landing tests | A rule runs on a line of another kind or one its conditions reject; a refused row takes the event row or another rule's row with it; rows land out of sequence order; a string is taken for an integer column other than as decimal digits; a copy of an elided member lands |
| TF-ROW | The member's and admin's tests | A row lands without `event_run`, `event_sequence` or the mark `filter`; a query reading a rule's table is answered without the mark `filter` or a less trusted one; an Install state entry for a rule's table is installed |
| TF-RECORD | The coordinator loop's and the member's tests | An outcome is dropped before an ask acknowledges it, or recorded twice; an answer with another ordinal is recorded; an ask is answered before a distillate carried ahead of it; the 1025th outcome is held, or a gap's range is not named; `through` moves past a line not landed; a turn's outcomes are not recorded before the next frame is served; a missed answer authors nothing; a detached tee is not recorded, or an ask follows it |
| TF-BOUND | The member's tests, and an instrument over the real tee and the member's binary | A row past 61,440 bytes lands; a copy absent from a frame past 196,608 bytes lands null, or the tee and the member part on which frame that is; a row past `RULE_TABLES_BOUND` lands, or the sum is not restored at open; a refusal stops the landing |
| TF-RAM | The declared tables' rebuild instrument, in the act that lands it | A rebuild from a record with no loss lands other rule rows than the run did |
| TF-SCHEMA | The laying's tests | A changed rule lays under the old digest, or a save point of the old file loads |
| TF-WRITE | The parse's tests | A rule naming `state.write` is parsed |

## 11. Open questions for the operator

Nothing is left open. The operator answered this Spec's three questions on 2026-12-17: a
rule's row takes the mark `filter` (TF-ROW), rules sit beside named appends (TF-BESIDE),
and `state.filtered` names every landed row and every refusal (TF-RECORD).

## 12. Owning-document changes

Written in the same pull request as this Spec:

- `weaver-types-Spec` section 2.1: `SchemaFile`'s `rule` member, the rule's grammar and
  checks (TF-RULE), `TRACE_KINDS`, `SchemaFile::carried` and `StateElection`'s
  `carried`, and the bounds `SCHEMA_RULE_BOUND` and `RULE_MATCH_BOUND`; section 5, the
  parse's tests.
- `weaver-state-Spec` section 3, a rule proved at open and `RULE_TABLES_BOUND`; section
  4, the rules run at landing (TF-RUN, TF-ROW), carried pairs land as no field row, the
  holding, the gap, `through` and the `filtered` ask (TF-RECORD), and the order of trust
  with `filter`, which marks a query that reads a rule's table.
- `weaver-coordinator-state-contract` section 2: the `filtered` ask.
- `weaver-trace-PRD` section 3.1: the charter's table and count catch up to thirty-six.
- `weaver-trace-Spec` section 3: the `state.filtered` kind, the world's text in state
  through a rule, and `filter` as a row's mark that no record carries; section 5, its
  turn rule; section 11, `carried`, its bound and `elided` (TF-CARRY).
- `weaver-coordinator-Spec` section 4: when the coordinator loop asks, what it records, and
  the tee's loss. Section 6.1: the enter's judgment of each rule's kind.
- `weaver-admin-Spec` section 4: the inventory resolves `carried`, and Install state
  refuses a rule's table.
- `state-management-spec-15` VB-ORIGIN: the mark `filter` in the lineage rule, its place
  in the order of trust, and the `translate_returns` switch an answer marked `filter`
  follows.
- The state-management README lists this Spec.
