# Brief: the runner, the gate's first registered tool (2026-12-19)

The first working agent is a coding agent: tools past the gate run Python and write
files, Python's documentation lives in state, a failed run looks the documentation up,
and the agent is measured on a Python benchmark with the lookup and without it (the
operator's goal of 2026-12-17). This act lays the first part of that: the runner, the
process that runs the agent's Python and writes its files, and the seam the gate
reaches it by.

The seam is already chartered. `weaver-gate-PRD` section 2 gives the gate two outward
seams: on one the world opens exchanges, and on the other "the agent opens exchanges
... and a registered tool answers". The second is chartered and unbuilt, and
`weaver-harness-gate-contract` section 2 says it "waits on a registered application to
address". The runner is that application. It runs under its own account, which the
operator provisions, so the gate forks no new process (the charter's tool-uid cell,
`weaver-gate-PRD` sections 7 and 10). Past the gate it is external (#172).

The plan is the planning seat's, accepted on 2026-12-19, with the answers of that day:

- The runner binds its socket and the gate dials it.
- Two requests only: run Python, and write a file. A read comes later, as its own
  amendment.
- The bounds are declared, each with a default the operator may change in the
  declaration. The defaults let the agent run the benchmark it is measured on, whose
  baseline caps address space at 4 GiB (HumanEval+) or 30 GiB (BigCodeBench), caps
  BigCodeBench at 1024 processes and gives each task 240 s. No memory controller is
  in this act.
- The runner is a crate in this workspace, `weaver-runner`, linking the floor alone.
- The interpreter is pinned, at a root-owned path the stack's scripts lay, and matches
  the baseline's evaluation environment: CPython 3.10.22 and BigCodeBench's evaluation
  pins at bigcode-project/bigcodebench 09dd993f, through the baseline's own lock.
- The runner's account, `weaver-<agent>-runner`, is a seventh account for each agent,
  on the operator's ruling of 2026-12-19: `create-agent.sh` makes it, admin stands the
  runner under it as it stands the state member, and it is in no other account's group
  and has no sudo.

The measurements behind the contract were made on 2026-12-19 with the machine's own
Python under the shell's layers. They found that Python needs local socket pairs,
a private `/tmp` and a private `/dev/shm`, and that `RLIMIT_AS` counts address space
reserved, not memory used. The contract carries each.

Documents come before code. Each child is a draft pull request into this base, graded
by the planning seat one at a time. **The act does not reach main before R3.6**, admin's
standing of the runner: until then an elected runner tool is admitted at the parse and
served nothing.

## The children

- **R1, the contract.** `docs/crates/contracts/weaver-gate-runner-contract.md`: the
  channel, the two requests and their answers, the cancel, the bounds, the runner's
  account and layers, the folder, failure, and a state table.
- **R2, the amendments the contract makes elsewhere.** `weaver-harness-gate-contract`
  section 2, `weaver-gate-PRD` section 2 (which end binds), `weaver-gate-Spec` section
  8, `weaver-types-Spec` section 2 (the tools in `tool-set` and the declared bounds),
  `weaver-admin-Spec` sections 4, 6 and 9 (the account, standing the runner, its
  mount namespace and its folder), and the runner's own PRD and Spec.
- **R3 onward, the code**, after the documents merge: the runner (s118), the gate's
  dial, admin's standing of the runner, `create-agent.sh`'s account and folder, and
  the interpreter's install, then a live session on the test machine.

After this act: a Python documentation table in state with a search the loop can name
(s119); a failed run firing that lookup as an autonomic action the model never sees
(s120); and the agent running the benchmark through the gate (s122).
