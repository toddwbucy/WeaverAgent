# Brief: the setup walk lays the agent after Weaver Web's Confirm

Written 2026-12-12 for P2. P1 moved the walk into `deploy/appliance/` as it stood (#779),
and P2 stacks on it.

## Why

The appliance's setup walk ends after the pairing and a model step that only prints what
to do in Weaver Web. It never runs `create-agent.sh`, so no appliance gets an agent. On
2026-12-12 the operator approved the missing step: after the pairing, the walk waits for
Weaver Web's Confirm, reads the confirmed choices, runs `deploy/create-agent.sh`, and
reports the outcome to Weaver Web in the form `weaver-laid/1` (WeaverTools,
`docs/profiles/weaver-laid-format.md`, on its `main` since WeaverTools #63, merged at
`4cf760bf`).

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

## Ruled: January's layout and the home quota

On 2026-12-12 the operator kept today's layout for January: "yes we can do that after
January", of the home's move to the appliance's own disk. With the picks of the same day:

- **The layout is unchanged.** `create-agent.sh` lays one folder per agent,
  `<agent-directory>/<name>/`, holding the territory `weaver-<name>/` and the home `home/`
  side by side (its lines 61-65 and 750-755). `create-agent.sh` is not changed.
- **Route (a).** After the place step mounts the state drive, the walk writes the box's
  stack record's `agent-directory` as the state drive's place, so `create-agent.sh` lays
  the folder there. `decommission.sh` and the lifecycle verifier read the same key, so
  they keep finding the agent. The walk refuses to move the key while an agent's folder
  stands under the place it names.
- **Project quotas.** The walk formats the state drive with `mkfs.ext4 -O quota,project`,
  which gives the drive a project quota inode with no further option (measured with
  e2fsprogs 1.47.4). It mounts the drive with `prjquota` in fstab and at its mount.
- **The home quota is `--home-quota 2G`, a fixed default.** The state drive's floor is 10
  GiB (`STATE_MIN_GIB`). The home holds only what the agent writes through the gate's
  shell. The save points, the state room, the trace and the logs sit beside it on the
  same drive, uncapped. 2 GiB is a fifth of the floor, and leaves at least 8 GiB to them.
  A choice in Weaver Web, or a measured save point's size, can move it later.
- **After January** the home moves to `/home/weaver-<name>` on the appliance's own disk,
  and the state drive keeps `/var/lib/weaver/<name>/trace/` and `state/`. That is the
  ruling of 2026-11-26, its own act, not this one.

## Split: P2a, then P2b

The operator's word of 2026-12-12 at 01:58 UTC makes the layout the operator's choice,
ours the default, with room for the model the only hard floor. The act splits in two,
stacked on #779:

- **P2a, this pull request:** the step below on the default layout, two disks with the
  agent's folder on the state disk, with the project quota. It names admin-con's
  instance by the agent's raw name, never through `systemd-escape`, since WeaverWeb's
  unit reads `%i`, and check-parts' I6 moves to `%i` with it.
- **P2b, next:** the operator's layout. A folder on any disk is bind-mounted with
  `bind,nofail`, so the survey and Weaver Web need no change. The state disk's 10 GiB
  floor becomes a warning the operator may pass. The kept-disk rule for the agent's
  folder holds for a whole disk only. The refusals of one disk for both uses and of the
  system's own disk go, and the system's own disk is never erased.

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
- `--home-quota 2G`

How it runs depends on the walk's runner, which is set when the appliance is made
(`weaver-setup`, `check_runner`):
- **root:** the walk is root's own login, with no `SUDO_USER`, so it passes
  `--root-operator`.
- **sudo:** the walk runs through a person's account. `create-agent.sh` refuses
  `--root-operator` under sudo from another account (its lines 403-404). That refusal
  keeps the root's `operator` key naming the person who runs the agent, not root. So the
  walk runs `create-agent.sh` as `SUDO_USER`, without the flag, and `create-agent.sh`
  asks for sudo itself, as it does for any operator. Its environment is the person's,
  reset by `setpriv`. Root's run clears `WEAVER_ADMIN_CONFIG` and `WEAVER_STACK_RECORD`, so
  `create-agent.sh` sets up the agent where the walk looks.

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
  `create-agent.sh` over a root that stands. Where that run recorded `create-agent.sh`'s
  exit and outcome, its report is made from them and the streams it kept. Where it
  stopped before recording them, the root that stands is reported `refused` with no exit,
  since the format's `admitted` needs one. The format's two-reports rule then holds.
- A laying refused before `create-agent.sh` runs, another agent standing included, is
  reported `refused`, with no exit.

## What changes

- **`walk/weaver-setup`.** The step and its records. The state drive's format
  (`-O quota,project`) and its mount option (`prjquota`). The stack record's
  `agent-directory`, written after the state drive's place.
- **`make/check-parts`.** A7, the quota tools, takes the two `create-agent.sh` calls to
  cap a home that it did not yet require, `repquota` and `chattr`, beside `setquota` and
  `quotaon`. `findmnt` is already the walk's. The sealed image holds all four
  (`deploy/image-programs.txt`), so the making's packages do not change. I6 reads
  admin-con's config at `%i`.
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

- The home's move to the appliance's own disk, the ruling of 2026-11-26, after January.
- WeaverWeb's act 2: describe beside the live link, the `laid` stage, and its page.
- The unload's hash rule, whose questions are with the operator.
