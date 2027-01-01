---
title: The loop
summary: the operator surface - the loop's file, the asks of its board, and everything the framework refuses to decide
version: v0.2
date: 2027-01-01
commit: unreleased
parent: WeaverTools Technical Documentation
---

# The loop

**Status:** technical documentation. Describes, decides nothing.

**Brought to what runs on 2027-01-01.** A loop is a Python file that the operator lays in
the agent's loop folder (the operator's ruling of 2026-11-29). The contract is
`docs/crates/contracts/weaver-coordinator-loop-contract.md`, and where this page and it
differ, the contract holds. The two forms that this page described before, a loop
compiled into the worker and a worker with Python inside it, are both gone.

**Rough draft, first pass.** This page is drafted where the crate papers are not,
because the surface it describes exists in code and has no paper anywhere else on
this site.

The code described here is unreleased and is scheduled for release in the first
quarter of 2027.

## What this page is about

Nine crate papers on this site describe what the machine does. **Not one of them
describes where an operator tells it what to do**, and that place is a single
file.

The nearest thing to it in ordinary experience is a springs-and-terminals electronics
kit. The parts are fixed and someone else made them, the springs are where wires land, a
handful of worked projects come in the book, and past those the board is yours. **This
program supplies parts, springs, and a few worked examples. The loop is the wiring.** An
agent runs one loop, a Python file in its loop folder. Up to eight may be laid there,
each under a name, and a load runs the one named `default`, or the first by name where
none has that name. Where an operator wants a different answer, the operator lays the
changed file under the name that runs. A loop laid beside `default` under another name
does nothing.

## The deployed loop is state management

Every agentic loop is state management: it decides what reaches the model and when, and
reconciles what happened with what is supposed to happen, turn by turn. That is the
operator's ruling of 2026-10-02 on issue #1. **The loop is a Python file, and the
operator lays it.** No loop ships with the stack, none is compiled into the worker, and
a serving load of an agent with no loop laid is refused. Weaver Web lays the file
through admin's `install-loop`, and so can an operator at a root shell. The loop runner,
`runner.py`, runs it in a process of its own, behind walls that the kernel holds: no
write to any file, no network, and one socket, to the coordinator. The loop's opinions
stand in its own file, and in the decode cap that is laid with it: how often the loop
may ask the model in one turn. The `load` event names the file with its digest, and the
cap. Custody, the rebuild from the trace, and every state write passing through the tee
are never settings.

The loop reaches the state member's store through the asks below. The store is a
primitive with no opinion of its own: it holds what the agent's laid schema admits.
**Every ask of the loop is recorded on the trace**, as surely as a flush, so the state
that the store holds can be rebuilt from the record without asking a model again.

## The loop is one surface of several

This page is about the surface you write against every turn, and it is not the only
place an operator's judgment enters. The declaration sets the model binding and the
elections at load. The composition root decides which knobs are frozen and which are
yours. And where the shape you need does not exist yet, the floor and its contracts
are where it gets made - which is [Extending the program](extending.md), and which
costs more than this page does.

**What is particular about the loop is that it is one file of text.** A new one takes
effect at the agent's next load, with no build. A loop file that changes while the agent
stands is refused by its digest where the loop is started again.

## Loop 0 is the framework and loop 1 is yours

**One caution before the numbering.** `loop 0` is doing more than one job in this
corpus and the readings have not been reconciled. Here and in the harness's charter
it is the running agent service. Read narrowly elsewhere it is the load-and-unload
envelope, which is properly the service's lifecycle interior rather than the service
itself. And the formalization numbers the primary reasoning loop `L_0`, which under
this page's numbering is loop 1. **That collision is an apex question with no ruling
on it**, and this page states it rather than choosing.

**Loop 0 is the running agent service.** It is not a document set, not a milestone,
and not a loop anyone supplies. It is the object itself: the thing admin's start step
boots, comes up as the provisioned agent identity, binds the coordination socket
inside its own sandbox, creates the unnamed pairs its organs are reached over, and
sits there being one sealed agent.

**Loop 1 is the loop the service runs**, the file in the agent's loop folder. The one
builder-facing surface reaches loop 1 and above and excludes loop 0, so loop 0 is the
service that runs a loop and is never itself supplied through that surface.

## The seat drives a serving binding

An agent stands up under a binding, and the binding declares its kind at the load -
**serving or diagnostic**, and nothing moves between them afterward. Everything on
this page is the serving kind's: a serving binding stands up the whole interior,
work enters from outside, and the seat is where your loop shapes what happens to
it.

**A diagnostic binding is the other kind, and it is not written against the seat.**
It stands up the interior without the work ingress, replays a finished record, and
its driver sits outside the agent, reading a trace the operator holds. Nobody puts
a running agent into a diagnostic mode - an agent to be served and an agent to be
replayed are two loads of the same weights, so the wrong arrangement is not
guarded against but unrepresentable. The diagnostic loop gets its own page when
its consumer exists, and this page will point at it.

## The board and its asks

The seat is what a loop is written against. A loop holds it as a board,
`loop-runner/weaver_board.py`, whose calls each send one ask over the loop's socket and
wait for its return. The list is closed (section 2.2 of the contract).

| call | answers |
|---|---|
| `seated()` | whether a prompt is seated |
| `first_turn()` | whether the context holds no turn yet |
| `fullness()` | resident, capacity and prefix, as plain counts, or `None` |
| `flush(keep)` | the resident counts either side, the context cut back to a prefix, or `None` where the cut was refused |
| `recall(last_turns)` | the message events of the newest turns, envelopes whole, or `None` |
| `shape()` | the session's runs, each with its held event counts by kind, or `None` |
| `decode(delta)` | one pass through the model: its generation, a halt, or `{"capped": n}` past the decodes that a turn may ask |
| `write(key, value)` | whether the value was taken into state |
| `read(key)` | `{"found": True, "value": v}` with the newest value under the key, `{"found": False}`, or `None` |
| `query(name, params)` | `{"columns": [...], "rows": [...], "more": b}` of a named query of the agent's schema, `{"refused": reason}`, or `None` |
| `change_state(name, values)` | `{"landed": True}` for a row of the agent's schema, `{"refused": reason}` where nothing was changed, or `None` where no answer came in time, so the row may stand |
| `consult(name, messages)` | `{"text": s, "finish": f}` of a further model that the agent declares, a halt, `{"capped": n}`, or `{"refused": reason}` |

**`None` is no answer, and not an empty one.** The organ that was asked did not answer, or
could not: `fullness()` gives it too before the context's first generation.

Each call waits for its answer. `ask("decode", ...)` sends the same ask and gives a tag,
and `wait(tag)` gives its answer later.

Two more end the pass: `end(reply)`, with a reply or none, and `refuse()`. `turn(delta)`
is a decode and the end with its reply in one call.

## The one crossing

```python
def on_turn(board, text):
    board.turn([{"role": "user", "content": [{"type": "text", "text": text}]}])
```

`on_turn(board, text)` is the whole of the seam. The runner calls it once for each
message, and one pass is one turn. The loop ends the turn, with a reply or without one
(the operator's ruling of 2026-12-02).

Everything a loop does happens between being handed the text and ending the pass. It may
read the shape, read fullness, elect a flush, recall what custody holds, run a named
query, decode more than once, and compose whatever lines it wants into the delta. **The
framework has no opinion about any of it.**

## Every judgment is the loop's, and the organs say so

This is not a permission the loop was granted. It is a refusal every organ makes,
recorded in each of their charters:

- **The reply.** The loop ends the turn with a decode's text, with a text of its own, or
  with none, and the coordinator holds no policy about which.
- **The flush.** When a flush is worth its cost is the loop's business. The
  mechanism is the harness's and the threshold is nowhere in the framework.
- **The context.** What a kind's count means to a turn is the asking loop's
  business. Custody answers with organized envelope fact and no judgment.
- **The prompt.** The harness is content-neutral. It dispatches on the payload kind
  of a message and never on anything inside it.

The loop file states the same thing from the inside: **the trigger, the recall depth,
the quote budget, the state conventions, and what every injected line says are the
loop's alone, and the framework holds no threshold and no convention anywhere.** An
operator who wants one of them otherwise changes the loop's file, the framework still
holding none of them.

## What the loop cannot do

The springs are where wires land. They are not everywhere.

- **No loop mints a port.** The granted surface is the surface, and a capability
  change enters as a charter and contract edit rather than as an import.
- **No loop authors the trace.** The harness is the sole writer. A loop's actions
  reach the record because the harness authored them, never because the loop wrote.
- **No tool result is fabricated.** A result has exactly one construction site.
- **No raw state reaches the agent.** State management carries across sessions under
  custody, in save points in the member's room and the operator's directory that the
  agent never reaches, and neither a save point nor the agent's own raw trace is ever
  handed to it. The agent
  gets what the loop serves it as composed context and nothing else.
- **No handle to the hot cache.** The loop elects the flush and never touches what
  the flush clears.
- **No loop changes its binding's kind.** The kind was declared at the load this
  loop is running under, and there is no verb to move it - a replay is a different
  load, not a state this loop can reach.

## A miswired loop costs the project and not the board

**A loop that fails keeps the agent in service.** Nothing runs in its place: no plain turn
answers for it.

- **A loop that refuses, or whose code throws before it ends its pass,** ends its turn as
  stopped, and the person is told so. Where the code throws after `end()` or `refuse()`,
  the pass stands as it ended. The next message opens the next pass.
- **A loop that breaks the contract, dies, or is silent past 10 seconds of its own time**
  ends its turn too. The coordinator records why, as `loop_broken`, and starts a fresh
  copy of the same file.
- **A copy that does not start** is recorded as `loop_not_started`. The agent stays
  loaded, and its messages are refused until a copy stands.

The property the kit analogy turns on is this one. You can wire it wrong, read on the
record what broke, and lay it again, without the board breaking.

## Where to begin

`loop-runner/library/` holds example loops, and no install lays them. `bare.py` is the
smallest: it clears the context and asks one decode. `context-keeping.py` is the loop
that was once compiled into the worker. `templates/chat/` holds the loop of Weaver Web's
Chat agent.

## What this page does not yet carry

- **The worked examples.** The kit's project book is the part this page most
  obviously lacks. A reader would be better served by two of the library's loops read
  line by line than by any amount of prose about the board.
- **The argument for where the loop's boundary falls** sits in the reasoning-loop
  formalism, which is on an open pull request rather than in the tree, so that
  citation resolves to nothing a reader holding this commit can open.
- **The diagnostic loop's page.** The binding kind is chartered and the serving
  side of the split is this page. The replay side - what drives it, what
  certifies it, what an instrument is - is owed its own page when that work
  lands, and is a sketch in the project space until then.
