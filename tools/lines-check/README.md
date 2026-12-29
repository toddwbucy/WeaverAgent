# The check of the lines that add, change, remove and find

`check.py` sends an agent a fixed list of lines that keep notes and working things, and
judges what the agent answered, what its record holds and what its save points hold. It
speaks only the gate's one-line wire, as `deploy/turn.py` does. Standard library alone.

## The lines

- **lines**: in one load, notes added, listed, searched, opened, changed and removed,
  with a removed note's number not given again; working things added, added again (which
  is refused), changed and removed; a change and a removal of what is not there; lines
  that get the forms of their verb; and last the forms of `/find`.
- **again**: in the next load, those forms of `/find` alone. Each must answer as before.
- **lost**: one `/add note`, then a forced stop.
- **after**: in the next load, what stands.

## Run it

Use a new agent, so that its notes are numbered from 1 and no other row stands. It needs
the Chat template's schema, rows and loop (`templates/chat/1/`), laid as
`deploy/HowToDeployANewAgent.md` describes. An unload takes a save point and the next
load restores the latest one.

The gate admits by the dialer's uid. For an agent `deploy/create-agent.sh` lays that is
the gate-con account, which cannot traverse a checkout in the operator's home, so the
source goes on standard input. `AGENT` is the agent's name.

1. Load the agent (`weaver-admin load AGENT`, from a root shell).
2. `sudo -n -u weaver-gatecon python3 -I - lines AGENT < tools/lines-check/check.py > lines.jsonl`
3. `weaver-admin unload AGENT`, then `weaver-admin load AGENT`.
4. The same command, with `again` and `> again.jsonl`.
5. `weaver-admin unload AGENT`. The save point it publishes is `BEFORE`. Then
   `weaver-admin load AGENT`.
6. The same command, with `lost` and `> lost.jsonl`.
7. Stop the agent so that it takes no save point: `systemctl stop weaver-AGENT.scope`,
   from a root shell. `unload` and `force-unload` both save, so neither does this.
8. `weaver-admin load AGENT`, then the same command with `after` and `> after.jsonl`.
9. `weaver-admin unload AGENT`. The save point it publishes is `AFTER`.
10. `cat lines.jsonl again.jsonl lost.jsonl after.jsonl > replies.jsonl`
11. `python3 -I tools/lines-check/check.py judge --trace TRACE... --replies replies.jsonl
    --store BEFORE --store AFTER`

`TRACE` is one or more files of the agent's trace, one JSON event a line, each the
agent's own lines or a run's file from Weaver Web's store as it stands there. They cover
all four loads. The trace must carry the events' payloads.

`BEFORE` and `AFTER` are files of the territory's `save-points/`, which the access group
reads. The judge reads them as they stand: the stamp, the check and the store's image. It
refuses a file whose check does not hold. It can be given one, or none, and then judges
less.

If a phase stops part way, the judge refuses its file. Start again with a new agent.
`--bound SECONDS` (900 by default) bounds one turn, and `--socket PATH` names the gate's
socket.

## What the judge says

For each line, five things:

- **reply**: the whole text, compared letter for letter. A day is the one of the write's
  own record.
- **asks**: the turn's `loop.ask` events: the queries with their parameters and the
  writes with their values and what came of them, in order, and nothing else.
- **quiet**: no `model.request`, `model.output`, `message.user` or `state.write`.
- **record**: a write that landed has one `state.append`, `state.change` or
  `state.remove` before its `loop.ask`, naming the table and the write, with the values,
  and with the old row for a change or a removal. Its origin is `external`, the mark of
  words that a dialer other than the operator's own account sent. The `loop.ask` names it in `written`.
  A line that writes nothing has none, the refused add among them.
- **closed**: `turn.closed` is clean and its `reply_text` is the reply.

Then, for each save point, that the `notes` and `working` tables hold exactly the rows
the lines should leave.

## The known limit

What is written is kept at the next save. So the note of `lost` is in the record and is
not in the store after the crash. The judge says so, and this is not a fault. It fails
if a save point holds the note, or if the record does not.

## Not sent live

A query that does not run, a write whose end is not known, and a write that is not laid
cannot be asked of a live agent on demand. Nor are the longest texts, or more places or
things than a query gives, sent here. The loop's recorded cases
(`crates/weaver-coordinator/tests/recorded_loops.rs`) and the store's tests hold them.

A turn whose request is not in the trace is `NOT READABLE`, since nothing then shows
which text it was asked.

| Exit | Meaning |
| --- | --- |
| 0 | every expected thing holds |
| 1 | one fails, or the gate could not be reached or read |
| 2 | a usage or input error: a partial replies file, a turn the trace does not hold whole, a trace with no `loop.ask`, a save point that cannot be read |
| 3 | something was not readable (a digest, a missing payload), or no answer within the bound |
| 4 | the agent stopped or refused a turn |

## Tests

    python3 -I -B tools/lines-check/test_check.py
