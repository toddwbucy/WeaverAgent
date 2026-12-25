# The bare harness baseline's driver

`drive.py` sends a coding benchmark's prompts through a loaded agent's gate, one task
per turn, and writes one reply line per task in the field names a stock llama-server
run's scorer reads. The baseline compares the two runs' replies on the same model.
Standard library alone; it links nothing of the agent and speaks only the gate's
one-line wire (`weaver-gate-world-contract`), as `deploy/turn.py` does.

## What the agent runs

- **The bare loop**, `loop-runner/library/bare.py` (`Loops/bare-loop.md`), laid through
  admin's `install-loop`, with **nothing seated**. Each turn then starts from an empty
  context, and the loop leads the request with an empty system message, as the model's
  template leads a conversation that carries none.
- **The declaration's tunables:** `temperature` 0 (argmax), `repetition-penalty` 1.0,
  `context-capacity` the stock run's context, and `max-tokens-per-turn` the stock run's
  `n_predict`. The driver cannot see the cap: it records `--budget` on every line, and
  the run's record holds the declaration.
- **Thinking off only.** The SPU's granite family has one generation opener, thinking
  off, so `send` refuses a configuration rendered with thinking on.

## The prompts file

One JSON line per configuration and task, as the stock run wrote it: `config`,
`task_id`, `thinking`, the `messages` it sent (exactly one `user` message), the rendered
`prompt`, its `prompt_sha256` and the server's `n_prompt`. `send` sends the user
message's text unchanged. `crates/weaver-spu/tests/granite_codebench.rs` checks, from
the same file, that the SPU renders the bare loop's delta as the server rendered the
prompt.

## Running it

The gate admits the gate-con account. That account cannot traverse a checkout in the
operator's home, so the source goes on standard input, and the prompts file and any
done file must be readable by it. The driver writes no file: the operator's shell
appends its standard output to the card's file.

**Before `send`, confirm that nothing is seated on the agent.** A seated prompt takes
the place of the empty system turn (`Loops/bare-loop.md` 2.03), so the prompt is no
longer the stock run's, and a reply line cannot show that. Ask admin's `read-prompt`
(`weaver-admin-operator-contract` section 8.12) and send only where it answers
`{"prompt":{"none":{}}}`: an `unkept` or `unknown` answer is not "none". In the run's
record each turn's `flush` then shows a `resident_after` of 0 (`Loops/bare-loop.md`
3.02).

```bash
sudo -n -u weaver-gatecon python3 -I - send <agent> --prompts <prompts.jsonl> \
    --config 1 --budget 1024 --card 0 --share 0/2 --done <replies.c1.card0.jsonl> \
    < tools/bare-baseline/drive.py >> <replies.c1.card0.jsonl>
```

- `--share K/M` keeps task i, in the configuration's file order, where i mod M is K:
  the stock run gave task i to card i mod 2. Each card's agent gets its own `send`.
- `--done FILE`, which may repeat, names reply files already written. Their tasks are
  not sent again, so a stopped run resumes with the same command. A file that does not
  exist yet is no error; one this account cannot read is refused. Task ids repeat across
  configurations, so every line of a done file must be of `--config`, or `send` refuses:
  keep one file per configuration and card, as the names above do. Each line must also
  carry `--budget` and its task's `prompt_sha256` in the prompts file, so a resume at
  another budget or after the prompts changed refuses before anything is sent. A line's
  `sent_sha256` is held to its task's text in the same way. A line without that member
  was written before the driver recorded it: the resume keeps it, does not send its task
  again, and counts such lines on standard error.
- `--context N` (default 8192): a task whose `n_prompt` plus `--budget` passes it is
  written unsent with reason `too_long`, as the stock run's client does, whatever its
  length; the gate's line bound refuses the run only for a task that would be sent.
- **Tasks that send the same text are named, and the run goes on.** Before the first
  send, `send` writes one warning on standard error for each group of tasks of the
  configuration with one text: over every share and the tasks already done, leaving out
  those written unsent. The exit status does not change. "Joining a line to its turn"
  below says what such tasks cost a reader.
- A text with no UTF-8 form, a lone surrogate from a JSON escape, refuses with status 2
  before anything is sent. The texts of every share are compared, so one in another
  share's task refuses this one too. A `too_long` task's text is never sent and not
  read for this, so it refuses nothing.
- A task that two done lines name, in one file or in two, is not sent, and is named in a
  warning on standard error: `merge` refuses a task named twice.
- `--bound SECONDS`: a turn that does not answer in time stops the run with status 3,
  and its task has no line. The bound holds the whole turn, from the connect to the
  answer's last byte, so an answer that trickles in cannot outlast it. The default is
  120 seconds for the prompt's read plus the budget at 2 tokens a second: 632 seconds at
  budget 1024, 760 at 1280. No decode speed of the agent on its machine is measured yet,
  so that floor is stated rather than measured, set far under any card that holds the
  model so a turn past it is held, not slow. `send` names the bound it uses on standard
  error. The turn may still be running in the agent, so read the agent's state before
  resuming. A trace buffer held full stops turns this way
  (`weaver-admin-operator-contract` section 8.5.2).
- `--socket PATH` names the gate's socket in place of the one under the agent's
  coordination root. The tests use it.

Then merge the card files into the scorer's `replies.jsonl`:

```bash
python3 -I tools/bare-baseline/drive.py merge --prompts <prompts.jsonl> --config 1 \
    <replies.c1.card0.jsonl> <replies.c1.card1.jsonl> > <replies.jsonl>
```

`merge` refuses unless the files hold every task of the configuration exactly once,
each under a string `task_id`, every line carries one budget, a positive integer, and
each line's `prompt_sha256` is the prompts file's for its task. It carries `sent_sha256`
through, and refuses one that is not the sha256 of the task's text in the prompts file.
A line without the member passes as it is, never filled in, and `merge` counts such
lines on standard error.

## A reply line

Sorted keys, one object per line:

- `task_id`, `config`, `card`, `budget`, and the prompts file's `prompt_sha256`.
- `sent_sha256`: the sha256, in lowercase hex, of the text sent, over its UTF-8 bytes.
  It is null on a `too_long` line, whose text was not sent, and absent only from a line
  written before the driver recorded it. It is not `prompt_sha256`, which is copied from
  the prompts file and is of the rendered prompt.
- `content`: the gate's `answered` text. `answer` is the same text, since thinking is
  off. `thinking_chars` is 0.
- `reason`: null for an answer that reached the model's own end; `stop_limit` where the
  gate says `finish` `length`; `stop_capacity` where it says `capacity`; `empty` for an
  answer of white space alone; `too_long` for a task not sent; `gate_ended` where the
  loop answered nothing; and `gate_unreadable` where the gate's answer was not a close
  the driver reads, its bytes kept in `gate` as `raw`.
- `stop_type` (`eos`, `limit`, `capacity`, or null where nothing was answered),
  `truncated` (the gate named a `finish`), and `failed`: true where there is no answer
  to score.
- `gate`: the gate's close without its text (`kind`, `run`, `turn`, and `finish` or
  `reason` where present); on a `gate_unreadable` line `raw`, with `run` and `turn` each
  where the answer named it as text; and null on a `too_long` one.
- `wall_seconds`: from the connect to the answer, as the driver measured it.

The stock run's scorer reads `task_id`, `answer` and `reason`. A cut answer is scored
from what it holds. An empty answer scores as no reply.

## Joining a line to its turn

**The join is `gate.run` and `gate.turn`**: they are the `run` and `turn` of the turn's
own events in that agent's record. **The digest is the check**: the harness records the
text it was sent, unchanged and whole, as `request` on the turn's `turn.started`
(`weaver-trace-Spec` section 3), and the sha256 of its UTF-8 bytes is the line's
`sent_sha256`.

| What came of the task | Its line | `gate` |
|---|---|---|
| an `answered` or `ended` close | yes | holds `run` and `turn`, and `send` warns where it does not |
| an answer the driver cannot read | yes, `gate_unreadable` | holds `raw`, and `run` and `turn` where the answer named them |
| not sent, too long | yes, `too_long` | null: it has no turn |
| a `stopped` close | none | none; standard error holds the close, with any `run` and `turn` |
| a `refused` close | none | none; it has no turn |
| past `--bound`, or the connection closed or failed with no answer | none | none; a turn may have run |
| the gate was not reached | none | none; it has no turn |

**A close that names no `run` and `turn` as text still gets its line**, since its answer
is one to score. `send` names each such task on standard error as its line is written,
and counts them when the run ends, however it ends. The gate names both in every
`answered` and `ended` close, so the warning means that the agent has changed.

A turn that no line names by `run` and `turn` is joined by its text alone, among the
turns of one configuration's sends. There, and only there, two tasks with one text cannot
be told apart, and `send` names such tasks before it sends. One task can also have more
than one such turn, since a resume sends a task without a line again. The unload's own
turn matches no task: its text is the harness's.

## Exit status

- 0: every task of the share has its line.
- 1: the gate cannot be reached or closes without an answer; or it answers with a line
  the driver cannot read, whose task gets its `gate_unreadable` line first, since its
  turn ran.
- 2: a usage or input error, before anything is sent: a file that is not UTF-8 or not
  JSON lines among them.
- 3: a turn passes `--bound`.
- 4: the agent stops or refuses a turn (a `stopped` or `refused` close, named on
  standard error). That task gets no line, so a resume sends it again; the close stands
  in the agent's record.

Lines already written stand in every case.

## Tests

```bash
python3 -I -B tools/bare-baseline/test_drive.py
```

They run `drive.py` as invoked against a stub gate, a Unix socket in a private
temporary folder. They need no agent and reach no privileged program.
