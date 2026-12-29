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
`crates/weaver-harness/tests/recorded_loops.rs` holds the Chat loop to the cases of the
/remember loop. Neither shows how a model does with it. That takes a live run.

## The Chat template

`chat/1` is the /remember loop (`docs/crates/weaver-harness/Loops/remember-loop.md`) with
a schema an agent can grow in. Beside that loop's tables it declares `working` for working
data, the eight vocabulary tables, and `queries`. They stand empty but for `queries`: a
schema is laid once, so a table left out can never be added.

### The /find command

`/find` is the first of the base tools: a verb, a noun and the rest. The loop runs a
prepared query and answers with its own text. It asks for no decode, so the model never
sees the line or the answer, and no later search finds them.

| Line | What it shows |
| --- | --- |
| `/find conversations` | The newest 15 conversations: number, date, exchanges, subject |
| `/find conversations before 9` | The 15 before number 9 |
| `/find conversations locker code` | The exchanges that hold the words, as `/remember` searches them, `yesterday`, `last week` and `since 2026-12-20` included |
| `/find conversation 3` | Conversation 3, as much as fits one answer |
| `/find conversation 3.15` | The same from its exchange 15 on |

- A conversation is one load of the agent. Its number is its place in the record, the
  oldest 1, and never changes.
- A mark of punctuation at the end of a line counts for nothing.
- What the model wrote before a closing `</think>` is left out, as Chat leaves it out of
  its answers.
- Any other line that begins with `/find` gets the list of these forms. So does one that
  begins with `/add`, `/change` or `/remove`, which are not built, so that the model
  never answers such a line as if it had kept something.
- `tools/find-check/` proves the command on a real agent.
