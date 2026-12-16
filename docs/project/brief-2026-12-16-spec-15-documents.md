# Brief: the documents the Spec 15 code owes, act S15-A (2026-12-16)

The first of three acts that build `state-management-spec-15` and the declared loops of
`weaver-harness-loop-contract` section 2.5 (version 6). This act writes documents only.
Each cross-process protocol the code acts need gets a state table here (states, the
events each side may cause, the invariants), before any code. The plan is the planning
seat's, accepted on 2026-12-16: act S15-A (documents), act S15-B (the floor, the store,
admin and the gate) and act S15-C (the loops and the turn, then the retirement, then the
measured run). The Spec 15 code lands before the foundation cutover, on the operator's
pick of 2026-12-16 at 13:46 UTC, and no serving path reads it until the loop children
(D4a and D4b), which go through the cutover review.

This stack's base branches from `main` at the merge of #814. Each child is a draft pull
request into it, graded by the planning seat one at a time.

## The children

- **A1, the state seam.**
  - `weaver-types-Spec` section 2.1: the schema file's key of two columns; named
    appends as a table and its column bindings, never free SQL; `translate_returns` on
    a named query; the nine tables' shape refused at parse; `routes`'s columns.
  - `weaver-state-Spec` sections 3 and 4: the nine tables' columns checked at open; the
    named append's proof at open under the authorizer; the append landing with the
    harness's origin; `state.clear` landing, of the nine tables or of `routes` alone,
    in one transaction with its event row.
  - `weaver-harness-state-contract` section 2: the append ask from the harness to the
    member, the harness's read of the nine tables at load, and `state.clear` on the
    tee, each with its state table.
- **A2, the admin, harness and gate seam.**
  - `weaver-admin-Spec` sections 2, 3, 4 and 6: the root lines `release-turn`,
    `refuse-turn` and `install-tables`; S3's fault cells writing a held turn's
    `Refused`; `Seeding` stood by two verbs; `install-loop` and `read-loop` reading a
    loop's name and decode cap on standard input
    (`weaver-admin-operator-contract` section 8.9, version 10).
  - `weaver-admin-harness-contract` sections 2 and 3: the held turn's exchange (the
    seventh) and the tables form of the `Seeding` enter, each with its state table.
  - `weaver-harness-Spec` sections 1 and 6: a runner per laid loop and its state table
    (a `hello` per runner, the route's pick, one pass open in the agent, held asks
    waiting outside the 10 seconds, `carried` and `carry`, the halt `held`); the five
    asks of version 6; the supervisory pass at the pass's end; the access rule derived
    from `routes` at load and handed in the raise.
  - `weaver-gate-Spec` sections 3 and 8: the access rule from the raise, the peer's
    groups read at accept (`SO_PEERGROUPS`), and `dialer_groups` in the frame.
  - `weaver-types-Spec`: the declaration's access rule retired.
  - **The runbooks**: A2 names which runbooks change (`HowToDeployANewAgent.md`,
    `create-agent.sh`) and in which code child, B8 or D1, since an agent serves only
    with a `routes` row once the declaration's access rule retires.
- **A3, the retirements.** `state-management-primitives-PRD` CLASS-4 and GATE-1; the
  `state-management.ste100` election in `weaver-admin-Spec` and `weaver-types-Spec`;
  the checker bin in `weaver-spu-Spec`; `Loops/ste-conversion-loop.md` 2.04; the
  binding's rows in the harness, state and trace amendments; Spec 06 RELOAD-CLASSIFY
  with its state table rows; Spec 07 SCOPE. The lookup stands where the election stood.
  It follows the planning seat's rulings of 2026-12-16 on its nine open items:
  `decision_wait` moves to `[state-management]`, classifier restatement retires, every
  source is declared, and the decoder owes no STE emission of its own.
- **A3b, the remaining retirements.** Spec 02's body and the election's remaining
  clauses across the Specs and amendments, tool returns citing VB-TOOLS, and the trace
  charter's kind set brought up to thirty-five.
- **A4, channels and conversations**, on the operator's rulings of 2026-12-16 at 18:42
  and 18:43 UTC: the store table `turn`, `conversation` on `turn.started`, the kind
  `conversation.set`, and admin's `set-conversation` with the eighth exchange (operator
  contract section 8.19, version 9).

## The rules for each child

- Its body carries `Implements:` with each section it writes and a verdict for each.
- It names every Spec 15 section 11 line it makes true, and the section 11 line moves
  from "carried by the code act" to "written" in the same child.
- ASCII only, absolute dates, added prose at most 88 columns, no box paths.
- The requests to Weaver Web go through the planning seat at the point the plan names
  each, not with these children.
