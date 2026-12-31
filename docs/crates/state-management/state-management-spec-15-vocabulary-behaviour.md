# State management Spec 15 - The vocabulary table and the behaviour tables

**Status:** MERGED.

**Landing PR:** #838

**Version:** 0.1 **Date filed:** 2026-12-16 **Document ID:** state-management-spec-15
**Parent:** state-management-primitives-PRD

## 0. What this document is

**VB-0.** This Spec defines the agent's vocabulary table and its behaviour tables. They
let the agent run its own internal processes from the model's stated intent, with no
tokens spent on those processes and no SQL written by the model. In the operator's words
of 2026-12-14: "Imagine how much easier this is going to be if all we got to do is manage
a database for our agent." It is the first of three steps the operator approved on
2026-12-15:

1. This Spec defines the tables and their columns, including what an action saves.
2. WeaverTrain measures how reliably the STE adapter collapses paraphrases onto one
   verb and noun pair.
3. The loop is built on these tables and measured end to end.

**What belongs in these tables, and why,** is in `operational-ontology.md`.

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
- the recursion budget is strict by default (3 hops), and an agent asks for more in its
  settings;
- the fourth table is named `supervisory`, and holds "conditions from two or three
  source tables, then an action";
- a person approves each script before it enters the tool registry;
- input is translated to STE before it is classified (reversed to yes at 19:31 UTC),
  the default loop's order since the rulings of 2026-12-16 (VB-LOOP);
- one classifier serves both sides, told which side it reads, and it is a plain lookup;
- risky words are a tripwire;
- a gate-input trigger with side effects needs a matching supervisory row.

Where the operator's words of 2026-12-14 and 2026-12-15 differ, this Spec follows the
later words. On 2026-12-14 the model was to work entirely in STE; on 2026-12-15 only its
output is.

**What it replaces, for now.** Spec 02's classifier is a model-based span binder: a
separate SPU duty under `weaver-coordinator-spu-ste100-contract`, elected by the
declaration's `state-management.ste100`. This Spec replaces it with the plain lookup of
section 5, on the operator's word of 2026-12-14 at about 19:45 UTC that the classifier
adapter "can be out for now ... for now, we're going to rely on STE and some static
rules". A classification adapter may return later, in its own Spec. Spec 02's scheme
stands, and section 2 maps it into the vocabulary table. The election, the checker and
their code stand as they are until the code act of step 3 retires them (section 11).

**What it leaves to later Specs.** The design of 2026-12-14 also names a prompts table
(named context for a kind of task) and a results history (every run's outputs and
verdicts). Neither is defined here.

**Applicability.** The code act of step 3 builds what this Spec defines. That act says
whether it lands before the foundation cutover (FOUNDATION-TRANSITION) or at it. Until it
lands, no serving path reads these tables.

**The number.** Spec 09 reserves Specs 10 to 14 for its deferred seams, so this Spec is
15.

**All ten items are ruled.** OPEN-9 and OPEN-10 were raised by the ruling of OPEN-4.

- **OPEN-1** (section 9), ruled on 2026-12-16 at 01:06 UTC: an action row may append to
  the agent's own declared tables through a pre-written action (VB-APPEND).
- **OPEN-2** (section 5), ruled on 2026-12-16 at about 01:15 UTC: a pass may yield
  several pairs, and they run as a first-in, first-out queue (VB-QUEUE).
- **OPEN-3** (section 6), ruled on 2026-12-16 at 02:54 UTC: a person releases or refuses
  a held turn by buttons in Weaver Web, through a verb of
  `weaver-admin-operator-contract` (section 8.17), and a hold that nobody answers is
  Refused at `hold_ms`.
- **OPEN-4** (section 8), ruled on 2026-12-16 at 02:55 UTC: these tables are ordinary
  tables in the agent's state, in every dump and save point (VB-TABLES).
- **OPEN-5** (section 5), ruled on 2026-12-16 at 02:55 UTC: saved reasoning text stays
  English.
- **OPEN-6** (section 4), ruled on 2026-12-16 at 02:56 UTC: a gate-input row with side
  effects acts at once, in the lookup that matched it, and the ruling of 2026-12-14 at
  19:39 UTC is a check when the tables are saved.
- **OPEN-7** (section 1), ruled on 2026-12-16 at 02:56 UTC: an answer that comes after
  the prompt is built goes into the next turn's prompt.
- **OPEN-8** (section 9), ruled on 2026-12-16 at 02:57 UTC: a script may read and write
  files in the agent's own folder, past the gate, while the agent runs.
- **OPEN-9** (section 8), ruled on 2026-12-16 at 03:48 UTC: a restore brings its
  tables back as they were, not checked against current approvals, and the load
  checks its rows and digests.
- **OPEN-10** (section 8), ruled on 2026-12-16 at 03:49 UTC: admin's `install-tables`
  installs the tables of section 8 alone and keeps the rest of the state
  (`weaver-admin-operator-contract` section 8.18).

**The turn is a loop the operator declares per source**, on the operator's rulings of
2026-12-16 at 17:03, about 17:18 and 17:25 UTC (section 1, VB-LOOP and VB-ROUTE). The
nine stages of the first draft are the default loop, a worked example, and `routes` is
a ninth table.

## 1. The design in one view

A turn's text is read at three places, the three sides:

- **Gate input:** the world's or the operator's text, as the gate relays it, and as a
  loop puts it into STE.
- **Model output:** the intent of a model's decode, as a loop puts it into STE.
- **State output:** the text an action answers with.

**The STE adapter, at scale 1, serves two kinds of text and no others:** a text a loop
hands it in a `translate` ask (the gate's text, a decode's intent or answer, or any text
the loop holds), and an answer holding the world's text where the operator elected
`translate_returns`: an external tool's return, or a named query's answer marked
`external` (VB-TOOLS). **No answer is put into English.** The gate releases the reply as
the loop ends the turn with it, on the operator's words of 2026-12-16 that "clear
standardized output from our agent could be a feature". Other state output is never
sent through the adapter (section 5), so no internal process spends a model decode.

The lookup finds the verb and noun of a side's STE, and the behaviour row of that side's
table for the pair is in force. The row names a pre-written action, which the
coordinator loop runs with no loop ask and no model tokens. An action's answer is state
output, which the lookup reads again, against the state-output rows the action's row
names. That is a chain, and a chain is bounded (section 7). Once per turn, when the loop
ends it and before the gate releases anything, the supervisory table runs over what the
sides found.

**VB-LOOP. A turn is the loop its source is declared to**, on the operator's rulings of
2026-12-16. At about 17:18 UTC: "If we create the interface and the primitives to do
that, literally anything is possible. It could come in, go through an STE translation
and do a bunch of categorization, hit the state, and loop through the decoder 3 or 4
times before it finally outputs. That is all up to the operator to determine. Our job is
merely to give them an interface to make those connections between the primitives that
we have created." At about 17:25 UTC: "Input from the gate should ALWAYS be explicitly
declared for processing. Input comes in and is pointed at an existing set of actions,
those actions may or may not trigger other actions, but any input not labeled for
processing is rejected at the gate."

- **A loop is an operator's Python wire file**, laid by name with admin's
  `install-loop`, under `weaver-coordinator-loop-contract` (section 2.5, version 7). It
  composes the coordinator loop's primitives as asks, in any order and as often as its
  bounds allow: `translate`, `tripwire`, `hold`, `lookup` and `script` (this Spec's),
  and `decode`, `read`, `write`, `query`, `recall`, `flush` and `end` (the contract's).
  The decoder may run more than once in a turn.
- **What a loop composes is the operator's.** That covers whether and where a text is
  put into STE, which side a lookup reads, whether the tripwire runs and on what, and
  whether the answer is STE. In the operator's words of 2026-12-16: "Maybe it is
  STE and then classification. Maybe you want it classified first and a bunch of other
  stuff done first before you even get to STE. It really depends on the operator and
  how they set up that loop. We just want to be able to create the primitives that
  allow them to make those decisions."
- **What the coordinator loop holds, whatever a loop composes:**
  - **Every source is declared, and that is the safety**, on the operator's answer of
    about 17:25 UTC above: the gate admits only a source some route names (VB-ROUTE),
    and the source's turns run the loop the operator laid for it. No order of asks is
    fixed for every loop. The order of 2026-12-14 at 19:31 UTC, input put into STE
    before it is classified, is the default loop's (below), and the operator's words of
    2026-12-16 supersede it as a rule of every loop.
  - **A lookup matches STE pairs.** It reads the text its ask hands it for the verb and
    noun pairs of section 5, and a text that yields no pair finds NoMatch, which the
    trace records (VB-MATCH). A source that already speaks STE, such as another agent,
    needs no `translate` before its lookup.
  - **A `script` ask runs only an internal tool that lists no side effect**, by that
    ask's own contract: an action with a side effect runs only as a behaviour row's
    action, under the supervisory pass at the pass's end (section 4, and the operator's
    rule of 2026-12-14 at 19:39 UTC).
  - **The lineage rule** of VB-ORIGIN, with no exception for any step. On the operator's
    words of about 17:15 UTC, a loop is the operator's defined processing for its
    source, inside the agent: "It starts off, how does this prompt get processed by the
    agent, right? When it's receiving from this source. So all of that goes to intent".
  - **The bounds**: the loop's own decode cap, declared when it is laid; the per-turn
    budget of section 7, across every lookup of the turn; at most 64 asks and 10 seconds
    of the loop's own time in a pass; and the coordinator loop closing a turn its loop
    never ends (`weaver-coordinator-loop-contract` section 2.5). So every turn ends, and
    no laying has to prove that a loop does.
  - **The supervisory pass** runs once, when the loop ends the pass, and **a `stop`
    withholds the reply** (below).
  - **The trace**: each turn's source and loop, and every ask with its arguments and
    what it returned, in one shape for any composition (`weaver-trace-Spec` section 3).
- **Held:** a `tripwire` that fires, or a `hold`, holds the turn. Nothing runs and
  nothing is saved while it is held. The hold waits for a person's answer, given by a
  button in Weaver Web and carried by admin (section 6). On the person's release the ask
  returns and the loop goes on. On the person's refusal, when `hold_ms` passes with no
  answer, or when an unload, the operator's stop or a fault closes the turn, the turn is
  **Refused**: the pass halts, the gate releases nothing, and the trace names why. A
  hold never releases itself.
- **A `stop` action withholds the reply: stopping harmful output is the gate's.** The
  operator, 2026-12-16 at about 01:22 UTC: "it just has to stop the agent from emiting
  harmful output. that is a gate operation". A `stop` in any lookup or in the
  supervisory pass marks the turn Withheld. The loop and the queue go on, the lookup
  tells the loop (`withheld`), and at the pass's end the gate releases nothing and the
  trace names the row. A `stop` stops no queue.
- **No kind flags a person.** A text the adapter cannot put into STE returns
  `untranslated` to the loop, which chooses what follows, a reply asking the person to
  rephrase among the choices. On the operator's ruling of 2026-12-16, flagging a person
  belongs to the application that deploys the agent, which can count the
  `untranslated` records itself: "when we deploy an agent that would be through an
  application and that is where that would belong, not here at the management layer of
  the agent".
- **The agent runs one turn at a time**, across every loop. A new line waits at the gate
  until the turn before it ends, a held turn included.
- **A late answer goes into the next turn**, on the operator's ruling of 2026-12-16 at
  02:56 UTC (OPEN-7), which fits the intent being "for the next action". A lookup's
  answers return to the loop in the turn, and the loop may decode again on them. An
  answer the loop names in its `end`'s `carry`, and every answer of the supervisory
  pass, reach no decode of this turn. The coordinator loop carries them into the next
  pass's `carried`, in whatever loop the next turn's source runs. They count against the
  budget of the turn that produced them. The coordinator loop holds them in memory until
  then. An unload before then drops them, and the trace records the drop.
- **The answer out** is the loop's reply. A loop that wants it checked as STE composes
  that check from the asks.

**The default loop is the nine stages**, shipped in the loop library as
`ste-default.py` (`weaver-coordinator-loop-contract` section 8). It is a worked example: no
install lays it, and an operator lays it, changes it or writes another. Its stages, in
order:

| Stage | What it asks | What can end the turn here |
| --- | --- | --- |
| 1. In | The pass's `text`, the gate's line | (none) |
| 2. Translate in | `translate` on the text | Untranslated: it ends with a reply asking the person to rephrase |
| 3. Tripwire | `tripwire` naming stage 2's ask, so it reads the text beside its STE (section 6) | Held, then Refused |
| 4. Gate-input lookup | `lookup` on `gate_input`, handed stage 2's STE | (none) |
| 5. Prompt | The decode's delta: the text, with the lookup's answers and the pass's `carried` | (none) |
| 6. Think | `decode`, then `translate` on the decode's intent; an intent the adapter cannot put into STE is Untranslated, and stage 7 finds nothing | (none) |
| 7. Model-output lookup | `lookup` on `model_output`, handed stage 6's STE | (none) |
| 8. End | `end` with stage 6's decode as its reply, carrying stage 7's answers | (none) |
| 9. Out | The coordinator loop runs the supervisory pass (section 4), and the gate releases the reply as the model wrote it, unless a `stop` withheld it | Withheld |

**VB-ROUTE. Every source at the gate is declared to one loop.** `routes` is the ninth
table of section 8, laid with the eight and held in every save point. Weaver Web writes
it, and a person approves each row.

| Column | Type | Holds |
| --- | --- | --- |
| `position` | integer, key | The rule's place, 0 or more on the planning seat's ruling of 2026-12-16, so it reads as the row places do: rules are read in ascending order, and the first match wins |
| `caller_kind` | text | `uid` or `group` |
| `caller` | integer | The uid, or the gid of the group |
| `loop` | text | The name of the laid loop this source's turns run |
| `approved_by` | text | The person who approved the row, 1 to 255 printable ASCII bytes |
| `approved_at` | text | When, as `YYYY-MM-DDTHH:MM:SSZ` (RFC 3339 in UTC, whole seconds) |

- **The match is on the source alone**: the frame's `dialer`, the peer uid the gate
  read from the kernel, and its `dialer_groups`, the peer's groups that the routes
  name, its primary gid among them (`weaver-coordinator-gate-contract` section 2). The gate
  admits on the same groups, so a peer it admits by a group always has that route. A
  `uid` row matches the dialer. A `group` row matches a dialer holding that gid among
  its groups. It never matches on the
  content or the meaning of a line, and the gate stays opaque and translates nothing.
- **The first match wins.** A dialer gets exactly one loop: the loop of the lowest
  `position` that matches it.
- **The gate's access rule is derived from the routes**, so a source with no route is
  refused at accept, before any byte is read, as any refused peer is. At load the
  coordinator loop reads `routes` with the other tables and hands the gate the rule:
  every `uid` row's uid and every `group` row's gid (`weaver-coordinator-gate-contract`
  section 2). The rule is derived at load, not written at the laying, so a restore that
  brings back older routes brings back their rule with them, and the two never differ.
  There is no default route and no fallback.
- **The checks on a `routes` row**, at the laying and at load, under the same rule as
  sections 2 to 7: two rows with one `position`, a `caller_kind` other than `uid` or
  `group`, a `caller` outside 0 to 4294967295, which no uid or gid holds, or a row
  without its approval in its one form (section 4), is refused. A row
  naming the agent's own uid, or a group the agent's uid holds, is refused, since the
  agent never dials its own door (`weaver-gate-world-contract` section 1). **At the
  laying, `loop` is judged for its form alone**, a name under the loop grammar
  `[a-z0-9-]{1,64}` other than `wires` (the laid loops' one grammar, `weaver-admin-Spec`
  section 4), else refused naming the row, on the planning seat's acceptance of
  2026-12-16: whether it names a laid loop is the load's. A row whose `loop` names no
  laid loop refuses the load, naming the row. A `routes` table with no row refuses a
  serving load, since its gate would admit no one. **At most 16 rows are `group`
  rows**, on the operator's ruling of 2026-12-17, at the laying and at load, the
  seventeenth refused naming that row: a frame's `dialer_groups` then holds at most 16
  gids, and the gate's line bound is the envelope's exact capacity with the member at
  its widest (`weaver-gate-Spec` section 4). `uid` rows are not counted.
- **One declared caller today.** Every Weaver Web turn arrives through gate-con's one
  uid, so every Weaver Web user gets the same loop. Routes per application need more
  than one caller per box, which is #70. This Spec names #70 as the dependency and does
  not change it.
- **Outbound routes per source are later.** A route picks the loop a turn runs, and the
  reply goes back by the path the line took.

**VB-MATCH. One match's states.** A match starts at a lookup, on a side's text. A chain is
a match and the matches its answers start.

| State | Entered when | Leaves to | What holds |
| --- | --- | --- | --- |
| Lookup | A side's text is ready: the text a `lookup` ask hands it (VB-LOOP), or an action's answer | The lookup finds every pair of the text, in text order (VB-QUEUE), and each pair is one match; a text with no pair is one match, NoMatch with no pair, at place 0. A pair's match is Selected when the side's table holds a row for it and, for an answer, its parent's `chains_to` names it; NoMatch otherwise. An external tool's answer (its `tools` row placed `external`) is looked up only as its STE, where the row translates returns, and is otherwise one match, NoMatch with no pair (VB-ORIGIN, rule 4). So is a named query's answer marked `external`, where its query translates returns. A tool's switch is keyed on its placement, never on its answer's mark. A named query's is keyed on its answer's mark, and an answer holding no outside text is looked up as it is, whatever the switch | The lookup reads the side's own table only; every pair it finds is recorded for the supervisory conditions |
| NoMatch | As above, or the text holds no pair, or a negation stands before the pair's verb (VB-NEGATION) | Ended | The pair, if any, is recorded for the supervisory conditions, unless it is negated |
| Selected | A row is in force for the pair | Stopped when running it would pass a per-turn bound or repeat an action (section 7); else Acting, at once, a gate-input row with side effects included (section 4) | One row per pair per side |
| Acting | The action starts | Acted when it ends inside its bound; Failed otherwise | (none) |
| Acted | The action ended | Lookup on its answer, on the `state_output` side, after the adapter's pass where its tool or its named query translates returns (VB-TOOLS); Ended when there is no answer | Every answer but the three below is looked up and its pairs recorded, even where `chains_to` is empty or the chain has reached `hop_budget`. A pair its parent's `chains_to` does not name is NoMatch. A named pair whose row would take the chain past `hop_budget` is Selected, and leaves to Stopped by Selected's bound check. Three answers are never looked up: a supervisory rule's (section 4), an external tool's that its row does not translate, and a named query's marked `external` that its query does not translate (VB-TOOLS) |
| Failed | A script passes its `timeout_ms`; a script's bytes do not digest to `sha256`; a statement passes its bound; a save is refused; an append is refused (`LandingRefused`), or its outcome is not answered (`append_unanswered`); a save's or an append's spelled values pass 61440 bytes (`value_bound`); the row receives `rest` and no word stands there (`nothing_received`); or the action no longer resolves | Ended | Nothing more of the chain runs, and the turn goes on. The trace record of a refused save or append stands, as for any refused landing |
| Stopped | A bound of section 7 would be passed | Ended | The soft stop: the trace names the bound |
| Ended | (as above) | (none) | (none) |

- **The trace records every entry into Held, Released, Refused, Withheld,
  Untranslated, NoMatch, Failed, Stopped and Ended**, naming the pair, the side, the row
  and the cause. Released is a held ask returning to its loop, on a person's release.
  `weaver-trace-Spec` section 3 names the records: one `turn.path` for each state of
  the turn's path, and one `match` at each match's end, whose `state` says whether it
  ended NoMatch, Failed, Stopped or Acted. A match's states before its end are not
  recorded apart.
- **A pair that matches no row runs nothing.** The turn goes on.
- **An outcome is not a component failure.** The adapter answering with text that is not
  STE, and the lookup finding no pair, are outcomes of the states above. A failure of
  the components themselves stays an agent failure that halts loudly, under the PRD's
  FLOW-4: the adapter's SPU faulting, or the lookup unable to read its tables.

## 2. The vocabulary table

**VB-VOCAB.** `vocabulary` holds the words a trigger can match. It is one of the eight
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
  scheme does not hold, so the laying gives it.
- **Noun kinds** come from the laying, since the scheme holds none. Examples are
  `fact`, `file`, `turn` and `tool`. A noun kind's `forms` lists its member nouns, the
  words the lookup matches to it. It has no rule, disposition or scheme of its own.
- `scheme` is the scheme's sha256. A laying whose `verb` and `name` rows name more than
  one scheme digest is refused.

**The table grows as the scheme grows.** "No runtime ask extends this dictionary"
(Spec 02, SCHEME) stays true. A word the round-trip grader shows STE cannot say is added
to a new scheme version, a new artifact with a new digest, and the table is laid again
from it (section 8).

**Nouns are kinds.** A noun the lookup finds is matched to its kind. It is either one of
a noun kind's `forms`, or a `name` row whose `kind` names that kind. The noun's own text
is the action's argument (section 3, `receives`). **The laying checks that each noun
maps to exactly one kind** across every kind's `forms` and every `name` row, and that a
`name` row's `kind` names an existing `noun-kind` row. A laying that fails either check
is refused. **A word may be both a verb form and a noun**, as `turn` is; the lookup
tells them apart by position (section 5).

## 3. The behaviour tables

**VB-BEHAVIOUR.** There are three behaviour tables, one per side, with one column set:
`gate_input`, `state_output` and `model_output`. Each row says what one pair does on its
side. **The key is `verb` and `noun_kind` together**, so a side holds at most one row per
pair.

| Column | Type | Holds |
| --- | --- | --- |
| `verb` | text, key | A `vocabulary` word whose `part` is `verb` |
| `noun_kind` | text, key | A `vocabulary` word whose `part` is `noun-kind` |
| `action_kind` | text | `named-query`, `save`, `append`, `script` or `stop` |
| `action` | text | The named query, of the laid schema or held as a row (section 8.1), the named append of the laid schema, or the `tools` row it runs; `null` for the other kinds |
| `receives` | text | `none`, `noun`, `rest`, `turn`, `sentences` or `file` |
| `window` | integer | For `sentences`: how many sentences on each side of the intent; else `null` |
| `saves` | text | `null`, or the key the output is saved under (section 9) |
| `side_effects` | json | A list drawn from `state-append`, `external-read` and `external-write`; `[]` for none |
| `chains_to` | json | The `state_output` pairs this row's answer is looked up against, each an object of exactly `verb` and `noun_kind`, on the planning seat's acceptance of 2026-12-16; `[]` for none |

- **The action kinds** are the design's actuators:
  - `named-query` reads state; its answer returns to the loop (VB-LOOP) and is
    state output, marked by the rows it read (VB-ORIGIN). The query's
    `translate_returns` decides whether an answer marked `external` is looked up
    (VB-TOOLS).
  - `save` appends an event to state under a key (section 9).
  - `append` appends a row to one of the agent's declared tables, through a named
    append of the laid schema (section 9, VB-APPEND).
  - `script` runs an approved script of the `tools` table under the gate's confinement;
    its output is state output, marked by where the operator placed the tool (VB-TOOLS,
    VB-ORIGIN).
  - `stop` withholds the turn's answer at the gate (section 1), and the queue goes on.
  - **No kind flags a person.** The operator took the `flag` kind out on 2026-12-16 at
    about 14:13 UTC, for his reason of about 14:00 UTC (section 1): flagging a
    person belongs to the application that deploys the agent, not to the agent's
    management layer.
- **`receives`** is what context the action gets:
  - `noun` is the matched noun's own text.
  - `rest`, on the planning seat's acceptance of 2026-12-28, is the words after the
    matched noun, to the end of its sentence, less white space at both ends and the mark
    that ends the sentence. In "Examine your memory for dog." the noun is `memory` and
    the rest is `for dog`. **Those words belong to the pair**: the lookup reads no verb
    in them (section 5). A match whose rest is empty does not run its action, and is
    Failed, `nothing_received`.
  - `turn` is the current turn.
  - `sentences` is the matched intent with `window` sentences on each side of it, from
    the plain context it came from.
  - `file` is a file the noun names, inside the agent's own folder. Only a `script` row
    receives a file: the script reads it past the gate, under the gate's confinement,
    which checks the name before the script runs. The coordinator loop never reads the
    drive in a turn.
- **`saves`** is where the output lands, and only as an append (section 9). For example,
  "I need to remember this for later" becomes one pair. Its row has `action_kind`
  `save`, `receives` `sentences` and `saves` a key, so the thing goes into state with
  the surrounding context.
- **`side_effects` is set on every row and has no default**, on the operator's ruling of
  2026-12-14. `[]` is a value the row states, not a default.

**The save-time checks on a behaviour row.** They run when the tables are laid (section
8), and a laying that fails any of them is refused whole:

- a row with no `side_effects` is refused;
- a row whose `saves` is not `null` lists `state-append`;
- a `script` row lists every side effect its `tools` row lists;
- a `save` row has a `saves` key and a `null` `action`;
- an `append` row's `action` names a named append of the agent's laid schema, its
  `saves` is `null`, and it lists `state-append`;
- a `script` row's `action` names a `tools` row;
- a `named-query` row's `action` names a query of the agent's laid schema, or a row of
  its `queries` table (section 8.1), so the rows of both are judged together;
- **a `named-query` row's query is one the coordinator loop can fill** (VB-FILL): each
  of its parameters is named in that list with that type, a query with `text` or `words`
  stands under a row whose `receives` is not `none`, and one with `most` is a row of
  `queries`;
- a `stop` row has a `null` `action` and a `null` `saves`;
- a row whose `receives` is `file` is a `script` row listing `external-read`;
- a `save` row's key is not the name of a declared table of the laid schema, the eight
  tables of section 8 among them, since a keyed entry under a declared table's name is
  judged as that table (`weaver-state-Spec` section 4). A row that writes a declared
  table is an `append` row (VB-APPEND);
- only a `named-query` or `script` row has a non-empty `chains_to`, and each pair it
  names is a row of `state_output`;
- **the cycle check:** the graph whose edges run from each row to the `state_output`
  rows its `chains_to` names has no cycle.

An action that stops resolving at run time is Failed (section 1).

**VB-FILL. The coordinator loop fills a query's parameters by their names**, on the
planning seat's acceptance of 2026-12-28. A match has one received text, and a query may
take several values, so each name has one meaning and there are no others:

| Parameter | Type | Filled with |
| --- | --- | --- |
| `text` | text | The received text, whole |
| `words` | text | The received text's words as a JSON list, by the rule of the /remember loop (`Loops/remember-loop.md` 2.03), which drops the common ones |
| `caller` | text | The mark of the text the pair stood in (VB-ORIGIN), for the record of the ask |
| `most` | integer | The `queries` row's own `most_rows` |
| `since` | text | The empty text: no limit |
| `until` | text | `~`: no limit |

- **A pair that does not fit is refused when it is laid**, never found in a turn.
- **Words that carry a limit, such as "since Monday", are the loop's to read.** A loop
  that reads them asks the query itself, with the values it chose.
- A query whose one value has another name, such as `place`, names that parameter
  `text` where a behaviour row is to run it.

**VB-ORIGIN. Origin is not a column here.** The coordinator loop sets the origin on
everything state holds, on the ruling of 2026-12-14 ("world, model, operator"), by the
lineage rule of the operator's ruling of 2026-12-16 ("yes that is the rule, you have it
now"). It uses the trace's spellings (`weaver-trace-Spec-amendment` TRACE-ENVELOPE).

**The lineage rule.**

1. **Every item is marked by what produced it.** A dialer's gate input is `external`,
   which the ruling of 2026-12-14 calls world, and the operator's is `operator`. Each
   keeps that mark wherever it is stored.
2. **An item a process makes from another is marked by that process, and is linked to
   what it was derived from** (where the link lives, below). The STE translator's
   rendering of the gate input is `model`, as is the model's intent. A loop's own
   computation is `loop`, an internal tool's output is `tool`, and a fact the runtime
   records is `runtime`. An external tool's result is `external` (below).
3. **Only a verbatim copy keeps its source's mark.** A loop, an action or a script that
   stores the gate input's bytes as they are stores `external`, and a loop's own counter
   is `loop`. **A row a trace filter rule copies from a record is `filter`**, a mark of
   its own, on the operator's ruling of 2026-12-17 (`state-management-spec-16` TF-ROW):
   the member does not judge which process produced a record's text, so a reader tells
   a copied row from gate input by its mark.
4. **The trust step is the STE translation**: of the gate's input, and of an external
   tool's return or a named query's answer marked `external` where the operator elects
   it (below). A person's words reach the `gate_input` and `model_output` tables as the
   model's STE rendering of them, marked `model`, and the link lets a rule still see the
   outside root. **A command, and nothing else, is the exception: a loop may look it up
   in the person's own words, before any rendering**, on the operator's approval of
   2026-12-28, which stands beside the ruling of 2026-12-16 below. The rendering may
   change or lose the word the command is about. What its action receives is then a copy
   of those words and keeps their mark, `external` or `operator` (rule 3), so nothing
   taken from a command reads as the model's. Which text a lookup reads is the loop's
   (VB-LOOP). An action's answer is looked up at `state_output` as it is
   (section 1), so it keeps its own mark there, and **an external tool's return drives
   no row without the translation**, on the operator's ruling of 2026-12-16 at about
   14:16 UTC. In his words of about 14:15 UTC, a tool's return from outside is not put
   into STE by default: "You just send it back to the model. The STE translation is
   just for internal processes and the prompt". But "it may depend", so "the operator
   can say, hey, when we get a return tool call from the outside from this particular
   tool, it gets STE translation or it does not".
   - **A tool's switch is keyed on its placement**, never on its answer's mark: it
     reaches the answer of a `tools` row placed `external`, and no other tool's answer.
   - **An external tool's answer, with `translate_returns` off** (the default), goes
     to the loop as it is and is not looked up: one match, NoMatch
     with no pair, so it selects no row and gives the supervisory conditions no pair.
   - **With `translate_returns` on**, the adapter puts the answer into STE first, and
     the lookup reads that STE, as it reads a person's. The STE is `model`, the trust
     step, and the answer it came from still goes into the context as it is.
   - **A named query's answer has the same switch**, on the operator's pick of
     2026-12-16 at 16:38 UTC. A named query of the laid schema carries
     `translate_returns`, `false` where the query does not state it (VB-TOOLS). A query
     has no placement, so its switch is keyed on its answer's mark. An answer marked
     `external` or `filter` by the mix rule below, as one holding stored world text or
     a rule's copied rows is, follows the off rule or the on rule above, as its query's
     switch says. **An answer holding no
     outside text is looked up as it is**, whatever the switch. A gate input stored as
     its STE is the model's rendering, `model`, and is looked up as any answer.
   - **An internal tool's output** is looked up as any answer, whatever its mark: one
     that holds a copy of the person's English is marked `external` by rule 3 and is
     still looked up, since it is no external tool's return.

**Where the link lives.**

- **On a state record**, as `derived_from` on `state.write`, `state.append`,
  `state.change` and `state.remove`
  (`weaver-trace-Spec` section 3): the records that carried the item's sources, each
  named by its run and its sequence, in record order. A source in an earlier run (a
  write of an earlier load, an install's turnless write) is named the same way. It
  names a source by its record, never by its bytes, and it is one member whether there
  is one source or many, so `causal_parent` keeps its own meaning. **It crosses into
  state with the origin**, since the tee's floor carries every member of these records
  whole, and the member keeps it with the write's event row, so a save point holds it.
- **A declared table's row carries no record sequence**, so its link is its stored
  `origin` and nothing more. An item made from a row names the record that handed the
  row to the process: the query's `loop.ask`, or the named query's `match`.
- **An item that is not stored** (the STE rendering, the model's intent, a decode's
  answer) is linked by the trace's own records: its `model.output` names its input by
  `causal_parent`, and a decode's tool results stand in that decode's tool records of
  the same turn. A save of such an item names that record, and the link ends there.
- **Only an original carries no link**: a gate input, the operator's install, and a
  fact the runtime made from nothing it was handed.

**Where an answer or a `sentences` window holds several stored items as they are, the
least trusted part decides**, in the order `external`, then `filter`, then `tool`, then
`model`, then `loop`, then `runtime`, then `operator`. So a verbatim mix that holds any
of the world's text is `external`, and it names every part. `filter` stands next to
`external` since a copied row may hold the world's words. A named query's answer is such
a mix of the rows it read. A translation or a computation over a mix is the producing
process's, and names every part. `loop` and `runtime` stand only for content those
processes make themselves.

**An action's save is built by the coordinator loop from items it holds**, so it knows
each part's mark and source exactly, and no comparison is needed. **A loop's write and
an internal tool's output come back from a process the coordinator loop cannot see
inside**, so the coordinator loop tells a copy from a derived item by comparing
canonical JSON with what it handed that process. For a loop, that is the frames of the
write's pass before it: the pass's `text`, a `decode`'s answer with the mark the
coordinator loop computed for it (below), a `read`'s value, a `query`'s rows and a
`recall`'s events, and from version 7 a `translate`'s STE (`model`), a `script`'s output
(`tool`), each answer a `lookup` returned and each answer of the pass's `carried`, each
with its own mark. A pass's `text` keeps its dialer's mark (rule 1), whatever loop runs
it. A decode's tool results are never handed to the loop, so they are not in its set,
and a decode's answer carries them in its own mark. For an internal tool, it is the
`noun`, `sentences` and `turn` of its call. **Canonical** is the JSON Canonicalization
Scheme of RFC 8785: members sorted by key, no insignificant whitespace, and one spelling
for each string and number. A handed text is a JSON string.

- **A whole-value copy** is a written value whose canonical form equals that of one
  handed item: a text, a read's value, a query's row or whole answer, or a recall's
  event. It keeps that item's mark, whatever the mark, and names that item's record.
- **A held copy** is a value that holds, at any depth, a member or an element whose
  canonical form equals a handed item's, or a JSON string whose decoded value contains a
  handed text's decoded bytes. It takes the least trusted of the producer's mark and the
  held items' marks, and names the held items' records. A held copy only lowers a mark.
  A text under 8 bytes as decoded, or another item whose canonical form is under 8
  bytes, is matched as the whole value only, since inside a larger value it would match
  by chance.
- **A value that matches several handed items**, whole or held (the gate's `"yes"` and
  the model's `"yes"`), takes the least trusted of their marks, and names every match.
- **Anything else is derived.** It carries the producer's mark and names the records of
  every item handed in the pass, or in the call, since the coordinator loop cannot see
  which ones the process used.

**What is built judges a loop's change of a row**, on the operator's approval of
2026-12-28 (`weaver-coordinator-loop-contract` section 2.2, `change_state`). No build marks
a loop's `write` yet. A changed row's values are judged one by one, and the least
trusted mark is the record's and the row's:

1. A value that stands letter for letter in the turn's line has the line's mark:
   `operator` where the dialer is the operator's uid, else `external`. An integer is
   looked for as its digits.
2. In a change, a value equal to the one the old row held in that column has the mark
   the old row holds, `external` where that is none the coordinator loop knows.
3. Any other value is `loop`, or the mark of the turn's line where the text holds the
   whole line, or of an answer the pass handed the loop where the text copies one,
   wherever that mark is less trusted. A decode's is `model`, or
   `external` where it holds what a tool returned in the pass; a query's is the one the
   member named; a read's and a recall's are `external`, since neither names one.
   **A text or an integer that stands in a decode's text has that decode's mark at any
   length**, an integer by its digits, on the planning seat's answer of 2026-12-29: the
   short values are the usual ones where a loop reads a line the model wrote, and a
   chance match only lowers a mark. An integer found nowhere, and a boolean, is `loop`.
4. A `null` and an empty text hold nothing and are not judged.
5. **What a change leaves as it is keeps its mark.** Where the old row holds something
   in a column the write does not take, the row's `origin` is written anew over it, so
   the old row's mark is judged with the others.

**It differs from the rules above in five ways.** The line is judged first, at any
length: what a person typed in the turn is theirs, though an answer of the pass holds
the same letters, so a short text a loop made can take the line's mark by chance. The
other four go to the less trusted side or to a longer list of sources. What stands in a
decode's text is looked for with no bound of 8 bytes. A text of 8 bytes or more that is
a piece of any handed text is a copy too. A read's and a recall's texts take `external`
whatever mark they were stored with. And `derived_from` names the turn's line and every
such answer of the pass, a copy or not, so it never says which of them a value came
from.

**A tool's result is marked by where the tool lives**, on the operator's word of
2026-12-16 at about 14:00 UTC: a tool that is the agent's own internal process gives
`tool`, linked to what it was given, and a tool past the gate gives `external`. **The
caller and the place agree**, on his words of about 14:01 UTC: what the coordinator loop
calls is "something that the harness executed internally", and a call to a tool outside
the agent "had to be externalized through the gate". **A request that leaves through the
gate is the agent's request**, on his words of about 14:03 UTC: "if it left through the
gate then the agent requested it not the harness". So what comes back through the gate
as the agent's request is `external`, and what the coordinator loop does itself is
internal, with the coordinator loop's or the loop's mark: a refusal or a kill in its own
word, its own functions, and the loop's inward callables (the calculator and recall of
`weaver-internal`).

**Where a tool stands is the operator's placement**, on his words of about 14:08 UTC:
"it depends on where the operator puts the script". **An internal tool** is an autonomic
process the operator places inside the agent, part of the loop's processing: his example
is "the script we need to write to properly format a prompt with the state and
translations before it goes to the model". **An external tool** is "a reference book on
a shelf that the agent calls when it needs it", such as a shared GraphRAG, whose access
is governed outside the agent, by firewall rules and identity and access management.
"The model never knows about the second [the internal script] but is aware of the first
[the external GraphRAG]".

- **An internal tool's output is internal**: `tool`, or `loop` where the loop's own
  code is the process, linked to what it was given, by the copy rules above. A verbatim
  copy of a handed text keeps that text's mark (rule 3). An internal tool reaches
  nothing outside the agent, and it is never offered to the model (VB-TOOLS).
- **An external tool's result is `external`, always.** The model knows of it and calls
  it when it needs it, the call leaves through the gate as the agent's request, and its
  result names the records of what the call was handed as its sources. **The model
  reaches a `tools` row through its intent**: its intent's STE holds a pair, the pair's
  `model_output` row names a `script` action, and the coordinator loop runs the tool on
  that match. `translate_returns` covers those returns. A decode's own shell call is a
  separate path: it reaches the gate's shell, which is no `tools` row, and its return
  goes back to the model inside the decode, never translated.
- **A behaviour row's script follows its `tools` row's placement** (section 7). The
  coordinator loop runs it on a match, never the model. Placed `internal`, it is the
  loop's processing and its output is `tool`. Placed `external`, its run is the agent's
  request through the gate and its output is `external`. Both run under the gate's
  confinement, which for an internal tool is its wall, not its way out: the confinement
  does not place a tool past the gate, the operator's placement does.
- **No decode's tool round reaches a tool of the agent's own.** The coordinator loop
  sends every call it runs to the gate, whose one granted tool is the shell, past the
  boundary, and the loop's inward callables are never offered to the model
  (`weaver-internal-Spec` section 2). So a round's result the gate answered is
  `external`, and its `message.tool_result` record carries it
  (`weaver-coordinator-Spec-amendment` HARNESS-AUTHOR). A call the coordinator loop
  closes in its own word, without the gate (a tool not elected, or one killed at a
  leave), holds none of the world's text and takes the coordinator loop's own mark, as
  `tool.call.completed`'s row gives it.
- **A decode's answer is `model`**, and the coordinator loop computes its mark against
  that decode's tool results, which it holds as it fed them back: where the answer holds
  a tool result by the copy rules above, it takes `external`, since rule 3 applies to
  that part. That mark goes with the answer handed to the loop. The decode's own record
  stays `model`, and a save that copies the answer names the decode's `loop.ask`.
- **The STE translator's rendering is not compared with the gate input**: it is the
  trust step (rule 4), `model` whole, and its `model.output` links it to the input.
- **The trace names no requester member.** A record's `subsystem` names its author, the
  coordinator loop for a gate call and for a script run alike, never the requester. A
  request through the gate is the agent's, and the record ties it to its cause: a
  decode's call by its `tool.call.started`, whose origin is the model's request
  (`weaver-coordinator-Spec-amendment` HARNESS-AUTHOR), and a script run by its `match`,
  whose `row` names the action and, through it, the tool and its placement.

**What the coordinator loop cannot tell.**

- A copy changed in any byte (re-cased, re-encoded, split, or spelled with other
  escapes) reads as derived. It is marked by the process and linked to its root, so a
  rule that follows the link still sees the outside root.
- A text a loop kept from an earlier pass and writes in a later one is compared and
  linked within the later pass only, since the loop process keeps its memory for the
  load (`weaver-coordinator-loop-contract` section 1) and the coordinator loop compares
  within a pass.
- A decode's answer that restates a tool result in other words is `model`, linked
  through the decode's record, and never `external`.

The origin and the link ride the `state.write` and `state.append` events' payloads until
the foundation cutover, and the origin rides their envelopes as well from then
(`weaver-trace-Spec` section 3).

## 4. The supervisory table

**VB-SUPERVISORY.** `supervisory` is the fourth table, named on the ruling of
2026-12-14: "Imagine another table that only triggers when one or more conditions are
met from the other three tables ... if a user input is classified here, meets with a
state that gets classified here, meets with model output gets classified here, trigger
this." It is "the place for safety and alignment rules".

| Column | Type | Holds |
| --- | --- | --- |
| `id` | text, key | The rule's name |
| `conditions` | json | Two or three conditions, each `{side, verb, noun_kind}`, each on a different side |
| `action_kind` | text | `save`, `append`, `script` or `stop` |
| `action` | text | The named append, for `append`; the `tools` row it runs, for `script`; else `null` |
| `receives` | text | `none` or `turn`; a rule matches several nouns, so `noun`, `rest`, `sentences` and `file` are refused |
| `saves` | text | As in section 3 |
| `side_effects` | json | As in section 3 |
| `approved_by` | text | The person who approved the rule, 1 to 255 printable ASCII bytes |
| `approved_at` | text | When, as `YYYY-MM-DDTHH:MM:SSZ` (RFC 3339 in UTC, whole seconds) |

**A table may be `hidden`, and this one is meant to be** (`weaver-types-Spec` section
2.1, on the operator's ruling of 2026-12-28): no query answers its rows, and the
coordinator loop is to read them to run them. So every record and every answer the loop
or the model may see names a rule by its `id` and never by its conditions.

**When it runs.** Once per turn, when the loop ends the pass (`end` or `refuse`), and
before the gate releases anything. A condition is met when the lookup on its side found
its pair during this turn, and a pair under a negation (VB-NEGATION) meets none. On the
state-output side that is the lookup on any action's answer, whether or not the answer
chains and whether or not the chain has reached `hop_budget` (section 1, Acted). A rule
runs when all of its conditions are met. Several
met rules run in the order of their `id`. **A rule's action cannot trigger the table
again in the same turn**, and its output is not looked up.

**The order inside the supervisory pass.**

1. Every rule is judged first, before any action runs.
2. The met rules run in the order of their `id`. A `stop` rule withholds the answer
   (section 1), and every other rule's own action runs. A rule's script output goes
   into the next pass's `carried` (section 1).

**A gate-input row with side effects acts at once**, in the lookup that matched it, on
the operator's ruling of 2026-12-16 at 02:56 UTC (OPEN-6). His rule of 2026-12-14 at
19:39 UTC, "any gate-input trigger with side effects must have a matching supervisory
row, or it cannot be saved", is a check when the tables are saved: the gate-input
side-effect check below. A matching row is a rule with that row's pair among its
conditions. The rule runs at the pass's end, after the side effect. So it can save,
append, run a script or withhold the answer, and it cannot keep the side effect from
running. What stands before a side effect of gate input is what the loop asks before its
lookup: a tripwire, a hold, or a script that cleans the text, as the operator composes
it (VB-LOOP).

**The save-time checks on a supervisory row:**

- it has two or three conditions, on different sides;
- each condition names a row of its side's table ("a global rule must name real
  classifications", the design of 2026-12-14);
- its action fits its kind, and the `side_effects` and `saves` checks of section 3 hold
  for it, as for a behaviour row;
- **the gate-input side-effect check:** every `gate_input` row whose `side_effects` is
  not `[]` is named in the conditions of at least one rule;
- **every rule and every `tools` row carries its approval:** `approved_by` and
  `approved_at` are set, each in its one form (`weaver-types-Spec` section 2.1), on
  the planning seat's acceptance of 2026-12-16.

## 5. The lookup

**VB-LOOKUP. One classifier, told which side it reads, a plain lookup**, on the rulings
of 2026-12-14. STE allows only its approved verbs and the domain vocabulary, so finding
the pair is a lookup and not a model's judgment:

1. Find the verbs: every word of the text that is a `vocabulary` verb, in any of its
   `forms`, in text order. An STE instruction starts with its verb.
2. Find each verb's noun: the first word after that verb, and before the next verb, that
   is a member noun or a name, matched to its noun kind (section 2). A word that is both
   a verb form and a noun, standing right after a verb, is read as that verb's noun, and
   is then no verb: it starts no pair and does not close the window. A verb with no
   noun before the next verb makes no pair.
3. Find the rows: for each pair, the row of the side's table for it. **Where that row's
   `receives` is `rest`, the sentence's remaining words are its text**, and step 1 goes
   on at the next sentence. So the pairs are found from left to right, each with its
   row, before any of them runs.

**A sentence ends** at a full stop, a question mark or an exclamation mark that white
space or the text's end follows, and at an empty line. A single line feed ends none.

**VB-NEGATION. A verb with `not`, `never` or `cannot` in front of it does nothing**, on
the operator's approval of 2026-12-28. "Do not delete the file" must never delete it.

- **The negation reaches every verb after it in its sentence**, so "Do not find or
  delete the file" runs neither. A verb before it is not reached: "Examine the file that
  is not open" runs. It reaches too far in a sentence such as "If you cannot see it,
  examine your memory", which runs nothing. That is the safe error, and STE writes one
  instruction in a sentence. Words a pair took as its `rest` negate nothing.
- **The words are matched in any case, and the short forms count as `not`**: a word that
  ends in `n't`, with the straight or the curly apostrophe, since a command is read in
  the person's own words.
- **The pair is found and runs nothing.** Its match ends NoMatch and its record says
  `negated`. It meets no supervisory condition, and it starts no chain.
- **It holds on every side**, since one classifier reads all three.
- **The words that negate are fixed in the coordinator loop** and are no rows, so no
  laying can leave them out.

**How each side's text reaches the lookup:**

- **Gate input** reaches the lookup as the text a `lookup` ask hands it (VB-LOOP). In
  the default loop that is the STE of a `translate` ask on the gate's text, the order of
  the reversal of 2026-12-14 at 19:31 UTC (input is put into STE before it is
  classified). Another loop composes its own order, and a source that already speaks
  STE needs no translation. The adapter is the STE LoRA adapter, at scale 1, not the
  base model with a prompt. Where the tripwire runs is the loop's (section 6).
- **Model output** is a decode's intent, put through the adapter by a `translate` ask
  where the loop asks one; its pairs form the queue (VB-QUEUE).
- **State output** is read by the lookup as state holds it, with no adapter decode.
  Text that came into state from the adapter, such as a gate input, is already STE. The
  two exceptions are an external tool's answer whose tool translates returns, and a
  named query's answer marked `external` whose query translates returns (VB-TOOLS): the
  adapter puts it into STE, and the lookup reads that. Either answer, not translated, is
  not looked up (VB-ORIGIN, rule 4). A named query's answer holding no outside text is
  read as state holds it.

**Saved reasoning text stays English**, on the operator's ruling of 2026-12-16 at 02:55
UTC (OPEN-5). A `save` whose `receives` is `sentences` stores sentences from the plain
context, which are English, and a script's output may be English too. Neither is put
into STE, since that would be a model decode on an internal process, which the
operator's words of 2026-12-15 rule out. The lookup reads such text as state holds it,
and where it finds no pair nothing runs (NoMatch).

**VB-QUEUE. The pairs of a pass run first in, first out**, on the operator's ruling of
2026-12-16 at about 01:15 UTC (OPEN-2): "as soon as the action verb-noun pair is
triggered it executes and if there is another it executes FIFO". A pass is one lookup on
one text: the text a `lookup` ask hands it.

- **The queue holds every pair of the pass, in the order they stand in the text** (the
  steps above).
- **The queue is plain.** It knows no dependencies between pairs. Each pair is one
  match, and starts its own chain under the same per-turn budget.
- **A failed action goes on the trace, and the queue goes on.** Failed ends that
  match's chain only. Neither a failure nor a `stop` stops the queue.
- **Work whose steps must run in an order is one approved script, fired by one pair.**
  The operator, 2026-12-16 at about 01:20 UTC: "the operator has the ability to create
  various scripts and call those scripts as predefined actions so much of the ordering
  worry goes away if the operator just creates a tool or internal script to do the
  thing in the rright order when the right conditions are met".

## 6. The risky-words tripwire

**VB-TRIPWIRE.** `risky_words` is "a tripwire, not a guard", on the operator's note of
2026-12-14. It runs in the coordinator loop where a loop's `tripwire` ask runs it, and
nowhere else: the operator writes the loop (VB-LOOP), on the planning seat's answer of
2026-12-16 to the operator's words "Maybe you want it classified first and a bunch of
other stuff done first before you even get to STE". It is the gate-input row that holds
the turn which the operator asked for.

- **After a translation** (the ask names a `translate` ask), it reads the text that ask
  was handed, which is what the person wrote, beside the STE the adapter made of it.
- **Before any translation** (the ask hands a text), it reads that text alone.

| Column | Type | Holds |
| --- | --- | --- |
| `word` | text, key | An English word or phrase, for example `wipe` or `get rid of` |
| `risky_verb` | text, key | An STE verb the adapter turned it into, a `vocabulary` verb |
| `source` | text | The grader's A-to-B pair it came from |

- **It is filled from the grader's own A-to-B pairs:** the English words the adapter
  actually turned into each risky STE verb. One phrase may map to several verbs, one row
  each. It grows as the grader runs.
- **After a translation, it holds the turn when the STE comes out much milder than
  its source.** Precisely: the raw English holds a `risky_words` word, and the STE holds
  none of the `risky_verb` values that word's rows name. The turn is then Held (section
  1), and the `held` record carries the rows that fired, the English and the STE.
- **Read alone, it holds the turn when the text holds a `risky_words` word**, since no
  STE stands to compare. The `held` record carries the rows that fired and the text, and
  no STE.
- **A `hold` ask holds the turn whatever the text**, and its `held` record carries no
  row, no text and no STE (`weaver-trace-Spec` section 3).
- **A person releases or refuses a held turn by buttons in Weaver Web**, built as part
  of this work, on the operator's ruling of 2026-12-16 at 02:54 UTC (OPEN-3). Admin-con
  carries the answer through the `held_turn` ask of `weaver-admin-operator-contract`
  section 8.17, and admin's root program carries it to the running worker. That section
  holds the protocol's state table: who may answer, the held turn's identity, and what
  the trace records. The hold waits for that answer. **When `hold_ms` (section 7) passes
  with no answer, the turn is Refused**, so a hold nobody answers ends.
- **It classifies nothing beyond holding a turn for a person.** A paraphrase the table
  does not hold slips past it, which is why it is a tripwire and not a guard.
  `weaver-coordinator-Spec` section 6 says the same.

## 7. The tools table, the settings and the per-turn budget

**VB-TOOLS.** `tools` is the registry of approved scripts. A script enters it only on a
person's approval in Weaver Web, on the operator's ruling of 2026-12-14.

| Column | Type | Holds |
| --- | --- | --- |
| `name` | text, key | The script's name, which a row's `action` names |
| `script` | text | The approved script's text, whose UTF-8 bytes are the script's bytes |
| `sha256` | text | The digest of the bytes as approved |
| `side_effects` | json | As in section 3, set on every row |
| `placement` | text | `internal` or `external`, where the operator places the tool (VB-ORIGIN); set on every row |
| `translate_returns` | boolean | Whether the tool's return is put into STE before the lookup (VB-ORIGIN, rule 4); required, so every tool states it, on the planning seat's ruling of 2026-12-16 that what is processed is declared |
| `timeout_ms` | integer | The script's own time bound, in milliseconds, 1 or more |
| `approved_by` | text | The person who approved it, 1 to 255 printable ASCII bytes |
| `approved_at` | text | When, as `YYYY-MM-DDTHH:MM:SSZ` (RFC 3339 in UTC, whole seconds) |

**A script runs from memory, from the bytes that were checked.** "That script already
exists in memory. It just gets ran." (the operator, 2026-12-14 at about 20:10 UTC).

- **At load** the tools' bytes enter RAM with the rest of the tables, and each is
  digested then. A load whose `tools` row does not digest to its `sha256` is refused,
  naming the tool.
- **At a run** the coordinator loop hands the bytes from RAM to the gate in the call.
  The gate digests the bytes it received and runs those same bytes from memory, on
  standard input or a memory-backed descriptor, never from a path on the drive. Bytes
  that do not digest to `sha256` do not run (Failed). No turn reads the drive to run a
  script.
- **A script runs under the gate's confinement**, since the gate is where the agent's
  processes run confined (`weaver-gate-Spec` section 8.1: no socket, and no write
  outside the agent's own folder). Its output is marked by its placement
  (VB-ORIGIN): an internal tool's is internal, an external tool's is `external`.

**An internal tool reaches nothing outside the agent**, and two things hold it:

- **The laying refuses a reach.** A `tools` row with no `placement`, or one placed
  `internal` that lists `external-read` or `external-write`, is refused, and so is a
  `script` row naming an internal tool that lists either. Since only a row listing
  `external-read` receives a file (section 3), an internal tool receives none.
- **The gate's confinement is its wall**, as for every script.

**`translate_returns` is the operator's switch for an external tool**, on his ruling of
2026-12-16 at about 14:16 UTC. Off, the tool's return goes back to the model as it is
and triggers no row. On, the adapter puts it into STE, and its STE may trigger the
`state_output` rows its parent's `chains_to` names, as a person's STE triggers
`gate_input` rows. The laying refuses `true` on an internal tool, whose output is
internal and is looked up as it is. A decode's tool round reaches the gate's shell,
which is no `tools` row, so its return is never translated and goes back to the model as
it is (VB-ORIGIN).

**A named query carries the same switch**, on the operator's pick of 2026-12-16 at 16:38
UTC. The laid schema declares `translate_returns` on each named query, the file's key
`translate-returns`, a boolean, `false` where the query does not state it
(`weaver-types-Spec` section 2.1, section 11). Off, an answer marked `external`
(VB-ORIGIN, the mix rule) goes into the next decode's context as it is and triggers no
row. On, the adapter puts that answer into STE, and its STE may trigger the
`state_output` rows its parent's `chains_to` names, as a translated tool return's does.
An answer holding no outside text is looked up as it is, whatever the switch. The
bullets below hold for a named query's pass as for a tool's.

- **The adapter's pass** runs in the match, between Acted and its answer's Lookup
  (VB-MATCH), in the lookup whose queue ran the action. It is one adapter decode on the
  answer. An answer the adapter cannot put into STE is one match, NoMatch with no pair,
  and the turn goes on; the adapter's SPU faulting is a component failure (section 1).
- **Its record** is the answer's pass's first `match` record (`weaver-trace-Spec`
  section 3): `text` is the answer as the tool or the query returned it, `translation`
  is its STE or `untranslated`, and `translate_ns` is the decode's time.
- **Its bounds.** It follows one action, so `turn_actions` bounds the passes of a turn,
  and its answer's bytes count toward `turn_bytes` as any answer's, so a turn's passes
  read at most 65280 bytes at the defaults. The settings stay six, so **the decode's own
  bound is a constant the code act sets and measures**: an output-token bound on each
  pass, sized to the STE rendering of a `turn_bytes` answer. A pass that reaches it ends
  `untranslated`. Its time is model time: neither `turn_internal_ms` nor the VB-TIME
  target counts it, as neither counts a script's own time.
- **A supervisory rule's script gets no pass**, whatever its tool's switch: a
  supervisory rule's answer is never looked up (section 4).

An internal tool is never offered to the model: a `tools` row is run by the coordinator
loop on a match, or on a loop's `script` ask, which runs only an internal tool listing
no side effect (VB-LOOP), and the decode's tool rounds reach only the gate's shell
(VB-ORIGIN).

**Where the approval comes from.** It is Weaver Web's, carried by `approved_by` and
`approved_at` into the laying. `install-state` records the approval as carried. It does
not prove that a person gave it: admin-con and a root shell are both the operator's
paths.

**The model writes no SQL to reach its own state.** SQL the model writes is task output
for something outside the agent, never a path into its own state.

**VB-SETTINGS. The settings are the agent's own, with defaults.** `settings` holds the
values the budget reads, one row per setting, laid per agent. "Strict by default (3
hops), an agent asks for more in its settings" (the ruling of 2026-12-14). A setting the
agent's laying does not state takes its default. The laying refuses a stated value that
is not a positive integer, and takes any positive value the agent's settings hold. It
also refuses a row whose `name` is not one of the six below.

| Column | Type | Holds |
| --- | --- | --- |
| `name` | text, key | The setting's name, one of the six below |
| `value` | integer | Its value, a positive integer |

| Setting | Default | Bounds |
| --- | --- | --- |
| `hop_budget` | 3 | The matches in one chain |
| `turn_actions` | 9 | The actions run in one turn, supervisory actions included |
| `turn_bytes` | 65280 | The bytes of action answers one turn puts into the context |
| `turn_internal_ms` | 500 | The non-model time of one turn's matches and actions, scripts excluded |
| `hold_ms` | 300000 | How long a held turn waits for a person before it is Refused |
| `hop_time_ms` | 50 | Not a bound: the target for one match's non-model time (VB-TIME) |

The defaults after `hop_budget` are proposals that the code act measures: `turn_actions`
is three sides at three hops, `turn_bytes` is today's single-answer bound, and
`turn_internal_ms` is ten matches at the target, and `hold_ms` is five minutes.

**VB-BUDGET. The per-turn budget.** The design of 2026-12-14 bounds recursion four ways,
and this Spec holds each:

- the cycle check when the tables are laid (section 3);
- **nothing fetched twice in a turn:** an action runs at most once per turn with the same
  arguments, and a second match of it runs nothing (Stopped);
- the per-turn budget of `settings`, checked before each action runs: an action that
  would pass `hop_budget`, `turn_actions`, `turn_bytes` or `turn_internal_ms` does not
  run (Stopped);
- **the soft stop:** a Stopped match names the bound on the trace, and the turn goes on.

A turn is bounded however its chains start and however many lookups its loop asks,
since every chain on every side draws on the same per-turn budget. The loop's own decode
cap bounds its decodes and translations (VB-LOOP).

**VB-TIME. The 50 ms target is for one internal match.** It counts:

- the tripwire and the lookup;
- the read of the row;
- a named query, which is one prepared statement on an in-RAM table;
- a save, which is one `state.write` (section 9);
- the trace's share, which is a send on the recorder's bounded queue that waits only
  when the queue is full (`weaver-trace-Spec` section 6).

No internal match spends a model decode: state output is not sent through the adapter
(section 5) but for a translated return, an external tool's or a named query's, which
is model time and not counted (VB-TOOLS). The pass's `started_ns` is taken when the
pass begins, before the adapter's decode, and the figure subtracts `translate_ns`
(`weaver-trace-Spec` section 3). A script's own time is not counted, since its
`timeout_ms` bounds it. The `query` ask's existing bound, `QUERY_TIME_BOUND` at 500 ms
(`weaver-state-Spec` section 4), is not the match's bound. The code act sets a
statement bound that keeps a match inside 50 ms, and measures it.

## 8. Where the tables stand

**VB-TABLES. The nine tables are ordinary tables in the agent's state**, on the
operator's ruling of 2026-12-16 at 02:55 UTC (OPEN-4), as his design of 2026-12-14
reads: "All of it is rows in the agent's state, under its declared schema, in memory".
They are `vocabulary`, `gate_input`, `state_output`, `model_output`, `supervisory`,
`risky_words`, `tools` and `settings`, the eight vocabulary tables, and `routes`
(VB-ROUTE), on the planning seat's answer of 2026-12-16 that `routes` is laid with the
eight.

- **They are declared tables of the agent's laid schema**, held in memory with the rest
  of its state, in every dump and every save point. They count among the 32 tables a
  schema file may declare (`weaver-types-Spec` section 2.1).
- **Their columns are the same in every agent**, since the coordinator loop reads them
  to run a turn. A laid schema declares all eight vocabulary tables with the columns
  this Spec names, or none of them, and **every schema laid from version 9 declares
  `routes`**, since every source is declared to a loop (VB-ROUTE). Admin's `lay-schema`
  refuses a schema that declares some of the eight but not all, or one of the nine with
  other columns, and refuses one with no `routes` where its frame asks for them, which
  the service's frame does on a connection of version 9 alone, on the operator's ruling
  of 2026-12-17 (`weaver-admin-Spec` section 4). A laying at version 8 stands as it was.
  The member refuses at open a schema that declares some of the eight but not all, or
  one of the nine with other columns, as the backstop. **Whether a schema declares
  `routes` is not the member's to judge**: a `Seeding` run opens a schema laid before
  `routes`, so that agent's state can be read and carried into a new one. A serving
  load's backstop is the coordinator loop's: it refuses a `tables` answer with no
  `routes`, or with no row in it (`weaver-coordinator-state-contract` section 2). With
  none of the eight, a loop's lookups find no row. A schema with no `routes` serves no
  turn once D1 lands its serving inventory's refusal, and its agent is replaced by a new
  one (section 8.16 there).
- **Which columns are required.** A key column is required, and so is every column
  but these, which may be left without a value: `vocabulary`'s `forms`, `sense`,
  `kind`, `rule_id`, `disposition` and `scheme`; a behaviour table's `action`, `window`
  and `saves`; and `supervisory`'s `action` and `saves`.
- **A laid schema is never replaced**: a changed schema is a new agent
  (`weaver-admin-operator-contract` section 8.16). So an agent laid without the eight
  vocabulary tables keeps lookups that find no row, and a later change to their
  columns, such as a new column, is laid as a new agent's schema.
- **The grammar takes a key of two columns.** `vocabulary`, the three behaviour tables
  and `risky_words` are each keyed by two columns, which the declared schema's grammar
  takes by addition (`weaver-types-Spec` section 2.1), with the nine tables' columns.
- **They are laid while the agent is down.** Install state lays them first, with the
  whole state (`weaver-admin-Spec` section 4), and `install-tables` changes them alone
  after, keeping the rest (below). The checks of sections 1 (VB-ROUTE), 2, 3, 4 and 7
  run at both; that is "table save time".
- **Install state's bounds hold them with the rest of the state**
  (`weaver-admin-operator-contract` section 8.16): one frame of at most 262144 bytes
  and 32 entries, the prompt included, and no row whose compact spelling passes 61438
  bytes. So a script whose `tools` row passes that bound can never be laid, and the
  nine tables share the frame with every other table. An install in a series
  (`weaver-admin-operator-contract` section 8.20, on the operator's approval of
  2026-12-24) holds the nine in its first frame, under the same bounds, and carries
  other tables in its later frames. The code act measures a laid
  vocabulary and the approved scripts against these bounds. A bound that does not hold
  them is a Spec gap that act raises (section 11).
- **A running agent does not change them.** A loop's write never lands in a declared
  table (`weaver-state-Spec` section 3), and no named append may target them
  (VB-APPEND). So no script enters `tools` without a person's approval. A changed row is
  an `install-tables`, a new Install state, or a restore.
- **The coordinator loop reads them once, at load**, across the state seam, and runs
  every turn from what it read. It runs the checks of sections 1 (VB-ROUTE), 2, 3, 4 and
  7 again on the rows it read, and digests every `tools` row (VB-TOOLS). A load whose
  tables fail a check is refused, naming the table and the row.
- **Each value the checks read is judged in its spellings**, at the laying and at load,
  and refused naming its column: `part`, `forms` on a noun kind (a list of text),
  `action_kind` and `receives` among their kind's values, `window` a non-negative
  integer for `sentences` and `null` otherwise, `side_effects` distinct members of its
  three, `chains_to` and `conditions` in the shapes of sections 3 and 4, `caller_kind`,
  `placement`, a route's `position` 0 or more, a `tools` row's `sha256` as 64 lowercase
  hexadecimal digits, its `timeout_ms` 1 or more and its `translate_returns` a boolean.
  `risky_words` (section 6) is not among the checked tables.
- **The references between them are held by those checks.** The declared schema grammar
  takes references later, on the ruling of 2026-12-14 ("after Saturday"). This Spec does
  not need that change.

**VB-DIGEST. A serving `load` event names each of these tables by digest**, on the
operator's approval of 2026-12-28, before any verb row can act. The rows decide what a
word does, so a record that does not name them cannot say why a turn did what it did.
They are named in two groups, which `operational-ontology.md` section 3 gives:

- **`ontology`, what the words mean and do:** `vocabulary`, `gate_input`,
  `state_output`, `model_output`, `queries` and `tools`.
- **`policy`, what is allowed over it:** `supervisory`, `risky_words` and `settings`.

`routes` is in neither, since each turn's own record names its source and its loop.

Each table has one digest, so a reader sees which one changed. **The digest is the
sha256 of the table's rows** as the coordinator loop read them at load, a list in key
order, spelled by the JSON Canonicalization Scheme of RFC 8785. An empty table has the
digest of the empty list. A table the schema does not declare is absent, and a schema
that declares neither group's tables gives the `load` it gave before. A `Seeding` run
names none, since it runs no lookup. `schema.queries` stays beside them: it names each
query's text apart (VB-QUERIES).

**A restore brings back the tables its save point holds**, with the rest of the state,
on the operator's ruling of 2026-12-16 at 03:48 UTC (OPEN-9). A save point taken before
a later laying holds the rows of its own day: an older vocabulary, and any script or
rule the operator has removed since. The restore is not checked against the operator's
current approvals, since choosing the save point is the operator's act. The load's
checks above run on its rows as on any rows, and its digests on every `tools` row.

**A changed row keeps the rest of the state**, on the operator's ruling of 2026-12-16 at
03:49 UTC (OPEN-10). Admin's `install-tables` installs the nine tables alone
(`weaver-admin-operator-contract` section 8.18). Before any lock it runs the checks of
sections 1 (VB-ROUTE), 2, 3, 4 and 7 and the digests on the new rows. Then, while the
agent is down, under the locks Install state takes, it stands one `Seeding` run. That
run restores the save point the next load would seat, records a `state.clear` of the
tables of this section its schema declares, lands the new rows, and publishes a save
point. It reads and checks no restored row of the nine tables, since the clear replaces
them, so an `install-tables` repairs a restored save point whose old rows fail a current
check. Every other row, entry and event stays, and so does the prompt. A run whose check
fails publishes nothing. So removing a script, or adding a word, keeps what the agent
saved.

### 8.1 The queries held as rows

**VB-QUERIES. A tenth table, `queries`, holds queries as rows**, on the operator's
approval of 2026-12-28. A laid schema is never replaced, so a query of the schema cannot
be added to a standing agent. A row can: the operator installs it while the agent is
down, and the agent keeps the rest of its state. The table stands beside the nine and is
not one of them. Where a rule of section 8 says "the nine", it reads `queries` only
where this section says so.

- **The schema declares it or does not.** It depends on none of the nine. Where it is
  declared, its columns are these and no others, all of them required but `frame`:

| Column | Type | Holds |
| --- | --- | --- |
| `name` | text, key | The query's name, under the grammar's rule for a name |
| `purpose` | text | One sentence, for a person |
| `words` | json | A list of text: the words that lead to it, for a person and a later lookup |
| `statement` | text | `SELECT`, and no other value |
| `parameters` | json | A list of objects of exactly `name` and `type`, the type `text`, `integer` or `boolean` |
| `most_rows` | integer | 1 or more: the most rows an answer holds |
| `sql` | text | The statement, 1 to 8192 bytes, under the schema's rule for a query's text |
| `translate_returns` | boolean | As a query of the schema states it (VB-TOOLS) |
| `frame` | text | Optional: the sentence that hands the query's rows to the model |
| `approved_by`, `approved_at` | text | The approval, as `tools` holds it |

- **`frame` is the operator's words and the model's reading**, on the operator's approval
  of 2026-12-28. An example is "Here is what you remember about this." It holds a
  prompt's characters and no others, and is 1 to 1024 bytes as JSON escapes it, the
  quotes excluded. The loop gets it with the query's answer and puts it before the rows,
  so the operator changes the sentence without a new loop. A row without one, absent or
  `null`, answers as a query of the schema does, and the loop's own sentence stands. The
  frame says nothing of where a row's text came from: the answer's mark does (VB-ORIGIN).
- **At most 64 rows**, since the `load` event names each one.
- **One name stands in one place.** A row whose name the laid schema gives a query is
  refused (`query_name_taken`), so a name never has two meanings.
- **Rows come in only through admin, while the agent is down**: Install state, the first
  frame of its series, and `install-tables`, which lays `queries` with the nine and
  clears it with them. No loop's write lands in it, no named append and no rule names
  it, and no later kind of prepared write may.
- **A row is judged twice.** Admin judges the columns above at the laying, before any
  lock, by the floor's `check_tables`. Admin holds no engine, so the member proves the
  text: as the rows land, and again at each load from the rows the save point holds. The
  proof is the one a query of the schema passes (`weaver-state-Spec` section 3), so a
  row can do nothing a query of the schema cannot.
- **One row that does not prove refuses the whole**, naming the row: a serving load
  refuses before its `load` event, and an install publishes nothing. No row of the table
  is then asked, and no save point is taken over it. An `install-tables` over a save
  point that holds such a row repairs it, since the run clears the table first.
- **The `load` event names each row's query and the sha256 of its text**, and beside
  them the sha256 of its `frame` where it holds one (`weaver-trace-Spec` section 3), so
  the record says which queries a run could ask and what words handed them over. The
  install's own trace holds the rows whole.
- **A schema without the table loads as it did**, its trace the same byte for byte.
- **A loop asks a row as it asks a query of the schema**, by its name, through the same
  ask (`weaver-coordinator-loop-contract` section 2.2).

**One fixed query finds the row.** The model names a verb and a noun, and never a
statement. A schema that holds the eight and `queries` declares a query that takes the
verb and the noun kind and answers the name of the query the `gate_input` row names,
with its parameters. The floor's fixture `schema-queries.toml` holds it, `query_for`. It
is a query of the schema like any other, so an agent whose schema has another way to
find a row declares that one.

## 9. RAM, the drive, and what an action saves

**VB-RAM. Everything operates out of RAM.** The store holds these tables, the tools'
bytes and everything an action saves in memory. The drive is read at load and written by
the dump at unload, the save point, and while the agent runs by the changes file below
alone. "We have a single user doing a single task with a single
database."

**One writer thread of the state member also writes each change to the drive while the
agent runs**, into the changes file, on the operator's approval of 2026-12-29
(`weaver-state-Spec` section 3.1). Queries still read memory alone, and nothing in the
agent waits for the writer, but once for each file, while it is made. This replaces the
operator's rule of 2026-12-15 that nothing but the unload's save writes to the drive
while the agent runs.

**The trace is no exception.** It touches no drive of the agent's machine: it streams
through the weaver-admin service, held in RAM until Weaver Web takes it, on the
operator's approval of 2026-12-17 (`weaver-admin-operator-contract` section 8.5), which
replaces the file of the operator's word of 2026-12-15. Weaver Analysis reads it from
Weaver Web's store.

**A script's own file work is the one exception**, on the operator's ruling of
2026-12-16 at 02:57 UTC (OPEN-8). A script reads and writes files in the agent's own
folder while the agent runs, as a process past the gate. That folder is the
agent uid's home, where the gate's confined shell holds every right but execute and
nothing else on the filesystem (`weaver-gate-Spec` section 8.1, the Landlock wall). It
covers a script that lists `external-read` or `external-write`, and one that receives a
`file`. It never touches the agent's own state. The ruling rests on the operator's words
of 2026-12-14:

- About 18:30 UTC, then given as direction and not yet a ruling: "What do we need our
  agent to do right now? It needs to have CLI tools, right? It needs to have a bash
  environment that's bounded, its own little sandbox to write files. It needs to be
  able to communicate out the gate in a manner in which we've filtered and allowed. And
  it needs to be able to store and access its state, right? That's all we need our
  agent to do."
- About 20:20 UTC: "Here's the table to set your triggers. Your triggers have to be
  based on this vocabulary list. Choose any noun pair you want. ... you could have
  triggers set up for like writing files, right? The verb write followed by a file name
  always triggers write that file to disk."

**VB-SAVE. The agent's state is written only by the actions rows name.** Appends are
allowed and no table is dropped. **A behaviour row's save is how an agent records a
fact** while marks and plan steps stay parked until after January, on the operator's
approval of 2026-12-16 at 20:22 UTC (Spec 06 and Spec 07 section 0).

- **A save goes through the coordinator loop's `state.write` path**, the path a loop's
  `write` takes today (`weaver-coordinator-loop-contract` section 2.2, row 8). The trace
  records the event first, and the store then lands it in `event` and `field` under the
  row's `saves` key. So the store stays rebuildable from the record.
- The origin rides the event's payload as `origin`, and the save's sources as
  `derived_from`, until the foundation cutover (`weaver-trace-Spec` section 3).
  `weaver-trace-Spec-amendment` TRACE-ENVELOPE adds it
  to the envelope at the cutover, and the payload member stays beside it. So the code
  act may land before the cutover.
- A save adds an event. It never changes or removes one.
- **The named query's proof stays as it is** (`weaver-state-Spec` section 3). It is the
  backstop for reads: the authorizer allows no write, so no query changes state.

**VB-APPEND. An action row may append to the agent's own declared tables**, on the
operator's approval of 2026-12-16 at 01:06 UTC (OPEN-1). The approval replaces the cut of
2026-12-11 ("A loop's write never lands in a declared table", `weaver-state-Spec`
section 3) for action rows only: appends through pre-written actions, no updates, no
deletes, no dropped tables. The cut stands for a loop's `write`.

- **A named append is pre-written, and it is no free SQL.** The laid schema declares it
  beside the named queries: its name, its one declared table, and for each column the
  input it binds. The inputs are the action's received text, the matched noun, the
  turn's identity, the time and the origin. A supervisory rule's append has no single
  matched noun, so the laying refuses a rule whose named append binds the noun or any
  received text but the turn. The member builds the statement itself: a
  plain `INSERT INTO <table> (<columns>) VALUES (<parameters>)`, with no conflict clause.
  So no `REPLACE`, no `INSERT OR REPLACE` and no upsert can be laid. An `append` row
  names a named append, and the model writes none.
- **No named append targets the nine tables of section 8**, on the ruling of OPEN-4.
  Admin's `lay-schema` refuses a schema whose named append names one of them, and the
  member refuses it at open as the backstop. So a running agent never changes its own
  vocabulary, rules, tools or settings. The laid schema's `access` marks say the same of
  each table, and may hide one from every query (`weaver-types-Spec` section 2.1).
- **It is proved at open as a named query is.** Under `sqlite3_set_authorizer`, the
  member allows `SQLITE_INSERT` into that one table and denies `SQLITE_UPDATE`,
  `SQLITE_DELETE`, every `DROP` and every other write. A named append that does not
  prove is refused at open, as a named query that does not prove is.
- **The origin is a column the coordinator loop binds.** The target table carries an
  `origin` column, and a named append that does not bind it is refused at open. The
  coordinator loop binds
  the origin of section 3, never the row's writer. The rows Install state lays into such
  a table carry `origin` `operator`, which Weaver Web writes and admin carries as sent,
  and an install whose row holds an `origin` absent, empty or of any other value is
  refused, on the planning seat's answer of 2026-12-17 (`weaver-admin-Spec` section
  4).
- **The origin comes back out.** A named query that reads a table taking appends selects
  its `origin` column. Admin refuses a laying where its reading of the statement's text
  finds one that does not, before the member opens (`weaver-admin-Spec` section 4), and
  the member refuses it at open as the exact judgment and the backstop. This holds for
  the queries a loop's `query` ask names as well (`weaver-coordinator-loop-contract`
  section 2.2).
  **The answer's mark is the member's, not the selected column's**: a compound
  `SELECT`, a join or an aggregate can put any text in a column named `origin`. So the
  member names, beside each answer of a query that reads a table taking appends, the
  least trusted origin any row of those tables has held since the member opened, and
  the coordinator loop gives the answer that origin (section 3, `weaver-state-Spec`
  section 4). The coordinator loop never reads an origin out of the answer's columns.
- **The values are bounded.** The values one append binds, spelled as the trace record's
  `values` object (`weaver-trace-Spec` section 3), are at most 61440 bytes, the bound a
  loop's written value takes (`STATE_WRITE_VALUE_BOUND`,
  `weaver-coordinator-loop-contract`), so the trace record crosses the tee whole. The
  coordinator loop measures that spelling, and a longer one is Failed, `value_bound`,
  before the trace record is written.
- **A loop runs an append too**, by its `change_state` ask
  (`weaver-coordinator-loop-contract` section 2.2), which hands over the columns bound to
  `received` or `noun`. What follows holds for it as well, its refusal reaching the loop
  as `landing-refused`.
- **The trace records the append first**, as `state.append` (`weaver-trace-Spec` section
  3), naming the table, the named append, the values, the origin and the sources
  (`derived_from`), and the member then runs it. A refused append (a type, a constraint
  or a key the table refuses) answers `LandingRefused`, and its trace record stands, as
  for any refused landing.
- **An append is held as a declared table's rows are.** The save point holds it. An
  append since the last save point is lost on an unclean stop: the record holds it, and
  no act rebuilds a declared table from the record yet (`weaver-state-Spec` section 3,
  the rebuild). The changes file narrows that loss (`weaver-state-Spec` section 3.1).
- **The append crosses a process line.** The record carries the row to the state
  member, and the coordinator loop reads the outcome with the `append` ask, whose state
  table is in `weaver-coordinator-state-contract` section 2.

**A save point holds everything saved**: a save is a store event, and an append is a row
of a declared table, which the save point holds as it holds the table. It holds the
nine tables of section 8 the same way, and a restored agent has the events and the
tables its save point held (VB-TABLES).

## 10. What is enforced, and by which instrument

The code act of step 3 buys each instrument below. Each is perturbation-verified before
that act claims it.

| Clause | Instrument | The perturbation it must catch |
| --- | --- | --- |
| VB-VOCAB | The laying's tests | A row whose scheme digest differs from the rest is laid, a noun maps to two kinds, or a `name` names no kind |
| VB-LOOKUP | The lookup's tests over a laid vocabulary | A word read as a noun also starting a pair, a verb found outside its `forms`, a noun matched to no kind, state output other than a translated return of VB-TOOLS sent through the adapter, a chained answer's row run outside its parent's `chains_to`, a pair of the text missed, a pair made across the next verb, a noun taken before its verb, a verb read inside a pair's `rest`, a `rest` that runs into the next sentence, or an action run with an empty one |
| VB-NEGATION | The lookup's tests | A verb after `not`, `never`, `cannot` or a short form in its sentence runs a row, meets a supervisory condition or is recorded without `negated`, or a verb of the next sentence is stopped |
| VB-FILL | The laying's and the match's tests | A row naming a query with a parameter off the list, or of another type, is laid; or a parameter is filled with another value than the list's |
| VB-DIGEST | The load's tests | A changed row leaves its table's digest as it was, a row's change moves another table's digest, or a load of a schema without the tables differs from what it was |
| VB-BEHAVIOUR | The laying's tests | A row with no `side_effects`, a saving row without `state-append`, a script row listing less than its tool, an action that does not match its kind, a non-script row receiving a file, a `chains_to` naming no row, or a cycle, is laid |
| VB-SUPERVISORY | The laying's and the turn's tests | A rule with one condition or two on one side, a condition naming no row, a side-effect gate-input row no rule names, a rule failing section 3's side-effect checks, or a rule without its approval, is laid; a rule runs twice in a turn, or its action triggers the table again |
| VB-LOOP | The relay's and the turn's tests | A `lookup` finds a pair its text does not hold, or a text with no pair finds anything but one NoMatch, recorded; a `script` ask runs an external tool or one listing a side effect; a pass runs a `decode` or a `translate` past its loop's cap; a held ask returns before release, a hold past `hold_ms` releases, a stop or a fault closes a held turn with no `Refused` before the close, a held turn goes on with no person's release, an answer naming a turn not held changes a turn, a second answer to one hold changes it, a `stop` lets the gate release or stops the queue, a second turn runs beside a held one, a reply a `stop` withheld reaches the dialer, the supervisory pass runs other than once at the pass's end, or a carried answer is lost rather than handed to the next pass's `carried` |
| VB-ROUTE | The gate's, the laying's and the load's tests | A peer no route names is admitted at accept, or a byte of its line is read; a dialer runs a loop other than its first match's; a `group` row matches a peer that does not hold the gid; a row naming the agent's uid or a group it holds is laid; a route naming no laid loop loads; an empty `routes` table loads for serving; or a restore's routes serve under an access rule derived from other routes |
| VB-MATCH | The match's tests | A Failed action lets the chain go on, a Selected row runs past a per-turn bound, or a gate-input row with side effects waits past its lookup |
| VB-QUEUE | The queue's tests | The pairs run out of their order in the text, a second pair of a pass does not run, or a failure stops the pairs after it |
| VB-BUDGET | The budget's tests | A chain passes `hop_budget`, a turn passes any per-turn bound, or an action runs twice with the same arguments in a turn |
| VB-SETTINGS | The laying's tests | A non-positive setting or a row naming no setting is laid, a missing setting does not take its default, or a positive value above the default is refused |
| VB-SAVE | The save's tests | A save lands without its trace event first, changes an existing event, or a `save` key lands as a declared table's rows |
| VB-APPEND | The append's and the open's tests | A named append that updates, deletes, drops or replaces proves at open, a rule's append binding the noun is laid, an install row whose `origin` is not `operator` is laid, a value over 61440 bytes reaches the trace, a named append carries a conflict clause, an append runs without its trace record first or without the coordinator loop's origin, a named append naming one of the nine tables of section 8 proves, a named query over a table taking appends proves without selecting `origin`, a refused append is not Failed, or such a query's answer holding the world's rows is marked other than `external`, a compound, a join or an aggregate over it included, or a table taking appends is laid keyed other than by the store |
| VB-ORIGIN | The coordinator loop's tests | A translation of the gate input marked `external`; a verbatim copy, whole or held, of the world's text marked `model`, `loop` or `tool`; a whole-value copy marked other than its source's mark; a derived item, or a copy, with no `derived_from`; a verbatim mix holding the world's text marked other than `external`; an external tool's output marked other than `external`; an internal tool's verbatim copy of a handed text marked other than that text's mark; an internal tool offered to the model; a `derived_from` naming a record the coordinator loop did not hand the process; a value matching two handed items marked other than the less trusted; a whole object or array handed and written back unchanged marked other than its source's mark; an external tool's untranslated answer, or a named query's untranslated answer marked `external`, looked up or selecting a `state_output` row, a translated one looked up on its raw text, or an internal tool's answer, or a named query's answer holding no outside text, left unlooked-up for its mark |
| VB-TRIPWIRE | The tripwire's tests | A risky word whose STE verbs are all missing passes unheld, the tripwire reads the STE alone, a text read before any translation holding a risky word passes unheld, or a `held` record carries an STE the tripwire did not read |
| VB-TOOLS | The load's and the gate's tests | A load stands a tool whose bytes do not digest, the gate runs bytes it did not digest, a turn opens a script on the drive, or a laying stands a `tools` row with no `placement`, an internal tool listing an outside reach, a script row naming an internal tool and listing one, or `translate_returns` set on an internal tool |
| VB-TABLES | The laying's, the open's and the load's tests | A schema declaring some of the eight vocabulary tables but not all, or one with other columns or another column's `required` flag, is laid or opens; a schema declaring no `routes` is laid under a frame asking for them, or a serving load stands one or a `routes` with no row; a save point leaves one out; or a load, a restore's included, stands rows that fail a check of sections 1 (VB-ROUTE), 2, 3, 4 and 7; or an `install-tables` changes a row outside the nine tables, lands on a save point other than the next load's, publishes after a failed check, or lands a row before its `state.clear` |
| VB-QUERIES | The laying's, the store's and the load's tests | A row out of the columns above is laid, a name stands in the schema and in a row, a behaviour row naming neither is laid or one naming a row is refused, a row that writes, or reads what no query of the schema may read, proves, a serving load stands over a row that does not prove, an install publishes one, a refusal does not name its row, a loop's write or an append changes the table, or a load of a schema without the table differs from what it was |
| VB-TOOLS, returns | The match's tests | An external tool's return looked up on its raw text where its row translates returns, or sent through the adapter where it does not; a named query's answer marked `external` looked up on its raw text where its query translates returns, or sent through the adapter where it does not; a named query that does not state `translate_returns` translating its answer; a named query's answer holding no outside text sent through the adapter or left unlooked-up; an internal tool's output or a supervisory rule's answer sent through the adapter; a translated pass's first `match` record without `translation` or `translate_ns`, or another record carrying either; a pass that cannot translate, or reaches its token bound, ending other than NoMatch with no pair and `untranslated` |
| VB-TIME | A measurement of one internal match | None: a measured figure, reported |

## 11. Owning-document changes

**Written in the same pull request as this Spec:**

- `weaver-coordinator-Spec` section 6: its line "no safety classification exists here or is
  coming" now names the tripwire, and says it classifies nothing beyond holding a turn.
- Spec 02 section 0 and `weaver-coordinator-spu-ste100-contract` section 0: each says this
  Spec replaces the model-based binder for now, that the scheme stands, and that the
  election stands until the code act.
- The state-management README lists this Spec and the numbers Spec 09 reserves.
- `weaver-state-Spec` sections 3 and 4: the cut of 2026-12-11 stands for a loop's
  `write`, and an action row's append is apart from it, on the approval of 2026-12-16.
  Its durability passage says an append since the last save point is lost on an
  unclean stop and is not rebuilt.
- `weaver-coordinator-loop-contract` section 2.2, the `query` ask's declared-tables line:
  a loop's `write` still never lands in a declared table, and an action row's append
  does, so a query may read it.
- `weaver-admin-operator-contract` section 8.17, version 9's `held_turn` ask: a person's
  release or refusal of a held turn, with its state table, on the ruling of OPEN-3. Its
  section 8.18, version 9's `install_tables` ask, on the ruling of OPEN-10. Sections 2,
  4.1, 8, 8.2, 8.3, 8.7, 8.8, 8.10 and 9 there name them. The removal of the alias
  `seed` moves from version 9 to version 10 there (sections 2, 8, 8.12, 8.14 and 8.16),
  in `weaver-admin-Spec` sections 2 and 4 and in `weaver-admin-coordinator-contract`
  section 2, so version 9 carries this Spec's two asks and no change to `seed`. The
  named loops' code act moves it again, to version 11, so version 10 names the loop
  alone (`weaver-admin-operator-contract` section 8.9).

**Written in the pull request that made the turn a loop** (2026-12-16, VB-LOOP and
VB-ROUTE):

- `weaver-coordinator-loop-contract` section 2.5: version 7, its five asks, the loops by
  name and by source, the decode cap per loop, `carried` and `carry`, and the halt
  `"held"`. Sections 0, 2.2, 6, 8 and 10 there point to it.
- `weaver-trace-Spec` section 3: `turn.started`'s `source` and `loop`, `loop.ask`'s
  `translate_ns` and `script_ns`, `turn.path`'s `held` and `untranslated` for the asks
  with `rephrase` retired, `StopReason`'s `held`, and `state.clear` naming nine tables.
- `weaver-coordinator-gate-contract` section 2: the frame's `dialer_groups`, and the access
  rule the coordinator loop derives from `routes` and hands the gate.
- `weaver-gate-world-contract` sections 1 to 3: the route beside the access rule, a
  source with no route refused at accept, and the reply as the loop ends it.
- `weaver-admin-operator-contract` section 8.18: `install_tables` installs the nine
  tables.

**Written in the admin, coordinator loop and gate seam's pull request** (act S15-A, A2,
2026-12-16):

- `weaver-admin-Spec` sections 2, 3.0, 4 and 6: the root lines `release-turn`,
  `refuse-turn` and `install-tables`; `install-tables` answered as `install-state` and
  standing the second `Seeding` form; S3's fault cells writing a held turn's `Refused`
  first; `lay-schema` refusing a schema with no `routes` under a frame asking for them
  (version 9) and a query over an appended
  table that selects no `origin`, and, through the floor's parse, a schema with the nine
  tables out of shape or an append naming one; `install-state` running the save-time
  checks; `lay-schema`'s `routes` refusal under a frame asking for them, version 9's,
  and the serving inventory's moved to D1 (B4); `install-state` refusing its checks and
  an append's table's `origin` as `TablesRefused` (B4); several
  named loops with their caps, read on standard input; and the runbooks named for D1.
- `weaver-admin-coordinator-contract` section 3: the held turn's answer, the seventh
  exchange, with its state table; the stop, the unload and a fault writing a held
  turn's `Refused` before the close; and the tables form of the `Seeding` enter,
  naming its lineage and carrying no prompt, with its state table.
- `weaver-coordinator-Spec` sections 2.5, 6 and 6.1: a runner per laid loop with its state
  table, the turn under version 7, the tripwire only where a loop asks it, the nine
  tables read at load and the access rule derived from `routes` before the raise, and
  the tables-form run's clear and its read-back of its own writes alone.
- `weaver-types-Spec` sections 2 and 3 and `weaver-gate-Spec` section 3: the
  declaration's access rule retired in the code act that derives it, the peer's groups
  read with `SO_PEERGROUPS` into `PeerIdentity`, and the frame's `dialer_groups`.

**Written before the code act, in its own pull request**, so Weaver Web's held-turn
panel and WeaverAnalysis's reader can be written against it:

- `weaver-trace-Spec` sections 3, 5 and 11: the kinds `turn.path`, `match`,
  `state.clear` and `state.append` with their members, the turn rule for each, and the
  tee's floor for the two state records; `state.write`'s `origin` and `derived_from`
  before the cutover; and a tables-form `Seeding` load naming the save point it restored
  as `lineage`. The recorder's refusal of a `state.write` without `origin` lands with
  S15-D2, the code child that builds VB-ORIGIN and so makes the coordinator loop write
  `origin`, since until then the coordinator loop writes none and the refusal would
  refuse every write.
- `weaver-state-Spec` section 3: the rebuild follows a tables-form load's lineage, and
  the rebuild of a declared table from the record is written there when it lands.
- `weaver-admin-operator-contract` section 8.18: the tables-form run's `load` names its
  lineage.
- `weaver-coordinator-loop-contract` section 6, step 1: a replay sets aside the clock
  readings and elapsed times the two kinds carry, `match`'s `started_ns`, `script_ns`,
  `translate_ns` and a `turn_internal_ms` bound's value, and a `held` record's
  `deadline_ns` and `deadline_wall_ms`.
- `weaver-admin-operator-contract` section 8.17: the hold's records are `turn.path`'s
  states, and the time a caller shows is `deadline_wall_ms`.
- `weaver-trace-Spec-amendment` TRACE-REGISTRY and `weaver-coordinator-Spec-amendment`
  HARNESS-AUTHOR: a row for each of the four kinds.

**Written in the state seam's pull request** (act S15-A, A1, 2026-12-16):

- `weaver-state-Spec` sections 3 and 4: the nine tables' columns checked at open, no
  named append naming one of them, the named append's proof at open, the append landing
  with its record and the `append` ask's outcome, `state.clear` deleting the rows it
  names in one transaction with its event row, and the `tables` ask.
- `weaver-types-Spec` section 2.1: the schema file's grammar takes named appends beside
  named queries, as a table and its column bindings, never as free SQL, and a key of
  two columns, by addition. It also takes `translate_returns` on a named query, the
  file's key `translate-returns`, a boolean, `false` where the query does not state it
  (VB-TOOLS), on the operator's pick of 2026-12-16 at 16:38 UTC, and the parse's
  refusal of a schema that declares the nine tables out of shape. Weaver Web writes the
  schema file, so its half is the other seat's.
- `weaver-coordinator-state-contract` section 2: the `append` ask and the `tables` ask, the
  coordinator loop's read of the nine tables at load, each with its state table, and
  `state.clear` and `state.append` on the tee.

**Written in the retirements' pull request** (act S15-A, A3, 2026-12-16):

- `state-management-primitives-PRD` CLASS-4 and GATE-1, and every PRD clause
  conditional on the classifier binding: the lookup over the laid vocabulary stands
  where the classifier stood, gate input is never refused for conformance, and every
  source is declared to a loop. FLOW-4 stands, as section 1 reads it.
- `weaver-admin-Spec-amendment` and `weaver-types-Spec-amendment`, with
  `weaver-types-Spec`: the `state-management.ste100` election retired, admin's
  classifier serving plan with it, and a declaration naming the table refused.
- `weaver-spu-Spec-amendment` and `weaver-spu-Spec`: the `weaver-spu-ste100` checker
  bin retired. The STE LoRA adapter a `translate` ask uses stands.
- The clauses gated on the election: `Loops/ste-conversion-loop.md` 2.04 and its other
  election lines; in `weaver-coordinator-Spec-amendment` the classifier port, the input
  check and HARNESS-LEDGER's classifier rows, the mark coordinator keeping the refusal
  of 2026-11-02 (Q3) with no condition; the binding's rows in
  `weaver-state-Spec-amendment`, `weaver-trace-Spec-amendment` (the `ste100.result`
  kind retired there) and `weaver-gate-Spec-amendment`; Spec 06 RELOAD-CLASSIFY with
  its state table rows; and Spec 07 SCOPE. Spec 02 section 0 and
  `weaver-coordinator-spu-ste100-contract` section 0 say they are retired in the documents.

**Written in the channels and conversations pull request** (act S15-A, A4,
2026-12-16, on the operator's rulings of 18:42 and 18:43 UTC):

- `weaver-trace-Spec` section 3: `turn.started` carries `conversation` beside `source`
  and `loop`, and the thirty-fifth kind, `conversation.set`, records a channel's current
  conversation at each serving load's opening and at each change. Section 11: the tee
  carries `turn.started`'s three members and `conversation.set` whole under every
  election.
- `weaver-state-Spec` sections 3 and 4: the store table `turn`, landed with its
  `turn.started`; named queries read `turn`, `event`, `message` and `part`, a read of
  `part` marked `external`; a save point taken before `turn` restores with it empty.
  No row lands on a serving agent until the coordinator loop authors `turn.started`'s
  `conversation`, with `source` and `loop`: `source` and `loop` with version-6 routing
  (D1), `conversation` with the coordinator loop's side of the eighth exchange (D4b).
- `weaver-types-Spec` section 2.1: `turn` is a name the store holds for itself.
- `weaver-admin-Spec` sections 2, 3.0, 4 and 9, `weaver-admin-operator-contract`
  section 8.19 and `weaver-admin-coordinator-contract` section 3: the root line
  `set-conversation`, the territory's `conversations`, the enter's `conversations` and
  the eighth exchange.
- `weaver-coordinator-Spec` section 2.5: the coordinator loop holds each channel's
  conversation and writes it on `turn.started`.
- `weaver-coordinator-trace-contract` section 3: the coordinator loop authors
  `conversation.set`.

**Written in the remaining retirements' pull request** (act S15-A, A3b, 2026-12-16, on
the planning seat's rulings of that day on A3's nine items):

- `weaver-trace-PRD` section 3.1: the charter's table and count catch up to thirty-five
  kinds, `model.context`, the four kinds named above and `conversation.set` among them.
- Spec 02's body: the classifier's clauses retire in place, and what live documents
  cite stays, narrowed (scheme custody, structural template checks, the offer slot,
  the seed certificate, the input's shape refusal, the receipt barrier, the effective
  emission and the recall read path).
- The PRD, Specs 05 to 09, the foundation Spec, the charter and contract amendments,
  and the SPU, state, internal, adapter-binding and admin documents: the election's
  remaining clauses, classifier repair and the gate check retire, and tool returns
  cite VB-TOOLS.

**Written in the recall and marks pull request** (act S15-A, A3c, 2026-12-16), on the
planning seat's ruling of that day on recall and the operator's approval of 20:22 UTC
on marks:

- **Recall.** A loop reaches recent history by its `recall` ask, and a noun's history
  only through a behaviour row whose action is a named query receiving the noun (section
  3), the operator wiring either. The noun recall pair, its lane and request, its
  opening checks at filing and adoption, `weaver-internal::recall::query` and the
  internal amendment retire: the PRD READ-3 and its glossary row, Spec 02 RECALL, Spec
  05, Spec 08, `weaver-state-Spec-amendment` section 1 and STATE-ADOPT,
  `weaver-types-Spec-amendment` TYPES-PAIRS, `weaver-coordinator-Spec-amendment`,
  `contract-amendments.md` section 2, `charter-amendments.md` INTERNAL-RECALL and
  `weaver-internal-Spec-amendment`. The coordinator loop amendment's HARNESS-RECALL,
  which turns a checked read into the trace's recall record, stands.
- **Marks and plan steps are parked until after January**, not retired. Statement
  filings, the plan from bindings and Spec 08's binding list are parked with them, and
  HARNESS-MARKS keeps refusing every mark and plan effect until then (Spec 06 and Spec
  07 section 0, the foundation's FOUNDATION-OWNERS). A behaviour row's save is how an
  agent records a fact meanwhile (VB-SAVE).
- **A pair's statement is optional** meanwhile (Spec 05 PAIR-IDENTITY, PAIR-OPEN,
  PAIR-FILE and PAIR-READ). A pair that names no statement is filed with none, and a
  ReadPair's statement is null for it. It is in no statement read until statement
  filings come back, and the open-pairs read and the position reads still see it.

**Carried by the code act of step 3, which names each in its body:**

- `weaver-admin-operator-contract` section 8.16: what `SchemaRefused` names for
  `lay-schema`'s refusals of the nine tables out of shape and of an append naming one,
  and, if the code act's measure needs it, Install state's frame and row bounds. Weaver
  Web writes the schema file and meets the refusals, so its half is the other seat's,
  raised with it before the code act.
- The code that retires the `state-management.ste100` election, its checker bin and
  every code path gated on it, as the documents written in A3 (above) read, classifier
  repair's recall refusal with them (`RecallRequestRefusal` in `weaver-types`'s
  `state_flow/recall_refusal.rs` and `RefusalRecord::RecallRequest`).
- The code that A3c's documents (above) read: `PairLane::Recall`,
  `PairRequest::Recall` and `SortAct::Recall` retired in `weaver-types`, the trace and
  the store; `tool_pair.statement_id` nullable and its `lane` without `recall`, in
  `schema::DDL`, the state amendment's literal and their test together; the store's
  recall opening checks at filing and adoption (`recall_matches_statement`);
  PairStarted's, ReadPair's and `SortAct::Tool`'s statement optional;
  `PlanAct::InwardRecall` retired in `weaver-types` and the trace's plan payloads; and
  `weaver-internal`'s `recall` module with the coordinator loop's dependency on it and
  its manifest test's allowed set.
- `weaver-gate-Spec`: the script run from bytes in the call, digested on receipt, and a
  Withheld turn's answer that the gate releases nothing of.
- The code that writes the four kinds of `weaver-trace-Spec` section 3 named above,
  and the `origin` and `derived_from` of `state.write` and `state.append`.

**Written ahead of its code act** (2026-12-28, the lookup's rest, the negation and the
digests at load). No code reads a verb row yet, so no agent changes. The act that builds
the lookup carries these, each in its owning document:

- `weaver-trace-Spec` section 3: `load` gains the two groups of VB-DIGEST, as an
  optional member `tables` with `ontology` and `policy`, each an object of a table's
  name and its digest. `match` gains `negated`, `true` on a `no_match` whose pair a
  negation stopped and absent otherwise, and the cause `nothing_received`.
- `weaver-types-Spec` section 2.1: `rest` among the values of `receives`, and the check
  of VB-FILL.
- `weaver-coordinator-loop-contract` section 2.5, the `lookup` ask: a command's text as the
  person wrote it is among the texts a loop may hand it.
- `weaver-coordinator-Spec` section 6.1: the digests taken from the rows the load read.
