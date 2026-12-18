# Brief: the trace streams to Weaver Web, the code act (2026-12-18)

The code that makes true what #837 merged on 2026-12-18: the trace leaves the agent's
machine as a stream. Admin's start step hands the worker a connected socket into the
weaver-admin service, the service holds each agent's record in RAM and numbers and
chains it, and the admin connector catches it for Weaver Web. The trace file, the trace
door and the trace relay retire. The documents that authorize every line of this act
are on `main`; this act changes no Spec unless a child finds one wrong, and then that
child says so in its body.

The plan is the planning seat's, approved by the operator on 2026-12-18, with four
calls:

- The harness keeps its pin that no toml parser reaches it. This act changes no rule
  parsing; the trace filter's act (Spec 16) settles it.
- The buffer is built as merged: Weaver Web sets each agent's size under the service's
  `--trace-buffer` ceiling (`weaver-admin-operator-contract` section 8.5.4).
- The live trial runs on a clone of the appliance against a small test catcher.
- The Weaver Web seat has the wire note for this act.

This stack's base branches from `main` at the merge of #779. Each child is a draft pull
request into it, graded by the planning seat one at a time, the next opened only after
the last is graded, and each is under 100 files. The counts below are estimates from
the tree at that merge; each child's body recounts.

## The children

- **S1, the service's feed** (`weaver-admin`'s service binary), about 5 files.
  - The `intake` purpose, admitted from root alone.
  - A RAM buffer per agent, sized under `--trace-buffer` (`weaver-admin-Spec` section
    1).
  - The feed: every line taken is numbered and chained to the line before by sha256,
    one feed per agent for the life of the service's instance. The service's own lines
    where a run begins, where it ends, where lines were lost and where the full-buffer
    setting changed.
  - The catch: the first line asked for, each line reported taken and then freed, a
    line still held sent again when asked by its number.
  - `trace_full` with `hold` and `mark_gap`; a line past 16,777,216 bytes recorded
    `malformed`; `VERSION` 11.
  - The relay still stands in this child, and no agent dials `intake` yet.
  - Answers `weaver-admin-operator-contract` 8.5.1 to 8.5.5 and `weaver-admin-Spec`
    sections 1 and 5.
- **S2, the intake replaces the sink** (`weaver-admin`, `weaver-harness`,
  `weaver-trace`), about 18 files.
  - Admin's start step dials `intake` as root and hands the connected socket to the
    worker where it handed the opened file.
  - The harness reads `hold` and `go` and serves no new turn while held; a turn
    already running goes on to its close.
  - The writer writes whole events into the socket.
  - A load whose act records cannot commit within 10 seconds is refused.
  - Answers `weaver-admin-Spec` sections 5 and 6, `weaver-admin-harness-contract`
    sections 2, 3, 5 and 6, `weaver-harness-Spec` section 4 and `weaver-trace-Spec`
    sections 6 and 7.
- **S3, the retirements** (`weaver-types`, `weaver-trace`, `weaver-admin`,
  `weaver-harness`), about 53 files, mostly mechanical.
  - `trace-sink` refuses under the unknown-key rule, which admin answers
    `ConfigInvalid` naming it, as a retired `[restore]` does (`weaver-types-Spec`
    section 2).
  - Retired: the relay binary, the trace door, the boundary file and `roles.toml`, the
    relay's wire, the `boundary` member of the enter and the load event, the `-trace`
    and `-relay` account suffixes, and the serving paths' check of the trace's path.
- **S4, the deploy scripts and runbooks** (`deploy/`, `tools/`, `docs/`), about 27
  files.
  - `create-agent.sh` lays no trace group, relay account, trace file or `roles.toml`.
  - `update-stack.sh` refuses to restart the service while any agent is loaded, naming
    each.
  - `decommission.sh`, `verify-load.sh`, `verify-lifecycle.sh`, `bootstrap-stack.sh`,
    `agent_tuple.py`, the appliance's walk, make and README, `tools/identity-run`,
    `test_plans.py` and the appliance's tests, `HowToDeployANewAgent.md`,
    `REDEPLOY.md` and `docs/technical/`.
  - In a commit of its own, on the planning seat's word of 2026-12-18: `CLAUDE.md`'s
    lines on admin-con reading the trace door, the relay as one of the agent's
    processes, and the trace's group and mode, changed to say what this act makes
    true.

**The order:** S1, S2, S3, S4, one at a time.

## The rules for each child

- Its body carries `Implements:` with each Spec section it answers and a verdict for
  each.
- Gates on this seat: `process/gates/lock.sh`, fmt, clippy per crate touched at
  `-D warnings`, the crate's tests, the workspace, and `deploy/test_plans.py` in full
  where `deploy/` changes, each with a private target directory and behind the
  privileged-program tripwire. The body names the run.
- A behaviour's test is perturbation-verified, and the body names each perturbation:
  the catch, the chain, the resend, `hold` and `mark_gap` in S1; the hold at a turn's
  start and the refused load in S2; the `trace-sink` refusal in S3.
- No child touches the GPU lane or `weaver-spu`'s device paths.
- ASCII only, absolute dates, no box paths in the body, the commits or the tests.

## Proof that it runs

The act stays a draft until a load on a clone of the appliance streams its trace to a
test catcher, by the rule that a pull request leaves draft only after a live trial
shows it running where it runs. The planning seat asks the operator for the clone once
S4 is gated.

## Not in this act

- The operator's trace filter (Spec 16, merged in #838): its own act, from `main` after
  this one merges.
- Weaver Web's catcher: Weaver Web's, written against operator contract 8.5.
