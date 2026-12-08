# Brief: no default loop, a new agent laid with none

Act of 2026-12-08, one pull request into `main`, on the operator's ruling of 2026-12-08:

> "We can't have a default loop at this stage of the development. When we get closer to
> release, then we can decide on a default loop."

The ruling replaces those of 2026-11-29 and 2026-12-02 that every agent is laid with the
product's default loop. It stands until a release decides a default again. The operator
builds an agent's first loop in Weaver Web, and Weaver Web lays it through admin's
`install-loop`.

## What this act makes true

- **`create-agent.sh` lays no loop.** The agent is admitted with none, and its closing
  lines say "no loop is installed: build the first one in Weaver Web". `seed` needs no
  loop. `validate`, every serving load and the first turn follow the first install.
- **The connector probe owes the answers of an agent with no loop.** The operator
  role's `validate` used to owe `validated`. It now owes `config_invalid` naming `loop`,
  which admin judges last, so the answer still says every earlier judgment passed. The
  observer role's probe asks `read-loop`, which owes `no_loop`.
- **An update reconciles an agent with no loop and does not load it**, naming it on
  standard error. Where every agent holds none, no load can verify the install, and it
  stands, saying so, as on a box with no agent.
- **The stack stops laying, carrying and judging `default-wires.py`.**
  - The loop runner's files are `runner.py` and `weaver_board.py`.
  - The install tuple names three `loop.` lines.
  - A carry set that carries `loop/default-wires.py` is refused.
  - An update removes the `default-wires.py` an earlier stack laid in the runner's
    folder, and lists it RETIRED. A rollback puts it back.
- **The one-line loop becomes a test fixture of the relay**:
  `crates/weaver-harness/tests/fixtures/one-line-wires.py`, held to its record by
  `tests/recorded_loops.rs`. It proves the seat and the asks with the smallest loop.
  Nothing lays it or carries it, and nothing calls it the product's.
- **The documents say what holds.** The harness Spec section 1 and the loop contract
  section 8 say that no default loop is laid until a release decides one, and that a
  serving run with no loop is refused. The other statements of the default loop follow.

## What this act does not change

- An agent already laid keeps the wire file in its loop folder, which nothing here reads
  or touches.
- Admin's judgment of the loop folder is unchanged: it already refuses a serving binding
  with no loop laid.
- `deploy/verify-lifecycle.sh` still loads the agent it makes without laying a loop, so
  its first load refuses. Its header says so, and laying a loop of its own is left to a
  later act.
