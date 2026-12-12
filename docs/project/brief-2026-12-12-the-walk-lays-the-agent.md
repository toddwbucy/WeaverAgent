# Brief: the setup walk lays the agent after Weaver Web's Confirm

Written 2026-12-12 for P2. P1 moved the walk into `deploy/appliance/` as it stood (#779),
and P2 stacks on it.

## Why

The appliance's setup walk ends after the pairing and a model step that only prints what
to do in Weaver Web. It never runs `create-agent.sh`, so no appliance gets an agent. On
2026-12-12 the operator approved the missing step: after the pairing, the walk waits for
Weaver Web's Confirm, reads the confirmed choices, runs `deploy/create-agent.sh`, and
reports the outcome to Weaver Web in the form `weaver-laid/1` (WeaverTools,
`docs/profiles/weaver-laid-format.md`, in draft as WeaverTools #63).

## Ruled

- **One creation stage, after Confirm** (the operator's pick of 2026-12-12). Weaver Web's
  Spec is brought to match.
- **The accounts** (the operator's ruling of 2026-11-26). A one-agent appliance has six:
  `weaver`, `weaver-admin`, `weaver-admincon`, `weaver-gatecon`, `weaver-<name>` and
  `weaver-<name>-state`. `create-agent.sh` makes the agent's two.
- **What follows the laying.** Starting and stopping the agent is loading and unloading it
  through admin (the appliance profile, section 3). The walk lays the agent, reports, and
  stops. Weaver Web then installs the loop, seeds the prompt, and loads, each through
  admin-con. The walk loads nothing.
- **The WeaverWeb `%i` question goes to WeaverWeb** (the Planner, 2026-12-12). The walk
  does not work around it.

## Open: the layout and the home quota

The operator is asked again. P2's code waits on the answer.

- **The ruling of 2026-11-26** puts the agent's home at `/home/weaver-<name>` on the
  appliance's own disk, and `/var/lib/weaver/<name>/trace/` and
  `/var/lib/weaver/<name>/state/` on the state drive. It says the operator may move the
  home to another drive later.
- **`create-agent.sh` today** lays one folder per agent, `<agent-directory>/<name>/`,
  holding the territory `weaver-<name>/` and the home `home/` side by side
  (`create-agent.sh` lines 61-65 and 750-755, citing the layout of 2026-11-16). Its
  `--home-quota` (#585) caps that home with an ext4 project quota, which needs the home on
  ext4 mounted `prjquota`.
- **The picks of 2026-12-12** were made on the premise that the home lies on the state
  drive. On it, the stack record's `agent-directory` names the state drive's mount (route
  (a)), the walk formats the state drive with project quotas and mounts it `prjquota`, and
  the walk passes `--home-quota` at a fixed default.
- **On the ruling of 2026-11-26 instead,** `create-agent.sh` lays the home and the
  territory apart, on two disks. That is a change to `create-agent.sh`,
  `decommission.sh` and the lifecycle verifier, with their tests. It is a separate act
  ahead of P2, sized after the answer. The home quota then caps a home on the appliance's
  own disk, whose filesystem the image's making chooses.

**P2's part, whichever layout stands:** the walk tells `create-agent.sh` where to lay the
agent and, where the layout carries one, the quota. That is the stack record's key, the
state drive's format and mount options, and one flag.

## The step

**When it runs.** After the pairing is recorded and the model step has printed its words.
A rerun that finds the pairing recorded and no laying recorded comes back to the step.

**It waits for Confirm.** WeaverWeb's act 2 admits `admin-con setup describe` beside the
live link. The walk asks every 15 seconds, and the operator's Enter asks at once.
`describe`'s `laying`, absent until Confirm, carries what `create-agent.sh` takes: the
`tuple`, `artifact`, `sha256`, `file_type`, `adapter`, `devices`, `context_capacity`
and `turn_context` (WeaverWeb's Spec, the setup's describe). Until act 2 is live,
`describe` is refused while the link is up, so P2 is drafted against act 2 and stays a
draft until a live run shows it working.

**It runs `create-agent.sh`.** The arguments are:
- `<name>`, the instance the walk paired
- `--artifact <models drive>/<artifact>`, `--sha256`, `--file-type`, `--devices`,
  `--context-capacity` and `--turn-context`, and the adapter's four where the tuple holds
  one
- `--connector-role operator`, `--apply`
- the layout's flags, open above

How it runs depends on the walk's runner, which is set when the appliance is made
(`weaver-setup`, `check_runner`):
- **root:** the walk is root's own login, with no `SUDO_USER`, so it passes
  `--root-operator`.
- **sudo:** the walk runs through a person's account. `create-agent.sh` refuses
  `--root-operator` under sudo from another account (its lines 403-404). That refusal
  keeps the root's `operator` key naming the person who runs the agent, not root. So the
  walk runs `create-agent.sh` as `SUDO_USER`, without the flag, and `create-agent.sh`
  asks for sudo itself, as it does for any operator. The walk clears no variable.

**It tells admission on disk** (`weaver-laid/1` section 1). Under the walk's own lock:
- it looks for `<WEAVER_ADMIN_CONFIG or /etc/weaver/admin>/<name>` before the run
- it runs `create-agent.sh`
- it looks again after

It keeps the whole output in its log, and the report's `lines` by the format's rule.

**It reports and restarts the link.**
- It sends `admin-con setup report --stage laid` with the report on standard input,
  WeaverWeb's act 2 stage, admitted after Confirm.
- It then starts admin-con's instance again, so a fresh hello reads the new agent's
  grants, and waits for the link's admission line.
- It writes its record `laid` last.

A refused laying shows the `REFUSED:` and `STANDS MADE:` lines, starts the link again,
and stops with the words to run the walk again.

## The state table

The walk's records live under `/var/lib/weaver-setup/`.

| State | Recorded by | Events | Next |
| --- | --- | --- | --- |
| paired | `paired` | the model step's words printed | waiting |
| waiting | `paired`, no `laying` | describe has no `laying` | waiting |
| waiting | | describe has `laying` | laying |
| waiting | | the operator stops the walk | waiting, on the next run |
| laying | `laying`, the tuple's id | `create-agent.sh` runs under the lock | reported |
| reported | `laying` | `admitted` or `laid` sent | link up, then `laid` |
| reported | `laying` | `refused` sent | waiting, on the next run |
| laid | `laid`, last | any run | finish, nothing more |

**Invariants:**
- No laying runs without the walk's lock.
- `laid` is written only after the report is accepted and the link is admitted.
- A rerun finding `laying` without `laid` reports what it finds on disk, and never runs
  `create-agent.sh` over a root that stands. The format's two-reports rule then holds.

## What changes

- **`walk/weaver-setup`.** The step, its records, and the state drive's format and mount
  options as the layout's answer requires.
- **`make/check-parts`.** The programs the step calls join the walk's list. Where the
  layout keeps the quota, that means `setquota`, `repquota`, `chattr`, `lsattr` and
  `findmnt`.
- **`tests/test-walk.sh`, `tests/perturb-walk.sh` and `transcripts/`.** A case for every
  row of the state table, and a perturbation for each refusal and each record. These use
  a stand-in `create-agent.sh` and a stand-in `admin-con` that print what they were
  given.
- **`README.md`.** The step, the records and the runner's two calls.

## Acceptance

- The four suites pass, with the new cases and every new perturbation row CAUGHT.
- The transcripts are regenerated, and the diff names only the new step's lines.
- A live run on an appliance shows the step working, against WeaverWeb's act 2: laid,
  reported, the link admitted, then a load from Weaver Web. Until that run, the pull
  request stays a draft.

## Not in this act

- The layout's change to `create-agent.sh`, if the answer needs one. That is its own act.
- WeaverWeb's act 2: describe beside the live link, the `laid` stage, and its page.
- The unload's hash rule, whose questions are with the operator.
