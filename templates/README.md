# Agent templates

A template is everything a new agent starts with that does not belong to one machine: its
schema, its queries, its loop, its starting prompt and its settings, held as one set that
is known to fit. The operator approved the Chat template on 2026-12-28. No agent in this
repository reads this directory. An operator lays a template's parts through admin, and
Weaver Web holds a copy of the folder and offers it when an agent is made.

## The form

`templates/<name>/<version>/` holds plain files, and `template.toml` lists the others:

| File | Holds | Reaches the agent by |
| --- | --- | --- |
| `template.toml` | The name, the version, each file's sha256, the loop's name and decode cap, the settings | It is not laid |
| `schema.toml` | The tables, and the few queries that never change | `lay_schema`, once, as the file's bytes |
| `queries.toml` | The queries held as rows | `install_state` at the start, `install_tables` after |
| `loop.py` | The loop, one file | `install_loop`, with `[loop]`'s name and cap |
| `prompt.md` | The starting prompt, every byte of it, with no line feed at its end | `install_state` |

- **The sha256 of `template.toml` names the whole set**, since the list names every other
  file by its own. A copy whose digests all match is that version unchanged.
- **A released version never changes.** A version is released when a release of Weaver Web
  carries it. From then a correction is the next version, in a folder of its own. Until
  then the version may change, and its digest with it. The fit test holds the digest of
  each. **Chat 1 is not released yet.**
- **What belongs to a machine is not in it**: the model, the adapter, the devices, the
  uids and the routes. A route in `routes` names the loop by `[loop]`'s name.
- **`starts` and `connector`** say what wakes the agent, and through what.

## What an install carries

The first `install_state` carries the prompt, and one entry for each table of
`state-management-spec-15` section 8 the schema declares. For the Chat template:

- `routes`: at least one rule, whose `loop` is `chat`;
- `queries`: each `[[query]]` of `queries.toml` as one row of the same members, with
  `approved_by` and `approved_at` added. `sql` is the string a TOML reader answers;
- the eight vocabulary tables: an empty list each.

`tools/template-install/frame.py` makes that install for an operator at the machine.

## The settings

`context-capacity` is the context in tokens, which `deploy/create-agent.sh` takes as
`--context-capacity`. `reply-tokens` is the most tokens of one reply. Give it as
`--reply-tokens`. Without it that script writes 4096, which is not the template's reply
length.

## The fit test

`crates/weaver-state/src/engine/sqlite/laid/tests/templates.rs` runs over every folder
here. The digests match, the schema parses, every query proves in the store as a load
proves it, the loop asks only for queries that stand, with exactly their parameters, the
rows and the prompt pass the rules admin lays by, and the reply fits the context.
`crates/weaver-coordinator/tests/recorded_loops.rs` holds the Chat loop to the cases of the
/remember loop. Neither shows how a model does with it. That takes a live run.

## The Chat template

`chat/1` is the /remember loop (`docs/crates/weaver-coordinator/Loops/remember-loop.md`) with
a schema an agent can grow in. Beside that loop's tables it declares `working` for working
data, `exchange` for what crossed the gate, the eight vocabulary tables, and `queries`.
They stand empty but for `queries`: a schema is laid once, so a table left out can never
be added.

### What crossed the gate

`exchange` holds one row for each line of the trace that carries an exchange ID
(`weaver-trace-Spec` section 3), on the operator's approval of 2026-12-29 of the gate
table. Six rules of the schema write the rows as the lines land, so no loop does it and
the gate has no part in it:

| The line | Its row says |
| --- | --- |
| `turn.started` | a message came in: its turn, and the conversation and the person it named |
| `refusal` | a line came in and was refused, and opened no turn |
| `turn.closed` | the turn ended, `clean` or `stopped`, and its reply goes to the gate |
| `reply.ended` | the reply is `delivered`, on the world's word, or its send `failed` |
| `tool.call.started` | a call went out: its turn and its tool |
| `tool.call.completed` | the call ended: `result`, `refused`, `errored` or `killed` |

- **The question `exchanges` puts the rows with one ID together**, the newest first. No
  line of Chat asks it.
- **A pair that is not whole says "not known".** Nothing is sent again for it.
- A line that carries no ID crossed nothing and leaves no row: a call that was never sent,
  and the turn at an unload that nobody asked for.
- **After each turn the coordinator loop asks state what the rules wrote**, and records it
  as `state.filtered`. The next message waits for that answer, two seconds at most.
- After a crash the table is as the last save point held it. The trace holds the rest.
- **In a talk that is played on, the end of the last kept reply is not known**: its line
  stands after the close of its turn, where the kept part ends.
- **A request's row names the person who sent the message**, as the client named them, and
  `exchanges` answers it beside the run and the turn. State holds them nowhere else.

### The lines Chat answers itself

`/find`, `/add`, `/change` and `/remove` are the first of the base tools: a verb, a noun
and the rest. The loop runs a prepared query or one of the schema's writes and answers
with its own text. It asks for no decode, so the model never sees the line or the
answer, and no later search of the conversations finds them.

| Line | What it does |
| --- | --- |
| `/find conversations` | Shows the newest 15 conversations: number, date, exchanges, subject |
| `/find conversations before 9` | Shows the 15 before number 9 |
| `/find conversations locker code` | Shows the exchanges that hold the words, as `/remember` searches them, `yesterday`, `last week` and `since 2026-12-20` included |
| `/find conversation 3` | Shows conversation 3, as much as fits one answer |
| `/find conversation 3.15` | The same from its exchange 15 on |
| `/find notes` | Shows the newest 15 notes: number, date, beginning |
| `/find notes before 30` | Shows the 15 before number 30 |
| `/find notes locker code` | Shows the notes that hold the words, 6 at most |
| `/find note 7` | Shows note 7 whole |
| `/add note The locker code is 7194.` | Keeps a note, and answers with its number |
| `/change note 7 The locker code is 7195.` | Gives note 7 another text, and shows the old and the new |
| `/remove note 7` | Takes note 7 out, and shows what it said |
| `/find working` | Shows the places of the working data, and how many things each holds |
| `/find working inventory` | Shows what one place holds |
| `/add working inventory, lamp, 2, brass` | Adds a thing to a place. A thing that is there is left as it is |
| `/change working inventory, lamp, 3` | Gives a thing another amount or value |
| `/remove working inventory, lamp` | Takes a thing out of a place |

- **What is written is kept at the next save, which is at the unload. A crash before
  that loses it.**
- A working line's parts are split at commas: the place, the name, then an amount where
  the third part is a whole number, and the value, which is all that follows and may
  hold commas. A part a change leaves out stays as it was. A place and a name are at
  most 200 characters each, and are matched exactly.
- A removed note's number is not given again.
- A conversation is one load of the agent. Its number is its place in the record, the
  oldest 1, and never changes.
- A mark of punctuation at the end of a `find` or `remove` line counts for nothing. An
  `add` or `change` line keeps the last full stop of a note or a value, and drops that of
  a place or a name.
- What the model wrote before a closing `</think>` is left out of a conversation, as
  Chat leaves it out of its answers.
- Any other line that begins with one of the four verbs gets the forms of that verb, so
  that the model never answers such a line as if it had kept something. `/find` alone
  gets the forms of all four.
- `tools/find-check/` proves the lines on conversations on a real agent, and
  `tools/lines-check/` the others.
