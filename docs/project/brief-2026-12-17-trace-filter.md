# Brief: the operator's trace filter fills state from the trace (2026-12-17)

On the operator's approval of 2026-12-17 (goal g18), state fills itself from the trace.
The operator lays rules with the agent's schema. Each rule names an event kind, a match
on that event's members, the members to copy, and the declared table and columns they go
into. Every line the agent records is offered to the rules as it lands in state, so a
row is in state as soon as its event is in the trace, and the loop never runs a rule.
This act writes documents only. The code follows in its own act.

## The operator's words, which bound the design

- State "gets updated as soon as it hits the trace. It gets teed off and it
  automatically gets updated."
- "We need to have a block that literally like, what filters, what fields are you
  automatically pulling from the trace that need to be put into state."
- "What's in state when the agent queries is what's in state. What gets put into state
  is completely up to the operator and is set up automatically."
- The filter is part of the schema (the operator's ruling of 2026-12-11), so a changed
  rule makes a new agent.

## What exists today

- The tee's election picks payload members of each kind into the store's `event` and
  `field` rows (`weaver-trace-Spec` section 11, `weaver-state-Spec` section 4).
- A named append fills a declared table, but only when an action fires it. The member
  lands it and answers its outcome. The harness side, the behaviour rows and their
  lookup belong to act S15-C. No harness site authors a `state.append` yet.
- One fixed projection exists: the store's own `turn` table, filled from `turn.started`.

So no general mapping from the trace's members into the operator's declared tables
exists. This act specifies one.

## The design

- **A rule is a section of the laid schema**, `[[rule]]`: a name, an event kind, at most
  eight conditions on that event's members, the declared table, and the columns it
  fills, each from a member of the event.
- **The tee carries what the rules read, and the state member runs them.** The tee
  selects and never computes (`weaver-trace-Spec` section 11), so admin resolves
  `carried` at load beside the operator's election, each rule's kind and paths, which
  the tee carries within a bound that keeps a rule from losing it, and the member runs
  every rule whose kind and conditions match as it lands the line. That is inside the
  agent, on every line the recorder accepts, beside its way to the record's sink. The
  loop never runs a rule.
- **Each row names the event it came from**: its run and sequence, in two required
  columns the member fills. The row's origin is `filter`, a mark of its own, on the
  operator's ruling of 2026-12-17: the member does not judge where a record's text came
  from, and a reader tells a copied row from gate input by the mark.
- **A record shows what landed.** After each turn, and once in a leave, the harness asks
  the member for the rules' outcomes and authors one `state.filtered` record: each row
  that landed by its event and rule, each refusal with its reason, how far the member
  has seen, any outcomes it could not hold, and the tee's loss. The member drops an
  outcome only once an ask says it was recorded. So the agent page can mark every event
  caught, not matched, or unknown.
- **A failing rule costs its own row and nothing else.** The recorder enqueues the line
  to its sink whatever the tee does, and the rules run in the member after the tee's
  feed. The event's row and every other rule's row still land.
- **Beside named appends, not in their place.** An append is an action the model's
  intent fires. A rule is the operator's projection of what happened. A table takes rows
  from rules or from appends, never from both.

## The documents

- `state-management-spec-16`, new: the whole design, its bounds, its state table and
  its instruments. The operator answered its three questions on 2026-12-17, and nothing
  is left open.
- The owning documents, each stating the part it governs:
  - `weaver-types-Spec` section 2.1, the grammar and the kinds' spellings;
  - `weaver-state-Spec` section 4, the landing and the `filtered` ask;
  - `weaver-harness-state-contract` section 2, the ask and its state table;
  - `weaver-trace-Spec` sections 3, 5 and 11, `state.filtered` and `carried`, and
    `weaver-trace-PRD` section 3.1, the charter's kind set;
  - `weaver-harness-Spec` section 4, when the harness authors `state.filtered`;
  - `weaver-admin-Spec` section 4, `carried` and Install state;
  - `state-management-spec-15` VB-ORIGIN, the mark `filter` and its place in the order
    of trust.
- The state-management README lists Spec 16.
