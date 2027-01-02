# The operational ontology of WeaverAgent

**Status:** MERGED.
**Version:** 0.1 **Date filed:** 2026-12-28 **Document ID:** operational-ontology
**Parent:** state-management-primitives-PRD
**Landing PR:** #938

## 1. What this document is

This document states the operational ontology of WeaverAgent and the reason for each
choice in it. An ontology that appears only by example cannot be bounded, so it is
stated once, here. `state-management-spec-15` states the tables and their checks. Where
the two differ on a table, Spec 15 governs. Where they differ on what belongs in the
ontology, this document governs.

Nobody has to accept this ontology, and a different one would work in WeaverAgent. This
is the one we set up. The reasons are what tell a later reader if a new verb or noun
kind belongs.

A sentence that opens with "Proposed:" is not ruled. What is not built says so. The
document describes the build of 2026-12-28.

## 2. What it is and is not

**The operational ontology is the operator's written list of the acts that language can
reach in one agent.** A verb and a noun kind name each act. The acts are of two sorts:
tools the operator makes available from outside, and functions the operator sets up
inside, which the agent runs by itself on outside input or on model output.

```graph
node: operational-ontology
kind: term
```

**The operator writes or grants everything the agent can do. The pairs are how language
reaches the prepared acts. Pairs for everything stays the aim** (ruled 2026-12-28).

Three things act today without a pair, each written or granted by the operator:

- a loop asks for what its code names: an installed query by its name, a keyed entry it
  reads or writes, or the recent events of the record,
- a trace rule copies facts into a table (`state-management-spec-16`),
- the model's own tool call reaches the shell or shell-con's two tools, which run
  Python and write a file, where the declaration elects them.

The ontology is:

- **Written by a person** and laid by an install.
- **Closed to language.** Beside the three above, an act that language triggers does not
  exist without a row.
- **Fixed while the agent runs.** The agent uses it and cannot change it.
- **Held in the agent's state**, beside the agent's memory. The model holds nothing
  between passes.
- **Small.** It has one level of kinds, no inheritance and no reasoner.

The ontology is not:

- **A description of the world** or of an organization. It describes one agent.
- **The agent's memory.** Memory is what the agent gathers as it runs. The ontology is
  the list of acts over it.
- **A property of the model.** The same weights behind two sets of rows are two agents
  that can do different things.
- **A governance layer.** The supervisory rules are separate, and use the pairs in their
  conditions.
- **A necessity.** Another ontology would run on the same mechanism.

## 3. The mechanism and the choice

The mechanism belongs to WeaverAgent and serves any ontology loaded into it: tables in
the agent's state, a key on verb and noun kind, and checks when the tables are laid and
again at each load. The key gives one row per pair on a side. The checks refuse a noun
that fits two kinds, a row that names a missing query, and rows that chain in a circle.
Spec 15 states them all.

A row does one of five things: it asks a query, saves, appends, runs a script or stops.
Each side has its own row for a pair, so one pair may do different things when it comes
from a person, from the model or from state.

The choice is the content of those tables.

| Choice | Reason |
| --- | --- |
| Verbs come from ASD-STE100 | The list was not invented for the agent. Verbs kept close to the standard let the model's base training carry them |
| Noun kinds come from the tool list | A kind earns its place only when a provided act works on it (section 6) |
| A person writes and approves each query | The model never writes SQL. A new query is a new row |
| A person writes each frame | The sentence that hands the rows to the model shapes the answer as much as the query does. It is the column `frame` of `queries` |
| Rows change only at an install | What the agent can do is the operator's decision, and a save point keeps memory and vocabulary together |

The checks hold a table's shape and not these reasons: no check asks that a verb is in
the standard, or that a noun kind has an act. Section 6 leaves that to a
person. Since a save point keeps both together, a restore brings back the rows of its
own day.

**Which tables are which** (ruled 2026-12-28):

| Table | What it holds | Part |
| --- | --- | --- |
| `vocabulary` | Verbs, noun kinds and names | Ontology |
| `gate_input` | What a pair does when a person says it | Ontology |
| `model_output` | What a pair does when the model says it | Ontology |
| `state_output` | What a pair does when state answers with it | Ontology |
| `queries` | Prepared queries, each approved by a person | Ontology |
| `tools` | Approved scripts | Ontology |
| `supervisory` | Rules over two or three sides together | Policy over it |
| `risky_words` | Words that hold a turn for a person | Policy over it |
| `settings` | Limits of a turn | Policy over it |

`routes` says which loop serves which caller. It is outside both.

## 4. The parts of a sentence

The example is "Examine your memory for dog".

| Part | What it names | What bounds it | In the example |
| --- | --- | --- | --- |
| Verb | The act | The STE lexicon, and it acts only where a row exists | examine |
| Noun kind | What the act works on | The operator's tool list | memory |
| Subject | The open value of the prepared query | The query declares the parameter. Its value is open | dog |

The verb and the noun kind select one row. The subject completes the query that the row
names. The row is ontology and the subject's value is data.

**The lexicon and the ontology are different sets.** The lexicon is the words the agent
may use. The ontology is the smaller set of pairs that have rows. A verb with no row
does nothing.

```graph
node: operational-lexicon
kind: term
```

**The subject reaches the query as a bound value and never as query text**, so no word
of a person or of the model changes what a query does.

Designed and not built, for Spec 15's next version, which will state each:

- **The subject.** Spec 15's lookup drops the words that follow the noun. They become
  the subject.
- **Several parameters.** A row fills a query's parameters by name, from one fixed list
  that the install checks.
- **Negation** (ruled 2026-12-28). A verb with not, never or cannot in front of it does
  nothing. By the rule as it stands, "Do not examine your memory" finds the same pair as
  "Examine your memory". This is built before any verb row can act.

## 5. One turn

The prompt the model gets is not the prompt the person sent. The agent's state is asked
first, and what came back goes to the model with the question.

1. A request reaches the agent: examine your memory for dog. Today a person types it as
   `/remember dog`, or in those words at the start of the line.
2. Examine and memory select one row.
3. The row names a query that a person wrote. Dog fills its parameter.
4. State runs the query and returns rows.
5. The rows and the person's question are put together under the query's frame.
6. The model reads that and answers.
7. The trace records what was asked, which query ran, what came back and what the model
   was shown.

Step 2 is the part not built. `/remember` goes from step 1 to step 3: its loop matches
the words of the command itself and names the query.

When `/remember` finds nothing, or its search does not run, the agent's program answers
and the model is not asked. A model that is not asked cannot invent.

The same words select the same prepared query every time, and the trace shows why. The
trace shows that rows were in front of the model. It cannot show that the model used
them.

## 6. The rule for a new kind or pair

- **A noun kind exists only when an act the operator provides takes it as its object.**
- **A pair exists only when a row exists for it.**
- **Rows change only by an install, while the agent is down.**
- Proposed: a new kind names the tool or function it serves before it is installed, and
  this document gains its entry and its reason in the same change. A kind that cannot
  name its act is refused.

Two limits stand together (ruled 2026-12-28). The database limits what the agent can
reach. This document keeps the idea itself from growing out of control, since a key
stops a duplicate row and does not stop a fortieth noun kind.

## 7. The election as it stands on 2026-12-28

**No agent has a verb row.** The election in full is therefore the lexicon, the tables
that will hold the rows, and the prepared queries of the Chat template, version 1:

| Query | What it finds |
| --- | --- |
| `search_said` | What was said in any conversation |
| `search_notes` | The agent's own notes |
| `working_in` | What is in one place, such as an inventory |
| `ste_pairs_with` | A text and its STE form |

The template's loop asks `search_said` and no other. Its schema holds two more queries,
which an install cannot change: `entry`, the value under one key, and `query_for`,
which finds a query's row from a verb and a noun kind.

One entry per tool is owed here when the first verb rows are written: the verb, the noun
kind, the subjects, what the row does, the frame and the side it serves.

What is built:

- The vocabulary, behaviour and queries tables are laid and checked at install. Nothing
  looks up a verb in a turn.
- `/remember` runs a prepared query. Its tests pass, and it has not run with a real
  model.

## 8. Who chooses the words

The rows stay the same while the chooser of the words changes, in three stages. The
order is ruled: simple first, then training.

1. **A person types a slash command**, which calls a loop from outside. The build stands
   here.
2. **The model reaches the same rows without training.** Two paths are open: the model's
   own tool calls, or a lookup on the intent the model states in words.
3. **A trained model uses the verbs reliably.** Judged traces give the training data.

## 9. What is not settled

Nothing here is measured. No agent has looked up a verb in a live turn, so this document
states a design and its reasons, and claims no result.

- **Identity.** Is the ontology part of the agent's declared identity? If one verb is
  installed and nothing else changes, is it the same agent? Each load is to name the
  verb and policy tables by digest, which is not built.
- **The empty return in a question.** What the frame says when a person asked a question
  and nothing came back.
- **Stage two.** Does a model find the right pair better by its own tool calls or by the
  lookup on its words? One run of each over the same questions would settle it.
- **The lookup on plain speech.** How often does it pick the wrong pair? A set of marked
  turns from real use would settle it.
- **Senses.** 29 approved verbs have more than one meaning under one key
  ([the candidate dictionary v0.6][verbs], E4).

## 10. The rulings it rests on

| Date | Ruling |
| --- | --- |
| 2026-10-15 | The verbs stay as close to the STE standard as possible, so the model relies on its base training |
| 2026-10-15 | The decision lives in the schema, not in the classifier |
| 2026-12-24 | The model emits the question and not the SQL. The variables are filled after its output and the prepared query runs |
| 2026-12-28 | The ontology gets one document that states it and its reasoning |
| 2026-12-28 | Nobody has to accept this ontology, and a different one would work |
| 2026-12-28 | The operator's tools and functions bound the nouns |
| 2026-12-28 | The rows and the question go to the model together, framed as what the agent knows from its memory |
| 2026-12-28 | It is the agent's state. The model is not the agent |
| 2026-12-28 | The operator writes or grants everything the agent can do. The pairs are how language reaches the prepared acts. Pairs for everything stays the aim |
| 2026-12-28 | A verb with not, never or cannot in front of it does nothing, built before any verb row can act |
| 2026-12-28 | The ontology is `vocabulary`, the three side tables, `queries` and `tools`. `supervisory`, `risky_words` and `settings` are policy over it |
| 2026-12-28 | Each prepared query may carry its own frame, one optional column of `queries` |
| 2026-12-28 | The database's limits and this document's rule stand together |
| 2026-12-28 | Simple first: the ontology is tied to the tool list, then the model is trained to call the words |

[verbs]: https://github.com/toddwbucy/WeaverAgent/blob/ff9ee580688327e0417eb40494fad0d4fb40caaf/docs/project/candidate-ste100-verb-dictionary-v0_6.md
