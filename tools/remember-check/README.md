# The remember loop's check

`check.py` holds one fixed conversation and judges how an agent answers from it. It
speaks only the gate's one-line wire, as `deploy/turn.py` does. Standard library alone.

## The conversation

- **talk**: 40 turns. Eight facts are told in the first ten turns, ordinary talk
  follows, and turn 25 changes one fact.
- **plain**: the eight questions in plain words.
- **remember**: the eight with `/remember`, every second one in the
  `Examine your memory for` form, then two things that were never said.

## Run it

Use a new agent, so that the record holds nothing but this run. It needs the schema
`docs/crates/weaver-coordinator/Loops/remember-schema.toml` and the loop
`loop-runner/library/remember.py`, laid as `deploy/HowToDeployANewAgent.md` describes
(`lay-schema`, `install-loop`). Each phase starts from a new load, so that no phase
answers from the context of the one before. The unload takes a save point and the next
load restores it, so the record stays.

The gate admits by the dialer's uid. For an agent `deploy/create-agent.sh` lays that is
the gate-con account, which cannot traverse a checkout in the operator's home, so the
source goes on standard input. `AGENT` is the agent's name.

1. Load the agent (`weaver-admin load AGENT`, from a root shell).
2. `sudo -n -u weaver-gatecon python3 -I - talk AGENT < tools/remember-check/check.py > talk.jsonl`
3. `weaver-admin unload AGENT`, then `weaver-admin load AGENT`.
4. The same command as step 2, with `plain` and `> plain.jsonl`.
5. `weaver-admin unload AGENT`, then `weaver-admin load AGENT`.
6. The same command, with `remember` and `> remember.jsonl`.
7. `weaver-admin unload AGENT`.
8. `cat talk.jsonl plain.jsonl remember.jsonl > replies.jsonl`
9. `python3 -I tools/remember-check/check.py judge --trace TRACE... --replies replies.jsonl`

`TRACE` is one or more files of the agent's trace, one JSON event a line, each the agent's
own lines or a run's file from Weaver Web's store as it stands there. They cover the
plain and remember loads (and the talk load, if the talk lines are in the replies). The
trace must carry the events' payloads.

If a phase stops part way, the judge refuses its file. Start again with a new agent.
`--bound SECONDS` (900 by default) bounds one turn, and `--socket PATH` names the gate's
socket.

**The bare loop beside it.** Run the same steps on a second new agent that holds
`loop-runner/library/bare.py`, and judge with `--loop bare`.

**Across a session name.** Every load above has one session name. To show that the
search crosses it: with the agent unloaded, change `session` in the declaration, load, and
run `remember` once more to a new file. Judge that file beside the same `plain.jsonl`.
**Do not install the prompt again for it**: an install replaces all of state, so the search
would have nothing to find. The prompt is held by session name, so this load would seat
none, and a reply that differs may differ for that. The search's own answer does not
depend on it. This step has not been run live.

## What the judge says

For each `/remember` question, three answers: whether the search's answer in the turn's
`loop.ask` holds the fact, whether the turn's `message.user` holds it and stands before
the `model.request`, and whether the reply holds it. For the changed fact, the new value
is the one looked for. For a plain question, only the reply, and the expected answer is
no. For a thing never said, the loop's own ending passes. Where the search found rows,
the reply is printed and marked `READ`: a person decides whether it claims a fact. `READ`
does not change the exit status.

A fact is found as a whole word, in any letter case. A reply that names the fact in
order to deny it still counts as holding it.

`--loop bare` judges the same script run on the bare loop
(`loop-runner/library/bare.py`): no search, no fact in the prompt, none in the reply,
and both never-said replies marked `READ`. A search the bare loop asked fails, even where
the trace keeps only a digest of its answer.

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

    python3 -I -B tools/remember-check/test_check.py
