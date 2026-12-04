# Brief: the state write (act 4, F1c, documents)

**Filed:** 2026-12-03. **Base:** `main` at `7926684e` (#717 merged, loop contract version
2 on main).
**Authority:** the planning seat's acceptance of 2026-12-03 of this act's plan, and the
sentence `weaver-trace-Spec` section 3 already carries: "A state write, whose value must
reach state, takes a record of its own with its own floor in the act that adds it."
Adding a kind edits the trace charter's closed set, and the operator's merge rules on it.

## What the act does

It writes, in documents only, how a loop puts a value into state and reads it back on a
later turn. A loop asks `write` with a key and a value. The harness authors one
`state.write` event, and the tee carries it whole under every election, so the value
reaches the state member whatever the operator elected, wherever a tee stands and takes
it. A later `read` with the key asks the member, which answers the newest held write for
that key. A save point the member takes carries every held event, so a written value
survives an unload and a restore. A session landed through the preload door carries a
write only where its election carries both of its pairs, until that door's contract
draws the new floor (below). The loop seam moves to version 3, `weaver-loop/3`, because
both the runner and the relay gain asks.

## The commits

One draft pull request to `main`, subjects `docs:`.

| Commit | What it carries |
| --- | --- |
| this brief | the act's frame |
| the write | loop contract version 3 and the `write` row; the `state.write` kind, its payload, its bound and its tee floor in the trace charter and Spec; the floor in the state contract's ingest; the write port in harness Spec 6; the trace contract's clause for the two kinds of the loop |
| the read | the `read` row; the state contract's eighth ask; the member's query in the state Spec; the read port in harness Spec 6 |
| the sweep | every wording the act retires |
| the write's fixes, two commits | the self-check's write-side findings: the bound lowered to fit the tee's socket, the arithmetic on the frames the code renders, the write's `true` read after the submit, a burst's limit, the preload door's exception, the seed's prompt left to the planning seat |
| the read's fixes, two commits | the self-check's read-side findings: the answer splices the value, the read port splices it on, the read's reach |

The read and the read's fixes are their own commits, kept apart while keyed or appended
was open. The operator ruled keyed on 2026-12-04 (below).

## Decisions that stand

| # | Decision | Whose |
| --- | --- | --- |
| 1 | Version 3, exact match: the runner and the relay are the pair the version checks, and an out-of-step pair refuses at the load rather than breaking mid-pass | the planning seat's, 2026-12-03 |
| 2 | Keyed, the newest write wins. Every write still stands in the record, and every write the member landed in the store's rows | the operator's ruling, 2026-12-04 |
| 3 | `state.write` is a kind of its own with a tee floor, rather than a floor on `loop.ask`, so no other ask's value reaches state | the planning seat's, on the trace Spec's sentence |
| 4 | The value is bounded at 61440 bytes of its spelling, so its distillate stays under a third of the tee socket's default send buffer and the value is never digested. The plan's 262144 bytes would lose the tee on a healthy member (the loop contract's arithmetic) | the executor's change to the planning seat's 262144, from the self-check, held by the planning seat on 2026-12-04 |
| 5 | `write` and `read` are answered in a halted pass, since neither reaches the SPU | the planning seat's |
| 6 | `read` answers within the declared session, as every reading ask does | the planning seat's |

## What is out

- All code: the kind, the floor in `distill`, the two ports, the relay's rows, the
  member's ask, the board's methods and the version constants are one code act after
  this one.
- A read of every write under a key (the appended form), which the operator's ruling of
  2026-12-04 did not elect.
- WeaverAnalysis's projection, which applies the tee's rule on its own side and needs
  the new floor, and `weaver-analysis-state-contract` section 3, which draws only the
  turnless-system exception for the preload door. That door crosses repositories, so it
  goes to the planning seat, and this act edits no copy of the analysis documents.

## Gates

`deploy/test_plans.py` on the committed head, since its documents suite reads this tree.
No code changes, so no cargo gate.
