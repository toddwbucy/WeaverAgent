# The trace

**Status: a stub, holding notes until the documentation pass (issue #68).** Written
2026-10-03 from the operator's rulings. This is the concept page. The crate that writes
the trace has its own page, `weaver-trace.md`.

## What the trace is

The trace is the source of truth for what happened inside the agent. It is append-only
and lossless for every event it admits, but where a loss is stated: lines a full buffer
drops under `mark_gap`, counted by a `gap`, and lines the service held at its stop
(`weaver-admin-operator-contract` sections 8.5.1 and 8.5.5). It is the floor under the
other two layers:
state management and memory are built from it and rebuild from it.

- **At its top is the agent's constitution:** the load event, with the declaration's and
  the system prompt's digests, the state-management settings, the elections and the
  lineage of the save point it came from.
- **It records what the agent does:** every judgment the loop makes, every save point
  taken, restored or reset, and every tool call with its return.
- **It is about what is inside the agent.** The boundary (`boundary.md`) is not part of
  it.

## Notes to expand

- **The three layers:** trace, state management and memory, with authority running
  downward.
- **Custody:** the agent never reaches its own trace. The trace is no file on the
  agent's machine: admin's start step opens the record's intake to the weaver-admin
  service, which holds each agent's lines in RAM until Weaver Web has stored them, and
  admin-con carries them there (weaver-admin-Spec section 5,
  weaver-admin-operator-contract section 8.5).
- **Save-point events,** and how a rebuild honours a reset.
- **Reproducibility:** what the deployment-tuple run proved (WeaverTools#9).
- **What the trace does not record:** side effects beyond the agent's seams, such as
  what a shell command did on the network (#22).
