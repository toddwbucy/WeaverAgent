# The check of /find

`check.py` holds two short conversations and the lines of `/find`, and judges what an
agent answers them. It speaks only the gate's one-line wire, as `deploy/turn.py` does.
Standard library alone.

## The lines

- **talk 1**: six facts, told in one load.
- **talk 2**: three facts, told in the next load.
- **find**: in a third load, every form of `/find conversations` and
  `/find conversation`, the refusals, the lines that get the forms of their verb, and last the
  plain list again. The forms that keep notes and working things are
  `tools/lines-check/`'s.

## Run it

Use a new agent, so that conversation 1 is talk 1 and conversation 2 is talk 2 and there
is no other. It needs the Chat template's schema, rows and loop (`templates/chat/1/`),
laid as `deploy/HowToDeployANewAgent.md` describes. Each phase starts from a new load,
since a load is a conversation. The unload takes a save point and the next load restores
it, so the record stays.

The gate admits by the dialer's uid. For an agent `deploy/create-agent.sh` lays that is
the gate-con account, which cannot traverse a checkout in the operator's home, so the
source goes on standard input. `AGENT` is the agent's name.

1. Load the agent (`weaver-admin load AGENT`, from a root shell).
2. `sudo -n -u weaver-gatecon python3 -I - talk 1 AGENT < tools/find-check/check.py > talk1.jsonl`
3. `weaver-admin unload AGENT`, then `weaver-admin load AGENT`.
4. The same command as step 2, with `talk 2` and `> talk2.jsonl`.
5. `weaver-admin unload AGENT`, then `weaver-admin load AGENT`.
6. The same command, with `find` in place of `talk 1` and `> find.jsonl`.
7. `weaver-admin unload AGENT`.
8. `cat talk1.jsonl talk2.jsonl find.jsonl > replies.jsonl`
9. `python3 -I tools/find-check/check.py judge --trace TRACE... --replies replies.jsonl`

`TRACE` is one or more files of the agent's trace, one JSON event a line, each the agent's
own lines or a run's file from Weaver Web's store as it stands there. They cover all
three loads. The trace must carry the events' payloads.

If a phase stops part way, the judge refuses its file. Start again with a new agent.
`--bound SECONDS` (900 by default) bounds one turn, and `--socket PATH` names the gate's
socket.

## What the judge says

For each talk line, that its turn is an exchange (a `message.user` and a `loop.ask`).

For each line of `find`, four things:

- **reply**: what the design says for the talk that was sent. The lists and sentences are
  compared whole. An opened conversation and a search are held to their headers and to the
  person's lines in order: the model's own answers are not known, so they are not judged.
  For the same reason an opening that stops early and says where the rest is passes: the
  12000 byte bound is held by the loop's recorded cases.
- **asks**: the turn's `loop.ask` queries, with their parameters, and no other query, and
  no ask that decodes, flushes or recalls.
- **quiet**: no `model.request`, `model.output`, `message.user` or `state.write`.
- **closed**: `turn.closed` is clean and its `reply_text` is the reply.

The last list must be the first one again, so the searches and refusals changed nothing.

A search counts on each word standing in the person's lines alone. Where the model's
answer to another line repeats a searched word, the search finds that exchange too and
the line fails: read the reply before taking that for a fault.

Not sent: a query that does not run, and a conversation date that is not known. A live
agent cannot be made to give either; the loop's recorded cases hold them
(`crates/weaver-coordinator/tests/recorded_loops.rs`).

A turn whose request is not in the trace is `NOT READABLE`, since nothing then shows which
text it was asked.

| Exit | Meaning |
| --- | --- |
| 0 | every expected thing holds |
| 1 | one fails, or the gate could not be reached or read |
| 2 | a usage or input error: a partial replies file, a turn the trace does not hold whole, a trace with no `loop.ask` |
| 3 | something was not readable (a digest, a missing payload), or no answer within the bound |
| 4 | the agent stopped or refused a turn |

## Tests

    python3 -I -B tools/find-check/test_check.py
