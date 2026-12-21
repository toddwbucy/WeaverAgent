# Brief: the trace stream's contract test, loaded and full (2026-12-20)

Act S made the weaver-admin service the trace's custodian: it holds each agent's
trace in RAM, numbers and chains its lines, and sends them to Weaver Web's connector
on a feed, keeping each line until the connector says it is stored
(`weaver-admin-operator-contract` section 8.5). Its contract test is a catcher, under
`tools/trace-catcher/`, that speaks the feed from the connector's side against a live
install on a test machine, one row per clause of the clause list drawn from section 8.5
alone.

Act S's own children (CT1 and CT2) built the catcher and ran the rows the service
answers alone: 37 rows, 36 passing in the first live session, and the 37th led to the
`agent_unknown` refusal. This act runs the rest: the rows that need an agent loaded and
serving, and the rows that need its buffer full. The plan is the planning seat's,
accepted on 2026-12-19.

## The two children

- **CT3, the loaded rows.** A12; F02 to F11; E01 to E05, E07 to E14 and E16; M01 to M04
  and M06 (conditional); P01 and P02; T03, T06, the second half of T07, and T08.
  - **The agent is stood up by the repository's own verbs**: `create-agent.sh` with the
    stub SPU, `install-loop` with the harness's echo fixture carried in the bundle and
    judged by its sum, `seed` where a serving load needs a prompt, and load and unload
    through the service's control socket as the admin-con account.
  - **A turn driver** speaks the gate-world contract as the gate-con account, one line
    in and one line out, and the stub sets each line's size within the record's limit.
  - **What a live session settles is written as a probe**: F02 (which line is the
    load's first `event`), the load sequence (whether a schema or a prompt is needed),
    and F10 (2 s on the test machine's clock). Each row records what it read and
    asserts only what the contract fixes, and its fixture pins the rest.
- **CT4, the full buffer and the restarts.** B01 to B14 (B11 to B13 conditional, B14
  optional); T09, T10 and T11, which start from B02's state; and the rows that restart
  the service, kept together: N04 (a restart while loaded) and T13 (the service's
  `--trace-buffer` at three values).
  - **The 24 MiB machinery is built once**: a pump that keeps turns going until the
    held bytes pass a mark, a catcher that reads and never takes, and `taken` to a
    position. Each group of rows runs from one fill.

**N05 is not in this act.** Its row, an install that refuses to restart the service
while an agent is loaded, needs a built checkout on the test machine, which this act
does not lay. Both texts it reads are right: `update-stack.sh --install` unloads every
agent first, and the service's refusal guards the window where a root shell loads one
between that unload and the restart. The unload before the restart is pinned offline
by #861's test.

## The live session

One session on the test machine, after both children are graded, in six blocks:

1. install and stand-up: the carry set and the stub, two agents, the loop laid;
2. the service alone: I06, I07 and I10 on the first agent, and T14, first; then the
   other 33 service rows, so every fixture comes from one set and one session;
3. CT3's loaded rows at the default settings, P01 and P02 last;
4. CT4's buffer rows, grouped by the state each starts from;
5. the restart block: N04, then T13's three restarts;
6. the take-down, failed rows included.

A second session only re-runs rows stopped by the tools' own defects, each fixed with
an offline test and a perturbation in between. Each child's fixtures land as a commit
on that child after the session.

## Gates

As CT2's: the catcher's suites, test_plans and the workspace, a scan of every fixture
for any account, home, host or address of the test machine, and perturbations of the
gate client's framing, the loop's carry and its sum, the load helper's reading of
`ran`, the pump's marks and the restart drop-in's guard. The rows themselves are
perturbed live.
