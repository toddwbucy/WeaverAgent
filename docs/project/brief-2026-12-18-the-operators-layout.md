# Brief: the operator's layout at the setup walk's disk step (2026-12-18)

The setup walk on main takes the operator's layout. Each use, state and then the models,
goes on a whole disk as now, or in a folder on a disk the machine already uses. This act
changes the walk, its tests and its README. It stands on main alone: the laying of the
agent at Weaver Web's Confirm, and the home's quota that goes with it, are not part of
it.

## Why

The operator's word of 2026-12-12: the layout is the operator's choice, ours is the
default, and room for the model is the only hard floor. The walk on main allows one
layout: two whole disks besides the system's own, with the state disk at least 10 GiB.
Five refusals hold it there:
- fewer than two spare disks
- the system's own disk, for either use
- one disk for both uses
- a state disk under 10 GiB
- a kept state disk with no agent's folder

## Ruled (the Planner's note of 2026-12-12, under the operator's word)

1. The walk's 10 GiB state floor becomes a warning the operator can pass. The kept-disk
   rule for the agent's folder holds for a whole disk only: it guards against adopting a
   foreign disk unformatted, not against a layout.
2. A folder layout is bind-mounted, written to fstab with `bind,nofail`, so the survey
   (`findmnt --mountpoint`) and Weaver Web need no change.
3. The default the walk offers stays two disks. The system's own disk is never erased.

## The target

The walk's machine is the WeaverTools appliance made from Fedora 45 (the Target section
of `deploy/appliance/README.md`, the operator's ruling of 2026-12-18). There, `/srv` and
the default places' parents are root's, 0755. A folder's path and a place's path are
checked part by part, and a part that is a link, an account's, or open to any account's
writing is refused in one line. The walk does not handle such a machine.

## The two shapes

Each use, state then models, takes one shape.

- **A whole disk**, as now: erased and formatted, or kept, and mounted at the use's
  place by its UUID.
- **A folder** on a filesystem that is already this machine's:
  - the system's own disk: the folder is `/srv/weaver-<use>`
  - the state disk, for the models: the folder is
    `<the state disk's place>/.weaver-models`

  The leading dot keeps the folder out of every agent's name, since an agent's name
  holds only letters, digits, `-` and `_`. So a state disk's agent folders and a models
  folder on it never meet.

  The folder is root's, 0755, made by the walk, and bind-mounted at the use's place, so
  the place is a mount whatever the shape. Its fstab lines are:

  ```text
  # weaver-setup: the <use> folder
  <folder> <place> none bind,nofail 0 0
  ```

  systemd orders a bind mount after the mount that holds its source, so a folder on the
  state disk is mounted after that disk at boot.

Only the models can be a folder on the other use's disk, since state is chosen first and
must then be a whole disk. Both uses can be folders on the system's own disk, so a
machine with no spare disk can be set up.

## The disk step

The step asks, for each use, which disk, among them the system's own and, for the
models, the state disk:
- **A spare disk** goes on as now: erase, keep, or back.
- **The system's own disk, or the state disk when choosing for the models,** is never
  erased. The walk says the use goes in a folder on it, names the folder, and asks the
  person to type `folder` or `back`.

**The default offered first is unchanged.** Where two disks stand that could hold a
use (free to be laid, or a use's disk from an earlier walk), the step says so before it
asks. Where fewer stand, it says one or both go in folders.

## The floors

- **The state use's 10 GiB becomes a warning.** For a whole disk it reads the disk's
  size. For a folder on the system's own disk it reads that disk's free space. Under 10
  GiB, or where the free space cannot be read, the walk says so and what fills it (save
  points, the state room, the trace, the logs and the agent's home), and asks to go on
  or choose again.
- **State in a folder on the system's own disk** is said to be able to fill the disk the
  machine runs from.
- **The kept-disk rule** is unchanged for a whole disk and does not apply to a folder.
- **Room for the model** stays Weaver Web's, judged at the pick, as now.

## Records

`disk-<use>` keeps `name`, `uuid` and `size` for a whole disk. For a folder it holds
`shape=folder` and `on=system` or `on=state`, and on the state disk `host=` that disk's
UUID. The folder's path follows from them. A folder on the state disk stands only while
that disk is the state disk and attached. A walk resumed after the disk step reads
either, and takes a folder as set up only where its bind line stands and its place and
the folder are one file.

## What changes

- **`walk/weaver-setup`:** the disk step (the two shapes, the floors), the place step
  (the bind mount and its fstab lines, the path checks), the records, and a umask that
  only tightens at the walk's start.
- **`tests/test-walk.sh`, `tests/perturb-walk.sh` and `transcripts/`:** a case for each
  shape on each use, the warning passed and declined, a resumed walk, the path refusals,
  and a perturbation row for each.
- **`README.md`:** the disk step and what the walk changes on the machine.

## Acceptance

- test-walk and test-make pass, the transcripts are regenerated, and every new or moved
  perturbation row is CAUGHT.
- The transcripts' diff names only the disk and place steps.

## Not in this act

- The laying of the agent at Weaver Web's Confirm, and the home's project quota, which
  wait for the move of 2026-12-12.
- Weaver Web's 9 GiB state hold at Confirm, which is WeaverWeb's.
