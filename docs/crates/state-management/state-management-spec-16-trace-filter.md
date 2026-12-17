# State management Spec 16 - The operator's trace filter

**Status:** DRAFT, for review. It authorizes no code until it merges.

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
- A named append fills a declared table only when an action fires it. The member lands
  it and holds its outcome for the `append` ask (`weaver-state-Spec` section 4,
  `state-management-spec-15` VB-APPEND). The behaviour rows and the lookup that fire it
  belong to act S15-C, and no harness site authors a `state.append` before then.
- The store's own `turn` table is the one fixed projection of an event into a table
  (`weaver-state-Spec` section 3).

So no general mapping from the trace's members into the operator's declared tables
exists. This Spec specifies one.

## 1. The design in one view

1. The operator writes `[[rule]]` sections in the agent's `schema.toml` (TF-RULE). Admin
   lays them with the file, so a changed rule is a new agent (TF-SCHEMA).
2. At each load admin widens the tee's election by every rule's kind and paths, so the
   tee carries what the rules read (TF-CARRY).
3. The recorder accepts and sequences each line, feeds it to the tee and enqueues it to
   the record's sink, as it does today.
4. The member lands the line's event row, then runs every rule whose kind and conditions
   match it. Each rule's row lands, or is refused alone (TF-RUN).
5. Each row names the event it came from, by run and sequence (TF-ROW).
6. After each turn, and once in a leave, the harness asks the member for the rules'
   outcomes and authors one `state.filtered` record naming them (TF-RECORD).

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
- **`kind`** names one kind of the trace's vocabulary (`weaver-trace-Spec` section 3).
  The floor links no trace crate, so the parse judges the spelling against the refused
  kinds below, `BadValue` naming `rule.<n>.kind`, and the harness judges the vocabulary
  when it judges the laid schema at the enter, refusing the enter before `load` where a
  rule names no kind of it (`weaver-harness-Spec` section 6.1). So a misspelled kind
  never stands a rule that silently matches nothing. It names none of these:
  - `save_point` and `admin.act`, which the tee never carries;
  - `state.write`, `state.append`, `state.clear` and `state.filtered`, which are
    themselves state's records (TF-WRITE).
- **`match`** lists 0 to 8 conditions (`RULE_MATCH_BOUND`), and the rule matches an
  event only where every condition holds. A condition is a `path` and an `equals`.
  - The path names a member of the event's payload, in the election's path grammar
    (`weaver-types-Spec` section 2). A path absent from the event fails its condition.
  - `equals` is a TOML string, integer or boolean. It holds where the member is a JSON
    value of the same type and equal value. A string never equals a number, and a member
    that is an object or an array equals nothing.
  - An empty `match` matches every event of the kind.
- **`table`** names a declared table of the file, else `BadValue` naming
  `rule.<n>.table`. It names none of the nine tables (`state-management-spec-15` section
  8), and no table a named append names, else the same refusal. So a table takes rows
  from rules or from appends, never from both (TF-BESIDE).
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

**TF-CARRY. Admin widens the election by the rules.** At each inventory, admin resolves
the tee's election from the laid file as today and adds each rule's kind, with every
payload path its conditions and copies name, to `keys`. An entry the file already holds
for that kind gains the paths, and a kind it does not hold gains an entry
(`weaver-admin-Spec` section 4). The envelope's members cross with every carried kind
already. **The widened election's rendering stays inside `SCHEMA_ELECTION_BOUND`**,
judged at the parse on the widened form, else `BadValue` naming `rule`. The paths it
adds land as the member's field rows too, as every elected path does.

**TF-RUN. The member runs the rules as it lands each line**:

1. It lands the event row and its field rows, as today.
2. It runs, in the file's order, every rule whose `kind` is the line's kind and whose
   `match` holds on the line's pairs.
3. For each, it binds every copied column from the pairs and the three filled columns
   (TF-ROW), and inserts the row inside a nested save point of the landing's
   transaction.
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

A copied member absent from the line is `NULL`. A required column left `NULL` that way
refuses the row, `missing-member`.

**The trace line is never at a rule's mercy.** The recorder accepts and sequences the
line, feeds the tee, and enqueues the line to the record's sink whatever the feed did
(`weaver-trace-Spec` sections 5 and 11). The tee never blocks the turn path
(`weaver-trace-Spec` section 11), the rules run in another process after the feed, and a
dead member costs the distillate and never the turn (`weaver-harness-state-contract`
section 5). So no rule can lose, change or delay a trace line, and no turn waits on a
rule. The one wait is TF-RECORD's ask, between turns.

**A rule runs once per line, in landing order.** The member lands lines in the order the
tee sent them, which is the record's order, so rows land in sequence order and the
declared tables' rebuild, when it lands, lands the same rows (TF-RAM).

## 4. The row and its event

**TF-ROW. Each row names the event it came from.** The member fills three columns no
rule copies:

- `event_run`: the event's run, from the envelope;
- `event_sequence`: the event's sequence, the decimal string the record carries;
- `origin`: `external`.

The run and the sequence name one record of the agent's trace, so a reader joins a row
to its event, and the agent page marks the event caught and shows the row.

**A rule's row is marked `external`, the least trusted mark**
(`state-management-spec-15` VB-ORIGIN). A rule copies the record's text, and the member
does not judge which process produced it: a `message.user` holds the world's words, and
a `model.output` holds the model's. A named query that reads a rule's table selects its
`origin` column, as one reading an append's table does, and its answer is marked
`external` (`weaver-state-Spec` section 4). Whether a finer mark per kind is wanted is
the operator's question (section 11, question 2).

## 5. What records a rule's write

**TF-RECORD. The member holds each rule's outcome, and the harness records them.**

**The member's holding.** For each rule that matched a line, it holds one outcome, in
landing order:

- `{"sequence":S,"rule":N,"row":K}` where the row landed, `K` the key the store
  assigned;
- `{"sequence":S,"rule":N,"refused":R}` where it did not. `R` is `type-mismatch`,
  `missing-member`, `row-too-large` (TF-BOUND) or `landing-refused`, where the table
  refused the row for a constraint.

It holds at most `FILTER_OUTCOME_BOUND`, 1024 outcomes. Past that it counts the outcomes
it does not hold, landed and refused apart. A store that fails under a landing records
no outcome for it, and the member's existing fault stands for the store
(`weaver-state-Spec` section 4).

**The `filtered` ask** is `{"ask":"filtered","run":R}`. The member answers
`{"answer":{"filtered":{"landed":[...],"refused":[...],"more_landed":L,"more_refused":F}}}`
with every outcome it holds for that run, and then drops them. It answers against the
holdings the stream carried before the ask, at once, and never parks. So it holds every
line the harness recorded before it asked. The answer is one line within the state
seam's answer bound of 1 MiB: 1024 outcomes take far less.

**The `state.filtered` record.** The harness asks after each serving turn, once the
turn's last record is authored and its close sent to the dialer, and before the serve
loop takes the next frame. It asks once more in a leave, before the leave's `snapshot`
ask, so turnless lines are covered too. Where the answer holds any outcome or any count,
the harness authors one `state.filtered` record carrying it (`weaver-trace-Spec` section
3). It is turnless, since it follows the turn's close and a record inside a closed
turn's bracket would break it, and each entry names its event by sequence. An empty
answer authors nothing.

**A missed answer is recorded.** The harness awaits the answer inside two seconds, as it
awaits `query` and `append`. Where none comes, or the state seam is dead
(`weaver-harness-state-contract` section 5), it authors `state.filtered` with
`{"unanswered":true}`. The member keeps what it held, so the next answer carries it.

The harness's side of one ask:

| State | Entered when | Leaves to | What holds |
| --- | --- | --- | --- |
| Idle | A turn opens, or the last ask was read | Asked, after a turn's close or in a leave | No ask is outstanding |
| Asked | The ask is on the channel, behind every distillate of the turn | Read, or Missed at two seconds or a dead peer | The member answers against the lines carried before the ask |
| Read | The answer arrives | Idle, after authoring `state.filtered` where it holds anything | Each outcome is recorded once, since the member drops what it answered |
| Missed | No answer in two seconds, or the seam dead | Idle, after authoring `state.filtered` `unanswered` | The member's outcomes stay held for the next ask, so none is lost while the member stands |

**The invariants.**

- A rule's row never lands without its event row, which lands in the same transaction.
- No rule runs on a line the recorder did not accept, since the tee carries accepted
  lines alone.
- Each outcome is recorded at most once.
- Every record a `state.filtered` names precedes it in the record.

## 6. Bounds, failure and RAM

**TF-BOUND.**

| Bound | Value | Past it |
| --- | --- | --- |
| Rules a file | 32, `SCHEMA_RULE_BOUND` | `BadValue` naming `rule` at the parse |
| Conditions a rule | 8, `RULE_MATCH_BOUND` | `BadValue` naming `rule.<n>.match` |
| Copies a rule | the table's columns, at most 32 | `BadValue` naming `rule.<n>.copy` |
| The widened election | `SCHEMA_ELECTION_BOUND`, 8192 bytes rendered | `BadValue` naming `rule` |
| One row's copied values | 61,440 bytes, the sum of each value's JSON spelling as carried, `STATE_WRITE_VALUE_BOUND` | the row refused, `row-too-large` |
| Outcomes held | 1024, `FILTER_OUTCOME_BOUND` | counted, not held |

**A failing rule.** A rule's refusal costs that rule's row and nothing else. It never
refuses the line, the event row, another rule's row, the turn or the trace line. A
refusal is recorded by TF-RECORD and is no fault. A store that fails is the member's
existing fault, as it is for any landing.

**TF-RAM. The rows are in RAM only while the agent runs.** A rule's table is a declared
table of the in-memory store (`weaver-state-Spec` section 3). A save point holds it, and
a restore loads it, as for every declared table. Rows landed since the last save point
are lost on an unclean stop, as an append's are. A rule is a function of the record's
lines and the laid schema, so when the declared tables' rebuild from the record lands
(`weaver-state-Spec` section 3, a later act's), it stands a rule's rows by running the
rules over the record's lines in order, and lands the same rows. Until then the rebuild
stands no declared table, a rule's included.

## 7. The schema is the agent

**TF-SCHEMA.** The rules are part of the laid schema, so they are judged with it, laid
with it and digested with it, on the operator's ruling of 2026-12-11 that the tee's
filter is part of the schema and a changed schema makes a new agent. A changed rule
changes the file's sha256, so the declaration's `[state-schema]` digest no longer
matches, and a save point taken under the old file refuses `schema-mismatch`
(`weaver-state-Spec` section 4). The agent cannot change its own rules: no ask, no loop
and no action writes the schema.

## 8. Beside named appends and behaviour rows

**TF-BESIDE. Proposed: rules sit beside named appends and behaviour rows, and replace
neither.** The reasons:

1. **Different triggers.** A behaviour row fires on the model's stated intent, a verb
   and noun pair the lookup matches (`state-management-spec-15` section 5). A rule fires
   on what happened, on every line of its kind, whatever the model said.
2. **Different inputs.** An append binds what the harness computes for an action: the
   received text, the noun, the turn, the time and the origin. A rule copies the
   record's members verbatim.
3. **Different provenance.** An append's row carries the origin the harness computed
   (VB-ORIGIN). A rule's row carries its event's run and sequence and the mark
   `external`. One table takes rows from one of the two, so its rows' provenance is
   uniform and a query reading it knows which.
4. **Different owners of the moment.** An append is the agent's act inside a turn, with
   chains, budgets and a Failed outcome the match acts on (VB-MATCH). A rule is the
   operator's standing projection, and its outcome changes no turn.

A behaviour row cannot name a rule, and a rule cannot fire an action. The store's own
`turn` table stays as it is. It could later be stated as a rule, but that is not this
Spec's change.

## 9. The loop's keyed write

**TF-WRITE. The filter stands whether or not the loop keeps its keyed `write` ask**,
which is open with the operator (section 11, question 1). A rule never names
`state.write`, so under the cut of 2026-12-11 a loop's write still never lands in a
declared table (`weaver-state-Spec` section 4), whatever rules the operator lays. If the
ask retires, no rule changes. The other state kinds are refused for the same reason: a
`state.append` and a `state.clear` are already state's records, and a rule on
`state.filtered` would record its own outcomes.

## 10. What is enforced, and by which instrument

The code act buys each instrument below. Each is perturbation-verified before that act
claims it.

| Clause | Instrument | The perturbation it must catch |
| --- | --- | --- |
| TF-RULE | The parse's and the enter's tests | A rule naming a refused kind, or a kind outside the trace's vocabulary at the enter, a table of the nine or an append's table, a copy naming the key, `event_run`, `event_sequence` or `origin`, a required column left uncopied, a ninth condition or a thirty-third rule, is parsed |
| TF-CARRY | Admin's inventory tests | A rule's path is missing from the resolved election, or a widened election past 8192 bytes is laid |
| TF-RUN | The member's landing tests | A rule runs on a line of another kind or one its conditions reject; a refused row takes the event row or another rule's row with it; rows land out of sequence order; a string is taken for an integer column other than as decimal digits |
| TF-ROW | The member's landing tests | A row lands without `event_run`, `event_sequence` or the mark `external` |
| TF-RECORD | The harness's and the member's tests | An outcome is answered twice or dropped unanswered; an ask is answered before a distillate carried ahead of it; a turn's outcomes are not recorded before the next frame is served; a missed answer authors nothing |
| TF-BOUND | The member's tests | A row past 61,440 bytes lands; the 1025th outcome is held; a refusal stops the landing |
| TF-RAM | The declared tables' rebuild instrument, in the act that lands it | A rebuild from the record lands other rule rows than the run did |
| TF-SCHEMA | The laying's tests | A changed rule lays under the old digest, or a save point of the old file loads |
| TF-WRITE | The parse's tests | A rule naming `state.write` is parsed |

## 11. Open questions for the operator

1. Does the loop keep its keyed `write` ask? The filter stands either way (TF-WRITE).
2. Is every rule row marked `external`, or should a rule's row take a finer mark by its
   kind, such as `model` for a `model.output` and `runtime` for a `turn.started`?
3. Should rules sit beside named appends and behaviour rows, as TF-BESIDE proposes, or
   replace named appends?
4. Should `state.filtered` record every row that landed, or only the refusals? Every
   landing makes the agent page's marks possible from the trace alone, at one record per
   turn.

## 12. Owning-document changes

Written in the same pull request as this Spec:

- `weaver-types-Spec` section 2.1: `SchemaFile`'s `rule` member and the rule's grammar
  and checks (TF-RULE), with the bounds `SCHEMA_RULE_BOUND` and `RULE_MATCH_BOUND`.
- `weaver-state-Spec` section 4: the rules run at landing (TF-RUN, TF-ROW), the holding
  and the `filtered` ask (TF-RECORD).
- `weaver-harness-state-contract` section 2: the `filtered` ask and its state table.
- `weaver-trace-PRD` section 3.1: the charter's table and count catch up to thirty-six.
- `weaver-trace-Spec` section 3: the `state.filtered` kind. Section 11: the election
  admin widens by the rules (TF-CARRY).
- `weaver-harness-Spec` section 4: when the harness asks and authors `state.filtered`.
  Section 6.1: the enter's judgment of each rule's kind.
- `weaver-admin-Spec` section 4: the inventory widens the election by the rules.
- The state-management README lists this Spec.
