# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this repository is

`WeaverAgent` is one agent of the WeaverTools suite, singular by the operator's ruling of
2026-10-02 (it was `WeaverAgents`): a Rust workspace of thirteen packages, eleven of them
the agent's, that builds the deployable proto-stateful agent, plus the documents that
authorize its code and the deploy scripts that install it on a box. It was
split out of the monorepo `toddwbucy/WeaverTools-old2` on 2026-09-30 (root commit
`a9d9827`, no history on `main`; the local `seed-history` branch holds the monorepo's
history and is never pushed).

Two sibling repositories left the monorepo in the same split and are met only across a
process or a network boundary, never linked:

- `toddwbucy/WeaverAnalysis`, the analytical tools over the trace, driver and reader of
  the diagnostic record. Out of this tree's boundary; its Spec forbids any `weaver-*`
  dependency.
- `toddwbucy/WeaverWeb`, the fleet: it connects to many agents and manages them,
  orchestrating the primitives this repository exposes. Its connectors (gate-con and
  admin-con) run beside the agents as their own service users, one of each per box (the
  operator's rulings of 2026-11-26). Their code stands here since the operator's
  approval of 2026-12-29, the one exception to the rule below, and they are no part of
  the agent: they still run as their own service users, start under the operator's
  provisioning, and are never started by admin. Gate-con reaches
  each agent's gate socket. Admin-con asks the `weaver-admin` service on its socket and
  reads the trace on the service's feed; the service, under the box's `weaver-admin`
  account, runs admin's fixed command lines through each agent's strict sudo rule. The
  agent's lifetime is its own root-owned
  delegated scope's, which admin's start step asks PID1 for and moves into (#166,
  `weaver-admin-Spec` section 6.1), so a load through admin-con stands as an
  operator's does. The role map that bounds them is the box's
  (toddwbucy/WeaverTools#6).

The rule that drew the line: a crate a consumer meets across a network boundary gets its
own repository; the agent keeps everything interior. The suite-level documentation
repository (`toddwbucy/WeaverTools`) holds `experiments/` and will hold the vision, the
cross-repository contracts and the process documents. Until it does, those live here.

Issue and pull request numbers in inherited code and documents (`#689`, `#551`, ...) are
monorepo numbers. Its 31 open issues were transferred to this repository on
2026-09-30 and carry new numbers there. A `toddwbucy/WeaverTools` reference in a
document or code written before 2026-09-30 means the monorepo; this file uses the name
for the suite repository.

All of these repositories were **public** on 2026-09-30. Check rather than assume:
`gh repo view toddwbucy/WeaverAgent --json visibility`.

## The deliverable

**A deployable proto-stateful agent that completes a turn end to end against a real
local model and emits a clean, turn-bracketed, correctly-custodied trace.** The trace is
the primary artifact, not a diagnostic. `docs/crates/weaver-agent-PRD.md` is the apex:
the deliverable, the five invariants, the lifecycle and the enforcement posture every
other document answers to.

**Proto-stateful, not stateless** (PRD section 2, on the rulings of 2026-08-01 and
2026-10-02). The agent holds real state within and across sessions, under custody, and
no memory yet. State management (the loop, its in-memory store and its save points, #1)
carries across sessions; the hot KV cache (an optimization whose owner, flush trigger
and forbidden touchers `weaver-spu-PRD` names) lives within one. Memory, consolidated
and lossy, is still to come. "Stateless" anywhere outside a record of the rename is stale.

**Correctly custodied** means the agent cannot reach its own record: the stream lands
behind a boundary the kernel enforces.

## Architecture

A deployed agent is a set of processes on one machine, with the declaration electing
which ones stand. Admin's start step stands the worker, and the state member where
the declaration elects it. The worker forks the SPU, the gate and
any further organs the declaration names. `weaver-admin-Spec` section 6 and
`weaver-coordinator-Spec` section 2 are the authority on the exact set, and this file
does not count it. Beside them stands its own `weaver-admin`, the
agent's lifecycle driver and management plane. Admin runs per verb as root, from the
operator's root shell or, for the `weaver-admin` service that admin-con asks, through a
strict sudo rule that grants fixed command lines with no caller-chosen argument, and is
not resident while the agent serves. The service is resident, a systemd unit of the
box and not of the agent. No supervisor is part of the agent. By the Spec
merged in #72 (2026-10-03), the agent leaves systemd: admin's start step does custody
itself, and restart or hardening belongs to whoever packages the agent. The code
landed in #75, #77, #80 and #79. The verbs
are the application layer's primitives, and their orchestration is interior to the
agent. Every organ is one agent's own: a second agent gets its
own set, and managing several agents belongs to WeaverWeb or a separate application, not
to admin (operator's ruling of 2026-10-01). Every seam that crosses a process
line is a Unix domain socket, and there is no listening network socket anywhere.

```text
                weaver-admin  (the agent's management plane: per verb, as root)
                      |
   world --> weaver-gate --> [ worker: weaver-coordinator + weaver-trace + weaver-diagnostic ]
                                   |                 |
                              weaver-spu        weaver-state
                            (the decoder)     (session store)
```

- **`weaver-coordinator`** is the content-neutral switchboard: it holds the sockets, routes
  between organs, authors the trace, and holds no opinion about content. Its
  `src/bin/worker` is the composition root, run under the agent's uid by admin's start
  step. No loop is compiled into it: an agent's loop is the Python file laid in its loop
  folder, run as its own confined process by `loop-runner/` through
  `weaver-loop-launch` (`weaver-coordinator-loop-contract`). `create-agent.sh` lays
  none, and `templates/` holds one to install. The workflow documents are under
  `docs/crates/weaver-coordinator/Loops/`.
- **`weaver-trace`** writes the record, one event per line in canonical form, and tees
  it across the custody boundary. **`weaver-diagnostic`** is the harness's third member
  and writes the diagnostic-trace (residual readouts) beside it.
- **`weaver-spu`** holds the model. One binary the harness forks and execs; the seam is a
  socket, and nothing links the crate. A second bin, `weaver-spu-classify`, sits behind
  the `cuda` feature (Spec section 11). Backends: `gguf` (llama.cpp,
  on by default, builds the C++ toolchain) and `cuda` (candle plus the crate's own
  kernels under `kernels/`; `build.rs` compiles them only when the feature is on).
  `kernels/PROVENANCE.md` records what hardware has run what.
- **`weaver-gate`** is the world-facing organ: it admits a dialer by uid, relays one JSON
  line in and one out, and holds the tool hooks.
- **`weaver-state`** is state management's store: an in-memory embedded SQLite in the
  state member's process, with save points (#58). postgres is retired and removed (#85),
  and the embedded engine is the local-first deployment's implementation behind the
  harness-state contract (#86).
- **`weaver-admin`** is one agent's organ, invoked by the operator per verb: it reads only
  that agent's config root `<base>/<agent>/` (base from `WEAVER_ADMIN_CONFIG`, default
  `/etc/weaver/admin`), opens its trace sink and hands it to the worker, and names its
  SPU by that root's `spu-binary`. Its start step takes the run lock and stands the
  agent's processes as the declaration elects them (Spec section 6, #72).
- **`weaver-internal`** holds the loop's inward callables (the calculator), which hold no
  process. **The gate is the agent's boundary** (the operator's ruling of 2026-10-15,
  #172): every tool on its far side is external, the shell the gate runs per call
  included, and a new tool defaults to external unless it bears directly on the loop.
- **`weaver-shell-con`** is the gate's first registered tool, external to the agent: it
  runs the agent's Python and writes its files under its own account, where the
  declaration elects it (`weaver-gate-shell-con-contract`).
- **`weaver-traits`** and **`weaver-types`** are the floor: messages, providers, tools,
  identities, the wire and the agent declaration parser (`config` feature).
  They compile on stable and are demand-derived from what the organs need.

Cargo edges run downward only: every crate links at most the floor, the harness links
its members `weaver-trace` and `weaver-diagnostic` and also `weaver-internal`,
`weaver-state` links `weaver-trace` for its tests alone, and no organ links another
organ. Each crate's manifest test reads its own manifest to pin its part of that shape: a
`tests/manifest.rs` in every crate but `weaver-state`, whose test is
`trace_is_a_dev_dependency_only` in `src/tests.rs`.

### Where the documents are

`docs/crates/` has the shape of `crates/` (the operator's ruling of 2026-10-13): one
folder per crate at the top level, `docs/crates/<crate>/`, holding that crate's PRD
(charter) and Spec, so a document maps to the code it governs. No crate's documents sit
under another crate's folder, and `DocsMirrorTests` in `deploy/test_plans.py` pins the
shape. The exceptions are `contracts/`, the apex `weaver-agent-PRD.md`,
`weaver-analysis/`, which has no crate here, and `state-management/`, the PRD and
Specs of a domain that spans several crates (the operator's ruling of 2026-10-19:
cleared documents only, the rest staging in `docs/state-management/`); a crate's
folder may also carry what its crate holds beside its two documents
(`weaver-coordinator/Loops/`, for example). Every seam has a contract under
`docs/crates/contracts/`. Four of them are cross-repository (`weaver-gate-world`,
`weaver-admin-operator`, `weaver-analysis-state`, `weaver-analysis-web`) and are
destined for the suite repository. `docs/crates/weaver-analysis/` and the two
`weaver-analysis-*` contracts were copied from WeaverAnalysis. On the operator's
ruling of 2026-10-20, this repository's `weaver-analysis-state` contract is
authoritative and WeaverAnalysis mirrors it until the suite repository takes
ownership. The remaining copies have no ownership ruling. Every edit names which
copy it changes.

`docs/technical/` is a dated, non-normative reader's snapshot (`index.md` first),
behind the code in many places. `docs/project/` holds handoffs, audits, sketches and the
vision, and the most recent handoffs are the fastest way to learn where the work stands.

The Python SPU and Python worker retire on the operator's ruling of 2026-10-20 (#180).
The remaining runtime is the Rust worker and organs with their engine and system
libraries, and the Python interpreter the loop and the runner use.

## What governs the work

**The four process documents in `process/` outrank this file**:
`WeaverTools-Working-Process` (phases, seats, gates, current position),
`WeaverTools-Document-Format`, `WeaverTools-Working-Rules` (editorial),
`WeaverTools-Handoff-Format`. They change often; read the file, not a remembered version.

The program is in **phase three, coding**, under gates H1-H5 of Working Process
section 6. **A merged Spec authorizes code** (H1), and where code and a Spec disagree
the act changes whichever is wrong in the same act, contracts included and reaching
every party. A new capability is a Spec gap and the operator's ruling.

**The knowledge graph, HADES, ratification, the census and assertion records are all
suspended until release**, on the operator's ruling of 2026-09-27. Existing
`//! conforms:` headers stay unmaintained, new code owes none, and `.hadesignore` and
`process/ingest/chunk_plan.py` are dormant. **The conformance check meanwhile is review
against the Spec sections a pull request names.**

## Commands

Toolchain `nightly-2026-02-13` with rustfmt and clippy, pinned in `rust-toolchain.toml`,
edition 2024. Run from the repository root. `--locked` goes on every cargo command that
resolves; without it cargo repairs the lock in place and the gate answers about a tree
the repository does not record. `fmt` resolves nothing and takes no flag.

```bash
process/gates/lock.sh                                    # first: 0 in step, 1 drift, 2 unchecked
cargo build --workspace --locked
cargo test -p weaver-coordinator --locked                    # one crate
cargo test -p weaver-coordinator --locked <name_fragment>    # one test by substring
cargo test -p weaver-state --no-default-features --locked # no-engine startup gate
cargo clippy -p <crate> --all-targets --locked -- -D warnings
cargo clippy -p weaver-spu --all-targets --features cuda,gguf --locked -- -D warnings
cargo fmt --all -- --check
python3 deploy/test_plans.py                             # the deploy scripts' gate, no sudo
```

**Gates run with a private target directory.** On the hypervisor `CARGO_TARGET_DIR` points every
checkout at one shared directory, and cargo leaves a crate's path out of its artifact
hash, so two checkouts of the same source share one test binary with the first
checkout's compile-time paths baked in: a worktree's tests can run another checkout's
binary and fail on fixtures that are not there. Set `CARGO_TARGET_DIR` per checkout for
any gate or grade, outside the home directory (a test that runs inside a user namespace
maps to an unprivileged uid that cannot traverse `/home/<operator>`), and say which
target a gate line used.

`lock.sh` compiles nothing and runs in under a second. Its 0 and 1 are definitive; 2
means the gate could not run (cold cache, network needed, unreadable manifest), so the
lock is unchecked rather than clean. Its header carries the measurements.

**Workspace-wide `cargo test --workspace --locked` compiles and passes** (since #37), and
no test here reads WeaverAnalysis's checkout: `crates/weaver-types/tests/fixtures/`
holds this tree's own diagnostic declaration, carrying no identity, in the declaration
grammar of 2026-10-06, on the operator's ruling of 2026-10-05 that WeaverAnalysis
conforms to the trace this repository produces and not the other way around.

The state member's preload-door suites (`crates/weaver-state/src/preload_door.rs`) drive
the door with an in-tree client and run as `#[ignore]` instruments under a watch that
re-executes them inside `unshare --map-root-user`. They need neither PostgreSQL nor
WeaverAnalysis.

The deploy scripts already select crates: `deploy/bootstrap-stack.sh` and
`deploy/update-stack.sh` test `weaver-trace`, `weaver-coordinator` and `weaver-state` with
`weaver-state/sqlite`, then build the workspace in release with `weaver-spu/cuda` added,
because every engine an agent may elect must be compiled in or the member refuses that
agent at load.

**`weaver-spu`'s gate carries `--features cuda,gguf`.** A bare run leaves
`decoder/native.rs`, `decoder/native_pair.rs` and every test reaching them uncompiled,
and they are where the device is touched. The device is the hypervisor lane: a seat that
cannot compile the feature does not gate the crate and does not land acts in it. The
development laptop has compiled it (nvcc present, CUDA 13.4, Blackwell card, 2026-09-25) and that
fact does not move the lane.

**The clippy gate is the crate touched, not the workspace.** A crate that fails under
`-D warnings` does not compile, so its dependents are not linted at all and a
`--workspace` run answers a smaller question than one run per crate. Issue #471 in
the monorepo was the register of per-crate counts; counts are per box and none is
written here.

### Deploying and driving an agent

`deploy/REDEPLOY.md` (a box from scratch) and `deploy/HowToDeployANewAgent.md` (one
agent on a standing stack) are the runbooks. `HowToDeployANewAgent.md` runs ahead of the
project and is subject to change: it is only as authoritative as it remains functional,
never above a Spec or a live run, until the repository is locked down (the operator's
word of 2026-10-15). sqlite is the state engine. postgres is
removed (#1, reversing #38, and #85): the scripts neither build nor provision it, and
`create-agent.sh`'s `--engine` defaults to sqlite and refuses an engine this build does
not provide. `create-agent.sh` lays each territory out by group and lays no
trace file or trace group, since the record streams to the weaver-admin
service's intake; small fixes are #39. The scripts are
`bootstrap-stack.sh`, `update-stack.sh`, `create-agent.sh`, `verify-load.sh`,
`decommission.sh`, and `deploy/turn.py <agent> "<text>"` sends one turn through a
loaded agent's gate as the box's gate-con account, the one uid the gate's rule names
(its head gives the command). **The system prompt is
state** (the operator's ruling of 2026-10-06, #76): the declaration carries no identity,
and every load seats what the state member holds. **It enters state through admin**
(the operator's ruling of 2026-12-02): admin's `install-state` verb reads it on standard
input while the agent is unloaded and stands one `Seeding` run with no gate and no
generation, reached by admin-con's `install_prompt` or from a root shell, and
the gate refuses every `system` line. The prompt holds no control character but tab,
line feed and carriage return, and is at most 32768 bytes counted as JSON escapes it
(#743, `weaver-admin-operator-contract` section 8.12). `deploy/turn.py --system` is
retired. A previous state
loads by name the same way: `list-save-points` names the published save points, and
`restore` takes one by name on standard input, then `load`
(`HowToDeployANewAgent.md` section 5). The declaration's `[restore]` is retired, and a
declaration that still carries it refuses `ConfigInvalid` naming `restore`. The installed stack lives under
`/etc/weaver/admin/<agent>/` (each agent's config root), `/etc/weaver/stack/` (the
scripts' record of the install, which admin never reads) and `<prefix>/bin`. **The
whole agent lives in its territory** (the operator's ruling of 2026-10-07, #1),
`<agent-directory>/<agent>/weaver-<agent>/`, beside the agent's home in its folder
(#578; `/var/lib/weaver-agent` by default), root-owned, which the root's `territory`
key names:
the declaration `agent.toml` (edited with `sudoedit`), the prompt draft
`system-prompt.md`, `admin.log`, `worker.log`, `save-points/` with the published save
points and their manifest, and the member's room. The territory is
`root:weaver-<agent>-state 0710`: the member passes to its own room by that group, and
the operator and the box's `weaver-admin` account join it for passage. The declaration,
the prompt draft, the logs and `save-points/` are grouped to the access group
`weaver-<agent>-admin`, which reads them and never writes, and which the member is not
in, and the member's room is the member's own, `0700`. Each agent runs under its own OS
user, started by admin's start step, with no systemd unit. `create-agent.sh` writes the
strict sudo rule that grants the box's `weaver-admin` account the agent's lines. Taking
down a single agent is by hand, `HowToDeployANewAgent.md` section 7 (#35).
**No old layout is carried forward** (the operator's ruling of 2026-10-08, #1): an agent
made under an earlier layout or declaration is taken down and recreated with
`create-agent.sh`, and admin and the scripts refuse it by name. `deploy/verify-lifecycle.sh`
drives a throwaway agent through the lifecycle (plan by default, `--apply` to act,
`--keep` to stop with it loaded for the checks it cannot make). Its `--apply` stops at
the first load today, since it lays no loop (its head). Run logs of redeploys are kept
under `docs/project/redeploy-*.md`.

**A verifier is graded against live shapes before it is trusted.** Its event fixtures
come from a real trace and its refusal orders from admin's code, it runs live at the
first opportunity, and every run's console output goes to a file from the first run
(`--apply 2>&1 | tee <file>`). Five of the six defects the first live runs of the
lifecycle verifier met on 2026-10-12 and 2026-10-13 were the verifier's own. After a
fix, the steps that follow it are read against the code before the next run, so one
run does not stop on one assumption per round.

**Shell rules the deploy scripts have paid for.** A variable never carries a name bash
owns (`LINES`, `COLUMNS`, `SECONDS`, `RANDOM`): bash rewrites `LINES` to the terminal's
height after any external command. A pipeline under `pipefail` never ends in a consumer
that stops early (`grep -q`, `head`), because the producer's SIGPIPE fails the pipeline.
A test of a script models the real signal source (a terminal's process-group signal,
sudo's pseudo-terminal, a pipe closed early), not the script alone.

### Reading command output

Cargo writes diagnostics to stderr, so a pipe without `2>&1` prints a clean nothing
for a failed run. A crate that fails to compile emits no `test result` line at all, so
check the exit status where the answer matters. Verbose output goes to the scratchpad
and is grepped there; a file already read is re-read with `sed -n`, never `cat`.

```text
cargo test -p <crate> --locked 2>&1 | grep -E '^test result|FAILED'
cargo build --locked 2>&1 | grep -E '^error' -A4
cargo clippy -p <crate> --all-targets --message-format=short --locked -- -D warnings 2>&1 \
    | grep -cE '^crates/.*: error:'     # a run that fails for a non-lint reason reads 0 here
```

**Never `git checkout -- <file>` to undo an experiment.** Copy the file aside and copy
it back.

## Seats and the pull request path

Two Claude Code sessions and the operator (Todd), who closes every loop. The
**Planner** (development laptop seat) plans, grades drafts and handles third-party review; the
**Executor** (hypervisor seat, or a `-executor` session) writes code on a branch from
`main`, from a worktree, and opens a **draft** pull request. Nobody pushes to `main`
directly: it is branch-protected (a direct push was refused on 2026-09-30), so edits to
this file and `AGENTS.md`, which are the Planner's, also go through a pull request.

1. Gates first: `lock.sh`, fmt, clippy for the touched crate. Then the Executor's
   self-check, the first of the four reviews of the Working Process section 6: the
   `code-review` skill invoked with the worktree path, the diff range and the level as
   its arguments (it reviews the session's directory otherwise, and a level typed
   outside its arguments is not parsed), and verification before completion invoked,
   not followed in shape: the suite is run before the commit that claims it.
2. The Planner grades the draft against a clean extract of the head. The body carries
   `Implements: <Spec> <sections>`, and each named section gets one verdict: conforms,
   drifted (fix the code), better way (change the Spec in the same pull request, a
   design change going to the operator), or Spec gap (extend the Spec, the operator's
   ruling). **Conforms about a behaviour needs a test, not a reading.**
3. The Planner undrafts. That fires Codex's review; a draft gets no pass. A clean pass
   edits the summary comment in place and posts no thread; findings arrive as review
   threads, sometimes a minute after the summary row flips: wait past the flip, then
   list the threads created since the push from the GraphQL thread graph (the REST
   comment listing paginates at thirty). **Codex also posts findings as issue
   comments on the pull request**, which neither the thread graph nor the merge state
   shows: list the issue comments since the push as well. `main` requires every
   conversation resolved, so an answered thread is resolved by id. `BLOCKED` means only that some protection
   holds the merge: here, with no required reviews or checks, it is usually an
   unresolved thread, but read the branch protection when it is not.
4. Every finding is graded and answered on the pull request, fixed or declined with the
   reason. A finding names one site of its class: grep every consumer of the same
   shape in every file of the act and table each site in the body before the next
   pass. Each push to an undrafted pull request fires another pass.
5. **A severity line is agreed before review starts** and held: a finding that would
   bite in normal use, lose state or restore stale state silently, or cross a privilege
   boundary is fixed; documentation and consistency findings are batched; crash windows
   and exotic races are filed. Each finding is sorted into one of those five buckets as
   it lands, and the rounds' convergence is judged by the Working Process's rule. Before
   each push, name the new surface the fix creates (a limit, a refusal, a state) and
   trace every caller of it.
6. **A design change during review is its own pull request.** A ruling that adds a
   layout, a protocol or a limit mid-review is parked on a branch and landed separately;
   #94 carried three such changes and ran thirty rounds. A cross-process protocol gets
   a state table (states, the events each actor may cause, the invariants) in its Spec
   before any code.
7. Only the operator merges, unless the operator asks the Planner to merge one. The body names every issue it closes (`Closes #N`) and
   every epic item it closes or moves, or says in one line that it answers nothing.
   After the merge the Executor ticks each named item on its epic with the merge
   commit; an epic closes only when its checklist is empty or annotated.

Commit subjects carry `code:`, `docs:` or `process:`.

## Enforcement

Per `weaver-agent-PRD` section 11, what actually catches defects:

- **Compile-time pins** for invariants that are type properties. A runtime test cannot
  pin the absence of a trait impl.
- **Perturbation-verified tests** for invariants that are behaviours: confirm the test
  fails when the property is removed. A test that passes either way converts
  "unenforced" into "documented as enforced", which is worse than no test.
- **Human and Codex review**, read as above.
- **Clippy at `-D warnings`, per crate, at the point of an act.**

A clean automated gate is evidence the gate did not fire, not evidence of correctness.

## Police call

**An act picks up the litter it walks past**: a stale count, a doc comment on the wrong
item, a usage line printed twice, a claim the next file disproves. Fix it where found and
name it in the pull request body. The line is whether the fix needs a decision: a
ruling, a Spec election, a new instrument, a test that does not exist yet is a
construction site and becomes an issue carrying what was measured. A subagent working
under a do-not-touch list reports what it found; the coordinating seat fixes it in the
same pass.

## Experiments

`experiments/` left this tree for the suite repository on 2026-09-30, and the process
documents, `.hadesignore` and several project documents still say it is here. A run's
evidence lives in its deposit under `weaver-testing/` on the shared bulk store (the hypervisor
exports it over NFS, the development laptop mounts it), and a repository carries only the result
note and the scripts that produced its figures, on the operator's word of 2026-09-28.

## Conventions

- ASCII only, no em-dashes (use ` - `). Absolute dates (`2026-09-30`). No dated banners
  or header histories; git is the archive, so superseded text is removed, not struck.
- Canonical vocabulary is `trace` / `state management` / `memory`: three layers with
  authority running downward, on the operator's ruling of 2026-10-02.
  - The **trace** is what happened: append-only, and lossless for every event it
    admits but where a loss is stated: records still queued when a worker dies are
    forfeited (`weaver-trace-PRD`), lines a full buffer drops under `mark_gap` are
    counted by a `gap`, and lines the service held at its stop are lost
    (`weaver-admin-operator-contract` sections 8.5.1 and 8.5.5). It is the floor
    under everything.
  - **State management** is what is supposed to happen, reconciled with what did, turn by
    turn. It is built from the trace's tee and rebuildable from it, and its schema,
    classifiers and re-rankers are the enforcement.
  - **Memory** is a lossy compression of state, written only by sleep-cycle
    consolidation, where patterns, strategies and the constitution are held.

  Memory proposes and state enforces. A live write or query, such as `/remember` or
  `/do-you-remember`, is state management, never memory. No Id/Ego/SuperEgo or Freudian
  framing in prose or code. Publish-destined prose uses these three words, not organ
  names.
- A ruling is a claim about the whole corpus, so an act that lands one ends with a
  whitespace-normalized sweep for every wording it retires, this file included.
- `latency is the enemy of agency`: prefer the shorter abstraction, Unix sockets over
  the network stack, subprocess CLI over MCP.
- Internal traffic never touches the network stack, and a consumer never links an
  interior crate. Internal IPC is `SO_PEERCRED`-verified.
- Publish boundary: no commercial, GTM or strategy material and no single-operator
  versus multi-tenant distinction in anything destined to be published. Check
  visibility with `gh repo view`; never assume it.
- No document edits under `docs/crates/weaver-analysis/` or the two analysis contracts
  without saying which copy you changed.
