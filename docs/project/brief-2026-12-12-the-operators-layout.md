# Brief: the operator's layout at the setup walk's disk step

Written 2026-12-12 for P2b, stacked on P2a (#780), which stacks on #779.

## Why

The operator's word of 2026-12-12 at 01:58 UTC: the layout is the operator's choice, ours
the default, and room for the model the only hard floor. The walk today allows one layout:
two whole disks besides the system's own, the state disk at least 10 GiB. Five refusals
hold it there (the report of 2026-12-12 02:00 UTC):
- fewer than two spare disks
- the system's own disk, for either use
- one disk for both uses
- a state disk under 10 GiB
- a kept state disk with no agent's folder

## Ruled (the Planner's note of 2026-12-12 02:02 UTC, under the operator's word)

1. P2a then P2b. P2b waits on nothing.
2. The walk's 10 GiB state floor becomes a warning the operator can pass. The kept-disk
   rule for the agent's folder holds for a whole disk only: it guards against adopting a
   foreign disk unformatted, not a layout.
3. A folder layout is bind-mounted, written to fstab with `bind,nofail`, so the survey
   (`findmnt --mountpoint`) and Weaver Web need no change.
4. The default the walk offers stays two disks. The system's own disk is never erased.

## The two shapes

Each use, state then models, takes one shape.

- **A whole disk**, as today: erased and formatted, or kept, and mounted at the use's
  place by its UUID. The state disk the walk formats carries project quotas.
- **A folder** on a filesystem that is already this machine's:
  - the system's own disk: the folder is `/srv/weaver-<use>`
  - the other use's whole disk: the folder is `<that disk's place>/.weaver-<use>`
  The leading dot keeps the folder out of every agent's name, since an agent's name holds
  only letters, digits, `-` and `_`. So a state disk's agent folders and a models folder
  on it never meet.

  The folder is root's, made by the walk, and bind-mounted at the use's place, so the
  place is a mount whatever the shape. Its fstab line is:

  ```text
  # weaver-setup: the <use> folder
  <folder> <place> none bind,nofail 0 0
  ```

  systemd orders a bind mount after the mount that holds its source, so a folder on the
  other use's disk is mounted after that disk at boot.

Only one use can be a folder on the other's disk, since the other must be a whole disk.
Both uses can be folders on the system's own disk, so a machine with no spare disk can be
set up.

## The disk step

The step asks, for each use, which disk, among them the system's own and, for models, the
state disk:
- **A spare disk** goes on as today: erase, keep, or back.
- **The system's own disk, or the state disk when choosing for models,** is never erased.
  The walk says the use goes in a folder on it, names the folder, and asks to go on.

**The default offered first is unchanged.** Where two spare disks stand, the step says so
before it asks.

## The floors

- **The state use's 10 GiB becomes a warning.** For a whole disk it reads the disk's size.
  For a folder it reads the free space of the filesystem the folder is on. Under 10 GiB the
  walk says how much it holds and what fills it (save points, the state room, the trace,
  the logs and the agent's home), and asks to go on or choose again.
- **The kept-disk rule** is unchanged for a whole disk and does not apply to a folder.
- **Room for the model** stays Weaver Web's, judged at the pick, as today.

## The quota

P2a passes `--home-quota 2G` where the filesystem under the state place is ext4 mounted
`prjquota`. A folder on the system's own disk is under the system's filesystem, which the
image mounts without project quotas, so the home is not capped there, and the walk says so
in P2a's words. A folder on a state disk the walk formatted is under that disk's
filesystem, but the state use is never the folder on its own disk, so this case does not
arise.

## Records

`disk-<use>` keeps `name`, `uuid` and `size` for a whole disk. For a folder it holds
`shape=folder` and `on=system` or `on=state`, and on the state disk `host=` that disk's
UUID. The folder's path follows from them. A folder on the state disk stands only while
that disk is the state disk and attached. A walk resumed after the disk step reads either.

## What changes

- **`walk/weaver-setup`:** the disk step (the two shapes, the floors), the place step (the
  bind mount and its fstab lines), and the records.
- **`tests/test-walk.sh`, `tests/perturb-walk.sh` and `transcripts/`:** a case for each
  shape on each use, the warning passed and declined, a resumed walk, and the two refusals
  that stand, with a perturbation row for each.
- **`README.md`:** the disk step and what the walk changes on the machine.

## Acceptance

- The four suites pass, with every new row CAUGHT.
- The transcripts are regenerated, and their diff names only the disk and place steps.

## Not in this act

- Weaver Web's 9 GiB state hold at Confirm, which is WeaverWeb's, briefed there by the
  Planner.
- The home's move to the appliance's own disk after January (the ruling of 2026-11-26).
