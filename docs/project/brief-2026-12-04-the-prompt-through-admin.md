# Brief: the system prompt and a previous state through admin-con (act 5)

**Filed:** 2026-12-04. **Base:** `act/admin-prompt`, on `main` at `cffb87ef` (#726 merged).
**Authority:** the documents #715 merged on 2026-12-03 (`weaver-admin-operator-contract`
section 8.12, `weaver-admin-Spec` sections 2, 4 and 6, `weaver-admin-harness-contract`
section 3, `weaver-types-Spec` sections 2 and 4, `weaver-harness-Spec` section 6.1,
`weaver-harness-gate-contract` section 2 and `weaver-gate-Spec`), the operator's rulings
of 2026-12-02 that they record, and the planning seat's acceptance of 2026-12-04 of this
act's plan. Each decision below is marked with whose it is.

## What the act does

It makes #715 true in the code. Since act 7 an agent with nothing seeded runs with no
system prompt, and this act closes that window:

- The system prompt enters state through admin's `seed` verb alone. `seed` reads the
  prompt on standard input while the agent is unloaded and stands one run under the
  `Seeding` binding. That run raises no gate, forks no SPU and no loop, makes no
  generation, and enters the prompt as one turnless `message.system`. Its clean leave's
  save point holds the prompt, and every later load seats it.
- `read-prompt` reads back the prompt the next load seats, and `list-save-points` lists
  what a load can restore. `restore` names a save point on its standard input.
- The gate path for a prompt closes: every `system` line is refused, from every dialer.
  The declaration's `[restore]` and the store engine `none` retire.
- Admin-con reaches all of it through the service's version 4: `install_prompt`,
  `prompt`, `save_points` and `restore_named`.

Every sentence the code makes true is already merged. No child changes a Spec: where the
code falls short of what #715 says, the child fixes the code. **One exception**, the
planning seat's decision of 2026-12-04: C1 adds one sentence each to `weaver-admin-Spec`
section 4 (beside "a line written before the member existed"), `weaver-types-Spec`
section 4 (`SavePointReport.prompt`) and `weaver-admin-harness-contract` section 3 (the
report's `prompt`). They say that where a save point holds more than one prompt message,
the harness's report leaves `prompt` out, the manifest line carries no `prompt` member,
and `read-prompt` answers `PromptUnknown`. An agent seeded by more than one seeding turn
before this act seats several turnless messages, and "the sha256 of the prompt the run
seated" has no single value there. Nothing is refused and nothing is lost.

## The children

Each child is a draft pull request into the one below it, stacked in this order, and each
body lists the standing sentences it makes true (the Planner's ruling of 2026-11-25,
point 11).

| Child | What it does | Stands alone |
| --- | --- | --- |
| C1 | The floor and the save point's `prompt`: `SavePointReport.prompt` on the wire, the five answers (`PromptSeeded`, `PromptHeld`, `NoPrompt`, `PromptUnkept`, `PromptUnknown`), `SavePoints` with its line types, and the two refusals (`PromptRefused`, `RestoreUnnamed`). The harness reports the digest of the one prompt message the save point holds (this run's own seedings where it entered any, else what it seated), `null` where it holds none, and no member where it holds several. Admin writes `prompt` on each manifest line and reads its three states back. A restore's line keeps its source's state. | yes: no verb answers the new answers yet |
| C2 | Admin's two reads: `read-prompt` (`PromptHeld` and the bytes, `NoPrompt`, `PromptUnkept`, `PromptUnknown`) and `list-save-points` (`SavePoints`, `loadable`, `cut` at 64 KiB). Neither takes a lock or writes. | yes: nothing calls them but a root shell |
| C3 | The `Seeding` run and `seed`: `EnterBinding::Seeding { prompt }`, the harness's seeding enter and leave, and admin's verb in a new `prompt_seed.rs` (the frame on standard input, the judge, the locks, the kept copy `prompts/<sha256>`, the start step with no gate and no SPU, the clean leave, `PromptSeeded`). | yes: the gate path still stands beside it |
| C4 | The retirements and the restore by name: every `system` line refused, `[restore]` and `none` refused by name, admin's no-member paths removed, `restore` reading its name on standard input and recovering the room first, `deploy/turn.py --system` retired, and the deploy scripts swept. | no: it closes the path C3 replaces |
| C5 | The service at version 4: `install_prompt`, `prompt`, `save_points` and `restore_named`, fifteen grants, the sudo rules in `create-agent.sh`, and a short trial script for the run machine. | no: its asks reach C2's to C4's lines |

C3 lands before C4, so no head of the stack closes the gate path without `seed` open.

## What the code does today that #715 cannot ride on

These were read in the code at `cffb87ef`, not run, when the plan was written:

1. **No verb, answer or binding of #715 exists.** `surface.rs` has no `seed`,
   `read-prompt` or `list-save-points`. `EnterBinding` has `Serving` and `Diagnostic`
   alone. The service speaks version 3.
2. **`restore` reads the declaration's `[restore]`** (`main.rs`, `fn restore`) and takes
   no standard input. It takes the invocation lock alone, and does not recover the room
   first.
3. **The harness admits a `system` line from the operator's uid as the seeding turn**
   (`lifecycle.rs`), which `deploy/turn.py --system` sends.
4. **The store engine `none` parses**, and admin and the harness carry no-member paths.
5. **A dormant foundation module is already named `seed`** (`crates/weaver-admin/src/seed*`,
   ADMIN-SEED of `weaver-admin-Spec-amendment`), and `HolderVerb::Seed` already exists.
   The running parser does not select it.

## Decisions that stand

| # | Decision | Whose |
| --- | --- | --- |
| 1 | #715's `seed` is built in a new `prompt_seed.rs` on today's worker path. The dormant foundation module stays untouched, and `HolderVerb::Seed` is shared, one active at a time. One issue records that ADMIN-SEED's "refuse active or previously seeded chains" disagrees with "a new prompt replaces the old", for the cutover act to reconcile | the planning seat's, 2026-12-04 |
| 2 | Where a save point holds more than one prompt message, the harness's report leaves `prompt` out, no `prompt` member is written on the manifest line, and `read-prompt` answers `PromptUnknown`. One sentence each in admin Spec 4, types Spec 4 and admin-harness contract 3 says so: the act's one exception | the planning seat's, 2026-12-04 |
| 3 | The composition of a `Seeding` run (worker and member, no SPU) is an `#[ignore]` instrument under `unshare --map-root-user`. C3 reports it run or not run | the planning seat's, 2026-12-04 |
| 4 | `CLAUDE.md`'s "Until that code lands" sentences are listed in C4's body, and the planning seat takes them to the operator after the act merges | the planning seat's, 2026-12-04 |
| 5 | C4 splits into two children only past 100 files, said at C3's report | the planning seat's, 2026-12-04 |
| 6 | The live trial is not run in this act, and C5's body says so. C5 carries a short trial script for the run machine | the planning seat's, 2026-12-04 |
| 7 | C1's report gives the exact spelling of the new answers and of `loadable`, from which Weaver Web is briefed | the planning seat's, 2026-12-04 |

## The rules this act makes true

| Rule (the operator's, 2026-12-02) | Child |
| --- | --- |
| The prompt changes only while the agent is unloaded | C3 (`seed` takes the run lock and answers in S0 and S0d only), C4 (no live path through the gate) |
| Seeding makes no generation | C3 |
| A new prompt replaces the old | C3 |
| A listing plus a restore by name | C2, C4, C5 |
| The declaration's `[restore]` retires | C4 |
| Every agent has a state member, and `none` retires | C4 |
| Every administrative task goes through admin-con | C5 |

## What is out

- The live restore into a running agent: A5's, with the decode seam's `Reopen`.
- ADMIN-SEED of `weaver-admin-Spec-amendment`, its state-seed/1 and its certificate: the
  foundation cutover's.
- What version 4 does not open: a removal of a save point, a save point's bytes, the
  prompt of any save point but the next load's, an edit of the declaration, and a
  diagnostic load.
- WeaverAnalysis's and the preload door's sides.
- The live trial: a `seed` through admin-con on a deployed agent, then a load whose
  identity recall's `seated` equals the seed's sha256. It needs a carry and a model, and
  C5's body says it is not run.

## Gates per child

`process/gates/lock.sh`, fmt, clippy at `-D warnings` for each crate touched, the
workspace's tests with a private target directory, the state member's no-engine gate
where `weaver-state` is touched, and `deploy/test_plans.py`, on the committed head. Each
child's perturbations run in a scratch worktree at its head, each watched to fail.
