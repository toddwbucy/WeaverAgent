# Brief: loop contract version 2 in the harness (act 7)

**Filed:** 2026-12-03. **Base:** `act/loop-v2`, on `main` at `94dd1c7b` (#716 merged).
**Authority:** the operator's rulings of 2026-12-02, carried by `weaver-harness-loop-contract`
version 2 (#716) and the documents its section 10 names, and the planning seat's decisions
of 2026-12-03 on this act's plan. Each is marked.

## What the act does

It makes version 2 of the loop seam true in the code: one pass is one turn, the loop
decodes as often as it chooses and ends the pass, every answered ask is recorded, and
the harness closes every turn it opened. It is the step that lets a loop decode more
than once in a turn.

## The children

Each child is a draft pull request into `act/loop-v2`, stacked in this order, and each
body lists the version 2 sentences it makes true (the ruling of 2026-11-25, point 11).

| Child | What it does | Stands alone |
| --- | --- | --- |
| C1 | The record's version 2 shapes: the `loop.ask` kind with its two forms, `turn.started`'s request, the clean close's reply, `StopReason`'s `loop`, `flush`'s `keep`, `FaultCase::LoopBroken`, and the recorder's turn rule for `flush`, `recall` and `loop.ask`. No ask changes. | yes: the record's shapes change and no behaviour does |
| C2 | The decode port: `Ports::turn` splits into opening a pass, any number of decodes (a sticky halt, the step's sampling, the adapter's `null` alone) and closing it. Version 1's `turn` is re-expressed on it. Carries harness Spec 6.1's line on a store of `none`. | yes: version 1 runs on the new port |
| C3 | The seam: the relay at `weaver-loop/2` (rows 1 to 9, `Open` and `Halted`, one `loop.ask` per answered ask, `refuse` keeping service, `loop_broken`, a stop heard while the relay waits on the loop), the `ended` and the loop's stopped closes, the board, the runner, and the default loop as the one-line loop with its fixture recorded anew. | no: the version string flips the relay and the runner together |

**The fallback.** If the act stops short, the one-line loop is an ordinary wire file of
one `board.turn` call and runs on version 1 of the seam as it stands.

## Decisions that stand

| # | Decision | Whose |
| --- | --- | --- |
| 1 | The seeding line retires in act 5, beside the `Seeding` run that replaces it, and not in this act: retiring it first leaves no way for a prompt to enter state. This act keeps loop 0's seeding turn. `weaver-gate-world-contract` section 2 is act 5's. | the planning seat's |
| 2 | Until the SPU's declared adapter set and switch land (acts 11 and 12), an adapter named by string halts `"refused"` without reaching the SPU. The halt stands in the `loop.ask` and in the close `Stopped { reason: refused }`, with no `refusal` event, and one sentence of `weaver-trace-Spec` section 3 says so. No wire vocabulary is added ahead of the SPU's acts. | the planning seat's |
| 3 | The default loop becomes the one-line verification loop in C3: every new agent ships with it, and the operator changes it from there (the operator's ruling of 2026-12-02). The context-keeping loop moves to the loop library. From C3 until act 5, an agent with nothing seeded runs with no prompt. | the operator's (2026-12-02) |
| 4 | Loop 0's own turns record their own user text as `turn.started`'s request: the wind-down its request text, and the seeding turn its prompt while it stands. | the planning seat's |
| 5 | The stopped close of a loop's refusal carries the reason "the agent's loop refused the turn". A break sends the dialer no close. | the planning seat's |
| 6 | Of the turn-context election, only the relay's half moves here (the ask, the seat's read, the board's call, the default loop's branch), since version 2 refuses the ask. The declaration key, the enter's carriage, loop 0's own cut and the scripts' option go with a later code act. | the planning seat's, on the contract's section 10 |

## What is out

- The `Seeding` run, admin's `seed` and the seeding line's retirement: act 5.
- The SPU's declared adapter set and the switch per generation: acts 11 and 12.
- The state-write ask: act 4 (documents) and its own code act.
- The turn-context declaration key and the code that still reads it: a later code act.

## Gates per child

`process/gates/lock.sh`, fmt, clippy at `-D warnings` for each crate touched, the
workspace's tests, and `deploy/test_plans.py`, on the committed head, with a private
target directory. C3 adds the loop runner's two Python suites.
