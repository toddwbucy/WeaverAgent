# Brief: the state write in the code (act 8)

**Filed:** 2026-12-04. **Base:** `act/state-write`, on `main` at `34f980fb` (#723 merged,
loop contract version 3 on main).
**Authority:** `weaver-harness-loop-contract` version 3 (#723) and the documents its
section 10 names under "Version 3 lands with these", the operator's ruling of 2026-12-04
that a read answers the newest write under its key, and the planning seat's acceptance
of 2026-12-04 of this act's plan. Each decision below is marked with whose it is.

## What the act does

It makes version 3 of the loop seam true in the code. A loop asks `write` with a key and
a value, and the harness authors one `state.write` event. The tee carries that event
whole under every election, so the value reaches the state member wherever a tee stands
and takes it. A later `read` with the key asks the member for the newest held write
under it. The runner and the relay move to `weaver-loop/3` together.

Every sentence the code makes true is already merged. No child changes a Spec: where the
code falls short of what version 3 says, the child fixes the code. **One exception**, the
planning seat's decision of 2026-12-04: C3 corrects the loop contract's sentence on a
read after a write that returned `false` (section 2.2, with the read port's clause in
`weaver-harness-Spec` section 6), since part of a lost tee's feed can stand on the socket.

## The children

Each child is a draft pull request into the one below it, stacked in this order, and each
body lists the standing sentences it makes true (the Planner's ruling of 2026-11-25,
point 11).

| Child | What it does | Stands alone |
| --- | --- | --- |
| C1 | The trace: the `state.write` kind and its `StateWrite { key, value }` payload, `STATE_WRITE_VALUE_BOUND` (61440 bytes), the recorder's four refusals (a value past the bound, an empty key, a key past 255 bytes, no turn), the floor in `distill` that carries a write whole before the election is read, and the recorder's reading of whether a tee stands now. A test pins that the worst distillate crosses an undrained nonblocking socket pair whole. | yes: nothing authors the kind yet |
| C2 | The state member: the `read` ask, which answers the newest `state.write` of the declared session under the key, with the value spliced as it crossed. No new table. | yes: nothing asks it yet |
| C3 | The harness: `Ports::write`, true only where a tee stands after this write's own feed, and `Ports::read` over the state leg. The `loop.ask` is authored from raw JSON, so a value keeps its members in the order sent. A test pins an existing row's `loop.ask` line byte for byte. | yes: no row reaches the ports yet |
| C4 | The seam: the relay at `weaver-loop/3` with rows 8 and 9 and the written-value rules, the relay's parser keeping a negative integer exact, the board's `write` and `read`, and one frame table both suites read. | no: the version string moves the relay and the runner together |

C1 and C2 depend on nothing but the base. C3 needs both. C4 needs C3.

## What the code does today that version 3 cannot ride on

Both were read in the code, not run, when the plan was written:

1. **The relay's parser holds a negative integer as a double** (`loop_relay.rs`,
   `visit_i64`). So -2^63 and every negative past 2^53 are rounded, and `-1` cannot be
   told from `-1.0`. The loop contract section 2.2 says a written value's integers are
   exact from -2^63 to 2^64 - 1. C4 fixes it.
2. **The harness authors a `loop.ask` from `serde_json::Value`** (`authorship.rs`,
   `seat.rs`), and the harness builds `serde_json` without `preserve_order`, so an
   object's members come out sorted. The loop contract section 2.2 says the record holds
   the value's spelling with an object's members in the order the loop sent them. C3
   fixes it.

## Decisions that stand

| # | Decision | Whose |
| --- | --- | --- |
| 1 | Keyed, the newest write wins: a read answers the newest held write under its key. Every write still stands in the record | the operator's ruling, 2026-12-04 |
| 2 | The raw-JSON `loop.ask` authoring is carried inside C3, with a byte-for-byte pin of an existing row's line | the planning seat's, 2026-12-04 |
| 3 | The port does not wait for the member. A write that meets a full socket answers `false`, and a `read` drains the socket while the tee stands, as version 3 states. After a lost tee a read asks nothing and answers `null`, the one exception above. C3 pins all three | the planning seat's, 2026-12-04 |
| 4 | Each child's body says the Spec already requires its fix | the planning seat's, 2026-12-04 |
| 5 | C1 is graded before C2 goes far, since WeaverAnalysis waits on the twenty-eighth kind | the planning seat's, 2026-12-04 |

## What is out

- A port that waits for the member before it writes: a later act's design, and a
  ruling.
- #724, a seeded prompt or an elected line past the tee socket's send buffer: its own
  ruling and act.
- WeaverAnalysis's reading of the twenty-eighth kind, and the preload door's
  `state.write` floor in `weaver-analysis-state-contract` section 3: another
  repository's, with the planning seat.
- The live trial: an agent whose loop writes, unloads, reloads and reads back needs a
  carry, which waits until walk 2 ends. C4's body says the trial is not run.

## Gates per child

`process/gates/lock.sh`, fmt, clippy at `-D warnings` for each crate touched, the
workspace's tests with a private target directory, and `deploy/test_plans.py`, on the
committed head. C4 adds the loop runner's two Python suites. Each child's perturbations
run in a scratch worktree at its head, each watched to fail.
