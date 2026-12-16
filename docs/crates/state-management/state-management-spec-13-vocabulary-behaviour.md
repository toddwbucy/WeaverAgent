# State management Spec 13 - The vocabulary table and the behaviour tables

**Status:** DRAFT, for review. It authorizes no code until it merges.

**Version:** 0.1 **Date filed:** 2026-12-16 **Document ID:** state-management-spec-13
**Parent:** state-management-primitives-PRD

## 0. What this document is

**VB-0.** This Spec defines the agent's vocabulary table and its behaviour tables. They
let the agent run its own internal processes from the model's stated intent, with no
tokens spent on those processes and no SQL written by the model. It is the first of
three steps the operator approved on 2026-12-15:

1. This Spec defines the tables and their columns, including what an action saves.
2. WeaverTrain measures how reliably the STE adapter collapses paraphrases onto one
   verb and noun pair.
3. The loop is built on these tables and measured end to end.

**The operator's words it rests on**, all of 2026-12-15:

- "What we care about is that when the model outputs, it outputs its intent for the
  next action as an STE verb noun pair so that we can programmatically create that
  output reliably", and "the whole goal of doing that is to stabilize the vocabulary
  around a set of words that we can actually program against."
- "We're not forcing all its reasoning to be in English, in like STE, just its output."
- "We're not going to have it creating SQL queries to do this. We're going to be setting
  up action verbs that will trigger pre-written scripts that automatically execute on
  the model's output."
- "saving its own memory is something that happens automatically, and our model should
  not have to spend tokens working on internal processes".
- "we do not write to the drive while the agent is operating. Everything operates out of
  RAM."

**The operator's rulings of 2026-12-14 that it carries**, each cited where it applies:

- side effects are set per row, from any source, with no default;
- the harness sets the origin on every state row;
- the recursion budget is 3 hops, strict;
- the fourth table is named `supervisory`;
- a person approves each script before it enters the tool registry;
- input is translated to STE before it is classified (reversed to yes at 19:31 UTC);
- one classifier serves both sides, told which side it reads, and it is a plain lookup;
- risky words are a tripwire;
- a gate-input trigger with side effects needs a matching supervisory row.

**What it replaces, for now.** Spec 02's classifier is a model-based span binder: a
separate SPU duty under `weaver-harness-spu-ste100-contract`, elected by the
declaration's `state-management.ste100`. This Spec replaces it with the plain lookup of
section 5, on the operator's word of 2026-12-14 at about 19:45 UTC that the classifier
adapter "can be out for now ... for now, we're going to rely on STE and some static
rules". A classification adapter may return later, in its own Spec. Spec 02's scheme
stands, and section 2 maps it into the vocabulary table. The election, the checker and
their code stand as they are until the code act of step 3 retires them (section 11).

**Applicability.** The code act of step 3 builds what this Spec defines. That act says
whether it lands before the foundation cutover (FOUNDATION-TRANSITION) or at it. Until it
lands, no serving path reads these tables.

**The number.** Spec 09 reserves Specs 10, 11 and 12 for its deferred seams, so this
Spec is 13.

**Three items are open.** Each is marked OPEN where it applies:

- **OPEN-1** (section 9), the operator's to rule: whether an action's save may land in a
  declared table.
- **OPEN-2** (section 5), the operator's to rule: whether a reply carries one pair or
  several.
- **OPEN-3** (section 6): the path by which a person releases or refuses a held turn.

## 1. The design in one view

A turn's text is read at three places, the three sides:

- **Gate input:** the world's or the operator's text, as it enters at the gate.
- **Model output:** the model's stated intent.
- **State output:** the text state hands into the next decode.

On each side the STE adapter, at scale 1, puts the text into STE, and the lookup finds
its verb and noun. The model's reasoning pass is not put into STE. It runs short, in the
plain context, and only its intent goes through the adapter.

For the pair on that side, the behaviour row is in force. On the gate-input side, the
risky-words tripwire runs between the adapter and the lookup, reading both the raw
English and its STE. The row names a pre-written action. The harness runs it with no
loop ask and no model tokens, after the decode that produced the side's STE:

- A gate-input hop runs after the adapter's decode of the input, and before the model's
  answer decode. A held turn gets no answer decode until a person releases it.
- A model-output hop runs after the model's decode.
- A state-output hop runs before the decode that receives the state's text. The action
may save into state. A supervisory row may name the row that runs next on the action's
output, which is the next hop.

```text
side text --STE adapter, scale 1--> STE
   gate input only: raw English + STE --tripwire--> held for a person, or on
   --lookup--> verb + noun kind
   --> behaviour row for (side, verb, noun kind), governed by its supervisory row
   --> action: named query | save | approved script (past the gate)
   --> saves through state.write, with the origin set by the harness
   --> next: the supervisory row named, if any (one more hop, at most 3)
```

**VB-HOP. A hop's states.** One match is one hop. A chain starts at a match on any side,
and each `next` a supervisory row names is one more hop.

| State | Entered when | Leaves to | What holds |
| --- | --- | --- | --- |
| Rephrase | The adapter cannot put a gate-input text into STE | Ended | The agent asks the person to rephrase, and the turn goes on the trace (section 5) |
| Held | The tripwire holds a gate-input turn | Matched on the person's release (the lookup then runs), Ended on the refusal | Nothing runs and nothing is saved while held |
| Matched | The lookup runs on a side's STE | Selected when a row is in force for the pair it found, else Ended | The pair is in the vocabulary |
| Selected | A behaviour row is in force for the pair on the side (section 4) | Acted or Failed | One row is in force per side and pair |
| Acted | The action ends inside its bound | Matched on the `next` row's side, on the action's output, or Ended | A save is an append through `state.write`, never a change or a delete |
| Failed | A script passes its `timeout_ms`, a script's bytes do not match its `sha256`, a statement passes its bound, a save is refused, an action no longer resolves, or the adapter cannot put a model-output or state-output text into STE | Ended | Nothing more of the chain runs, and the turn goes on |
| Ended | No row is in force, no `next`, the budget is spent, or Failed | (none) | A chain is at most 3 hops |

- **The trace records every entry into Rephrase, Held, Failed and Ended**, naming the
  pair, the side and the cause. `weaver-trace-Spec` section 3 gains the kind in the code
  act (section 11).
- **A pair that matches no row runs nothing.** The turn goes on as a plain turn.
- **A `next` hop is a new match.** The action's output is put through the adapter, and
  the lookup runs on that STE, on the `next` row's side. Where the pair it finds is not
  the `next` row's pair, the chain ends. A `next` never names a gate-input row (section
  4), so gate input is only the gate's text, and it always meets the tripwire.
- **A chain that would take a fourth hop ends at the third.**
- **Several Rephrase turns in a row flag a person**, on the operator's ruling of
  2026-12-14 at 19:39 UTC. How many, the code act states.
- **An outcome is not a component failure.** The adapter answering with text that is not
  STE, and the lookup finding no pair, are outcomes of the states above. A failure of the
  components themselves stays an agent failure that halts loudly, under the PRD's FLOW-4:
  the adapter's SPU faulting, or the lookup unable to read its tables.

## 2. The vocabulary table

**VB-VOCAB.** `vocabulary` holds the words a trigger can match. It is one of the fixed
tables of section 8. Its key is `word` and `part` together, so one word may be both a
verb and a noun kind.

| Column | Type | Holds |
| --- | --- | --- |
| `word` | text, key | The STE100 word, a noun kind's name, or a technical name |
| `part` | text, key | `verb`, `noun-kind` or `name` |
| `forms` | json | A verb's forms, or a noun kind's member nouns; `null` for a name |
| `sense` | text | One line: the sense in which the word is approved; `null` for a name |
| `kind` | text | For a `name`, the noun kind it is a noun of; `null` otherwise |
| `rule_id` | text | The STE100 rule that approves it; `null` for a noun kind |
| `disposition` | text | `approved_word` or `technical_use`; `null` for a noun kind |
| `scheme` | text | The digest of the scheme artifact the row came from; `null` for a noun kind |

**It is Spec 02's scheme, mapped field by field.** The scheme stays the authority. The
table is how the store holds it.

- Each `verbs` entry becomes a `verb` row: `key` goes to `word`, and `forms` and `sense`
  are kept as they are.
- Its `authority`, a RuleReference, goes to `rule_id` and `disposition`, spelled as the
  scheme spells them.
- Each `technical_names` entry becomes a `name` row: `text` goes to `word`, and its
  authority goes the same way. `kind` names the noun kind it is a noun of, which the
  scheme does not hold, so the seeding gives it.
- **Noun kinds** come from the seeding, since the scheme holds none. Examples are
  `fact`, `file`, `turn` and `tool`. A noun kind's `forms` lists its member nouns, the
  words the lookup matches to it. It has no rule, disposition or scheme of its own.
- `scheme` is the scheme's sha256. A seeding whose `verb` and `name` rows name more than
  one scheme digest is refused.

**The table grows as the scheme grows.** "No runtime ask extends this dictionary"
(Spec 02, SCHEME) stays true. A word the round-trip grader shows STE cannot say is added
to a new scheme version, a new artifact with a new digest, and the table is seeded again
from it (section 8).

**Nouns are kinds.** A noun the lookup finds is matched to its kind. It is either one of
a noun kind's `forms`, or a `name` row whose `kind` names that kind. The noun's own text
is the action's argument (section 3, `receives`). **The seeding checks that each noun
maps to exactly one kind** across every kind's `forms` and every `name` row, and that a
`name` row's `kind` names an existing `noun-kind` row. A seeding that fails either check
is refused.

## 3. The behaviour tables

**VB-BEHAVIOUR.** There are three behaviour tables, one per side, with one column set:
`gate_input`, `state_output` and `model_output`. Each row says what one pair does on its
side. **The key is `verb` and `noun_kind` together**, so a side holds at most one row per
pair.

| Column | Type | Holds |
| --- | --- | --- |
| `verb` | text, key | A `vocabulary` word whose `part` is `verb` |
| `noun_kind` | text, key | A `vocabulary` word whose `part` is `noun-kind` |
| `action_kind` | text | `named-query`, `save` or `script` |
| `action` | text | The named query of the laid schema, or the `tools` row it runs; `null` for `save` |
| `receives` | text | `none`, `noun`, `turn`, `sentences` or `file` |
| `window` | integer | For `sentences`: how many sentences on each side of the intent; else `null` |
| `saves` | text | `null`, or the key the output is saved under (section 9) |
| `side_effects` | json | A list drawn from `state-append`, `external-read` and `external-write`; `[]` for none |

- **`receives`** is what context the action gets:
  - `noun` is the matched noun's own text.
  - `turn` is the current turn.
  - `sentences` is the matched intent with `window` sentences on each side of it, from
    the plain context it came from.
  - `file` is a file the noun names, by reference.
- **`saves`** is where the output lands, and only as an append (section 9). For example,
  "I need to remember this for later" becomes one pair. Its row has `action_kind`
  `save`, `receives` `sentences` and `saves` a key, so the thing goes into state with
  the surrounding context.
- **`side_effects` is set on every row and has no default**, on the operator's ruling of
  2026-12-14. `[]` is a value the row states, not a default. Three checks run when the
  tables are saved (section 4):
  - a row with no `side_effects` is refused;
  - a row whose `saves` is not `null` must list `state-append`;
  - a `script` row must list every side effect its `tools` row lists.

  Three more checks tie the action to its kind:
  - a `save` row has a `saves` key and a `null` `action`;
  - no `saves` key is the name of a declared table of the laid schema or of a fixed
    table, since a keyed entry under a declared table's name is judged as that table
    (`weaver-state-Spec` section 4);
  - a `script` row's `action` names a `tools` row;
  - a `named-query` row's `action` names a query of the agent's laid schema.

  An action that stops resolving at run time is Failed (section 1).
- **Origin is not a column here.** The harness sets the origin on everything an action
  saves, on the ruling of 2026-12-14 ("world, model, operator"). It uses the trace's
  spellings (`weaver-trace-Spec-amendment` TRACE-ENVELOPE): `external` for a dialer's gate
  input, which the ruling calls world, `operator` for the operator's, and `model` for
  model output. For state output it is the origin of the state the text came from. On a
  `next` hop the text is the previous action's output: a script's output is `tool`, and
  a named query's answer carries the origin of the state it read, as state output does.
  The origin rides the `state.write` event's envelope (section 9).

## 4. The supervisory table

**VB-SUPERVISORY.** `supervisory` is the fourth table, named on the ruling of
2026-12-14. It combines the three sides. **The key is `side`, `verb` and `noun_kind`
together**, so at most one supervisory row governs a pair on a side.

| Column | Type | Holds |
| --- | --- | --- |
| `side` | text, key | `gate-input`, `state-output` or `model-output` |
| `verb` | text, key | A `vocabulary` verb |
| `noun_kind` | text, key | A `vocabulary` noun kind |
| `next` | json | `null`, or the key of the supervisory row that runs next on this row's output |
| `approved_by` | text | The person who approved the row |
| `approved_at` | text | When, as a UTC timestamp |

**What is in force.** For a pair on a side, the behaviour row of that side's table with
that pair is in force. If a supervisory row governs it, that row's `next` applies. A row
that no supervisory row governs runs alone and starts no next hop. A `next` hop runs the
named row on the action's output, and the lookup there must find that row's pair in the
output, or the chain ends.

**The save-time checks.** These run when the tables are saved, and a set that fails any
of them is refused whole:

- **Each supervisory row governs a row that exists:** the side's table holds a row with
  its pair.
- **No `next` names a gate-input row.** Gate input is only the gate's text.
- **Every supervisory and `tools` row carries its approval:** `approved_by` and
  `approved_at` are set. A row without them is refused.
- **The cycle check:** the `next` links, row to row, form no cycle. Each link names one
  row, so the graph is known when the tables are saved.
- **The gate-input side-effect check**, on the operator's ruling of 2026-12-14 at 19:39
  UTC: "any gate-input trigger with side effects must have a matching supervisory row,
  or it cannot be saved". A `gate_input` row whose `side_effects` is not `[]`, and that
  no supervisory row governs, is refused. So such a row never runs on a person's
  approval of the script alone. It runs only where a supervisory row with a person's
  `approved_by` governs it.
- **The `side_effects` checks** of section 3.

**The budget bounds a chain at run time as well** (section 7), so a chain is bounded
even where a check is wrong.

## 5. The lookup

**VB-LOOKUP. One classifier, told which side it reads, a plain lookup**, on the rulings
of 2026-12-14. STE allows only its approved verbs and the domain vocabulary, so finding
the pair is a lookup and not a model's judgment:

1. Find the verb: a word of the STE text that is a `vocabulary` verb, in any of its
   `forms`.
2. Find the noun: the noun the verb acts on, matched to its noun kind (section 2).
3. Find the row: the behaviour row of the side's table for the pair (section 4).

**How each side's text reaches the lookup:**

- **Gate input** is put into STE by the adapter before the lookup, on the reversal of
  2026-12-14 at 19:31 UTC. The adapter is the STE LoRA adapter, at scale 1, not the base
  model with a prompt. The tripwire of section 6 reads the raw English first.
- **Model output** is the model's intent, put through the adapter to one pair.
- **State output** is the text state hands into the next decode, a recall or a query's
  answer, put through the adapter as model output is.

**A gate-input sentence the adapter cannot put into STE:** the agent asks the person to
rephrase, and the turn goes on the trace. This is the operator's ruling of 2026-12-14 at
19:39 UTC, and it is the Rephrase state of section 1. A model-output or state-output text
the adapter cannot put into STE has no person to ask: its chain is Failed, and the trace
records it.

**OPEN-2, the operator's to rule:** one pair or several per decode. This text assumes one
pair per pass. If several are allowed, each pair is one match and starts its own chain
under the same budget.

## 6. The risky-words tripwire

**VB-TRIPWIRE.** `risky_words` is "a tripwire, not a guard", on the operator's note of
2026-12-14. It runs in the harness on the gate-input side, after the adapter and before
the lookup. It reads the raw English the gate relayed, which is what the person wrote,
beside the STE the adapter made of it. It is the gate-input row that holds the turn which
the operator asked for.

| Column | Type | Holds |
| --- | --- | --- |
| `word` | text, key | An English word or phrase, for example `wipe` or `get rid of` |
| `risky_verb` | text, key | An STE verb the adapter turned it into, a `vocabulary` verb |
| `source` | text | The grader's A-to-B pair it came from |

- **It is filled from the grader's own A-to-B pairs:** the English words the adapter
  actually turned into each risky STE verb. One phrase may map to several verbs, one row
  each. It grows as the grader runs.
- **It holds the turn when the STE comes out much milder than its source.** Precisely:
  the raw English holds a `risky_words` word, and the turn's STE holds none of the
  `risky_verb` values that word's rows name. The turn is then held for a person (the
  Held state of section 1). Nothing on the turn runs until the person releases it.
- **OPEN-3: how a person releases or refuses a held turn.** No interface carries that
  answer today. The proposal is that the person answers in Weaver Web, and admin-con
  carries the answer to the agent through a verb of `weaver-admin-operator-contract`.
  That is a cross-process protocol, so its state table is written in that contract
  before any code. Until it is settled, the code act does not hold a turn for longer
  than its own bound.
- **It classifies nothing beyond holding a turn for a person.** A paraphrase the table
  does not hold slips past it, which is why it is a tripwire and not a guard.
  `weaver-harness-Spec` section 6 says the same.

## 7. The tools table and the settings

**VB-TOOLS.** `tools` is the registry of approved scripts. A script enters it only on a
person's approval in Weaver Web, on the operator's ruling of 2026-12-14.

| Column | Type | Holds |
| --- | --- | --- |
| `name` | text, key | The script's name, which a behaviour row's `action` names |
| `script` | text | Where the approved bytes stand (below) |
| `sha256` | text | The digest of the script's bytes as approved |
| `side_effects` | json | As in section 3, set on every row |
| `timeout_ms` | integer | The script's own time bound |
| `approved_by` | text | The person who approved it |
| `approved_at` | text | When, as a UTC timestamp |

**A script runs from the bytes that were checked.**

- **Admin lays the approved bytes** where the gate's account can read them and no account
  but root can write them. The territory is not that place: its passage is the state
  group's.
- **The process that runs the script digests the bytes it runs.** The gate opens the
  laid copy once, digests what it read, and hands those same bytes to its interpreter.
  No path is digested and then opened again by name. The code act chooses how the bytes
  reach the interpreter (on standard input, or on a descriptor left open across the
  exec), and states why.
- A script whose bytes do not digest to `sha256` does not run (the Failed state).
- **A script runs past the gate.** The gate is the agent's boundary, so a script is an
  external tool under the gate's confinement.

**Where the approval comes from.** It is Weaver Web's, carried by `approved_by` and
`approved_at` into the seeding. `install-state` records the approval as carried. It does
not prove that a person gave it: admin-con and a root shell are both the operator's
paths.

**The model writes no SQL to reach its own state.** SQL the model writes is task output
for something outside the agent, never a path into its own state.

**VB-SETTINGS.** `settings` holds the values the hop rule reads:

| Setting | Value | Holds |
| --- | --- | --- |
| `hop_budget` | 3 | The most hops one chain takes, strict, on the ruling of 2026-12-14 |
| `hop_time_ms` | 50 | The target for one hop's non-model time |

**The values are this Spec's, not the seeding's.** The seeding check refuses a
`settings` row with any other value. The ruling says agents ask for more, and an agent's
ask for a larger budget is the operator's ruling and a change to this Spec, never a
seeded row.

**VB-TIME. The 50 ms target is for the internal hop only.** It counts:

- the tripwire and the lookup;
- the reads of the behaviour row and the supervisory row;
- a named query, which is one prepared statement on an in-RAM table;
- a save, which is one `state.write` (section 9);
- the trace's share, which is a send on the recorder's bounded queue that waits only
  when the queue is full (`weaver-trace-Spec` section 6).

The adapter's decode is model time and is not counted. A script's own time is not
counted either: its `timeout_ms` bounds it. The `query` ask's existing bound,
`QUERY_TIME_BOUND` at 500 ms (`weaver-state-Spec` section 4), is not the hop's bound. The
code act sets a statement bound that keeps the hop inside 50 ms, and measures it.

## 8. Where the tables stand

**VB-FIXED. The tables are fixed store tables:** the same columns in every agent. They
are `vocabulary`, `gate_input`, `state_output`, `model_output`, `supervisory`,
`risky_words`, `tools` and `settings`. The harness reads their columns to run a hop, so
their shape cannot differ between agents. Their rows differ per agent.

- The store stands them beside `event` and `field`, as it stands its own tables. They
  are not in Weaver Web's laid schema, and a laid schema declares no table by these
  names.
- **Rows are laid per agent through admin's `install-state`** (the former `seed`),
  while the agent is unloaded. The checks of sections 3, 4 and 7 run there; that is
  "table save time". Admin keeps the laid rows as one root-owned file in the agent's
  territory, with its digest, as it keeps the laid schema.
- **Every load stands the tables from the laid file**, read at load like the schema. A
  running agent does not change them. A changed row is a new laying.
- **A save point holds none of these tables.** So a restore never brings back a row the
  operator removed by a later laying, a revoked script among them. A restore also never
  strands a save point when the vocabulary grows. A save point taken before this Spec
  needs no rule here, since none of these tables was ever in one.
- **The references between them are the store's own**, in these tables' definitions. The
  declared schema grammar takes references later, on the ruling of 2026-12-14 ("after
  Saturday"). This Spec does not need that change.

## 9. RAM, the drive, and what an action saves

**VB-RAM. Everything operates out of RAM.** The store holds these tables and everything
an action saves in memory. The drive is read at load and written by the dump at unload,
the save point, and by nothing else while the agent runs. "We have a single user doing
a single task with a single database."

**The trace is the one exception, for now**, on the operator's word of 2026-12-15 at
about 23:57 UTC. It is written to a file while the agent runs, on the state mount if no
other drive is there. Later it moves to a Unix socket handoff that Weaver Analysis picks
up.

**VB-SAVE. The agent's state is written only by the actions rows name.** Appends are
allowed and no table is dropped.

- **A save goes through the harness's `state.write` path**, the path a loop's `write`
  takes today (`weaver-harness-loop-contract` section 2.2, row 8). The trace records the
  event first, and the store then lands it in `event` and `field` under the row's
  `saves` key. So the store stays rebuildable from the record.
- The origin rides the event's envelope. The merged envelope (`weaver-trace-Spec`
  section 3) has no origin member. `weaver-trace-Spec-amendment` TRACE-ENVELOPE adds it
  at the foundation cutover. So the code act either lands at that cutover, or carries
  TRACE-ENVELOPE's origin member with it (section 11).
- A save adds an event. It never changes or removes one.
- **The named query's proof stays as it is** (`weaver-state-Spec` section 3). It is the
  backstop for reads: the authorizer allows no write, so no query changes state.

**OPEN-1, the operator's to rule: a save into a declared table.** `weaver-state-Spec`
section 3 records the operator's cut of 2026-12-11: "A loop's write never lands in a
declared table". A row that appended to a declared table of the agent's laid schema
would land there. If the operator allows it, two things follow:

- The append is proved at open as a named query is, with `SQLITE_INSERT` into that one
  table allowed and `SQLITE_UPDATE`, `SQLITE_DELETE`, every `DROP` and every other write
  denied. The authorizer scopes by table.
- The target table carries an `origin` column, which the harness sets.

Until the operator rules, `saves` names an `event` and `field` key only.

**A save point holds everything saved**, since a save is a store event, and none of the
fixed tables (section 8). A restore is a reload: the restored agent has the events its
save point held, and the tables of its current laying.

## 10. What is enforced, and by which instrument

The code act of step 3 buys each instrument below. Each is perturbation-verified before
that act claims it.

| Clause | Instrument | The perturbation it must catch |
| --- | --- | --- |
| VB-VOCAB | The seeding's tests | A row whose scheme digest differs from the rest is saved, a noun maps to two kinds, or a `name` names no kind |
| VB-LOOKUP | The lookup's tests over a seeded vocabulary | A verb found outside its `forms`, or a noun matched to no kind |
| VB-BEHAVIOUR | The seeding's tests | A row with no `side_effects`, a saving row without `state-append`, a script row listing less than its tool, or an action that does not match its kind, is saved |
| VB-SUPERVISORY | The save-time checks' tests | A cycle is saved, a supervisory row governs no row, a `next` names a gate-input row, a gate-input row with side effects and no supervisory row is saved, or a supervisory or `tools` row without its approval is saved |
| VB-HOP | The hop's tests | A fourth hop runs, a Failed action lets the chain go on, or a held turn runs before release |
| VB-SAVE | The save's tests | A save lands without its trace event first, changes an existing event, lands under a declared table's name, or carries the side's origin on a `next` hop |
| VB-TRIPWIRE | The tripwire's tests | A risky word whose STE verbs are all missing passes unheld, or the tripwire reads the STE alone |
| VB-TOOLS | The script runner's tests | Bytes swapped after the digest run, or a digest mismatch runs |
| VB-SETTINGS | The seeding's tests | A `hop_budget` other than 3 is seeded |
| VB-FIXED | The load's and the restore's tests | A load stands tables other than the laid file's, or a save point carries a fixed table |
| VB-TIME | A measurement of the internal hop | None: a measured figure, reported |

## 11. Owning-document changes

**Written in the same pull request as this Spec:**

- `weaver-harness-Spec` section 6: its line "no safety classification exists here or is
  coming" now names the tripwire, and says it classifies nothing beyond holding a turn.
- Spec 02 section 0 and `weaver-harness-spu-ste100-contract` section 0: each says this
  Spec replaces the model-based binder for now, that the scheme stands, and that the
  election stands until the code act.
- The state-management README lists this Spec.

**Carried by the code act of step 3, which names each in its body:**

- `weaver-state-Spec` sections 3 and 4: the fixed tables.
- `weaver-admin-Spec` section 4: `install-state` lays the tables' rows as a file with
  its digest and runs the save-time checks; it also lays the approved scripts' bytes
  within the gate's reach.
- `state-management-primitives-PRD` CLASS-4 and GATE-1: the classifier they tie to the
  `state-management.ste100` binding becomes the lookup over the laid vocabulary. FLOW-4
  stands, as section 1 reads it.
- `weaver-admin-Spec` and `weaver-types-Spec`: the `state-management.ste100` election
  retired, and admin's serving plan with it.
- `weaver-spu-Spec`: the `weaver-spu-ste100` checker bin retired.
- **Every clause gated on that election**, which the code act names and answers. These
  include `Loops/ste-conversion-loop.md` 2.04 (admin refuses tools without the election),
  the mark coordinator and HARNESS-LEDGER in `weaver-harness-Spec-amendment`, and the
  binding's rows in `weaver-state-Spec-amendment` and `weaver-trace-Spec-amendment`.
  Also Spec 06 RELOAD-CLASSIFY, which needs the STE100 process standing and refuses
  `classifier_not_admitted` without it, with its state table rows, and Spec 07 SCOPE,
  which reads Spec 02's classifier. The proposal is that the lookup over the laid
  vocabulary stands where the election and its classifier stood.
- `weaver-harness-Spec` section 6: the harness runs a hop after a decode, and the
  tripwire runs there.
- `weaver-gate-Spec`: the script runner, past the gate.
- `weaver-admin-operator-contract`: the held turn's release, once OPEN-3 is settled.
- `weaver-trace-Spec` section 3: the kind a hop records, and TRACE-ENVELOPE's origin
  member if the act lands before the cutover.
