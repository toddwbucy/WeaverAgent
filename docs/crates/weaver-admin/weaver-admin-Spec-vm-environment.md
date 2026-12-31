# weaver-admin - Spec: the VM environment

**Status:** MERGED. In `main` and the source of truth.
**Date filed:** 2026-11-15
**Document ID:** `weaver-admin-Spec-vm-environment`
**Parent:** `weaver-admin-PRD`
**Editorial:** Per the Working Rules.
**Landing PR:** #561

---

## 0. What this document is

The specification of how admin represents its own share of the environment of
`weaver-admin-PRD` sections 7.1 to 7.5: the environment a WeaverAgent runs in when it
runs in a virtual machine that installed a carry set, per that charter's section 7.2.
Admin's share is the one the charter's section 7.1 names: the firewall table of its
section 2, the data-mount check of its section 4.1, the refusal of state a version cannot
read, the load and the unload as the agent's start and stop, and the trace's handoff. It
is a child of `weaver-admin-PRD`.

Level discipline. The charter carries each requirement and its reason. This document
elects how admin represents each, against the ground the charter's section states, and
cites that section. Where a ruling or a measurement fixes a representation, this
document states it. Where neither does, the cell stays open and names what settles it.
This document states no requirement of its own and invents no value. Its grounds come
from charters, contracts and the operator's rulings, and other documents are named only
for where a representation already stands.

**Only admin's share is here.** The carry set, its build and its install are the
deploy scripts', the machine the operator presents is the operator's, and the connectors
are WeaverWeb's. Section 7 names where each is represented, and this document restates
none of them.

The terms of `weaver-admin-PRD` section 7.1 hold here: the carry set, an appliance, the
console, enrollment, the WeaverAgent system and the agent.

## 1. The data mounts

Per `weaver-admin-PRD` sections 7.5 and 4.1.

**The two mount points are `/mnt/weaver/models` and `/mnt/weaver/state`**, fixed by the
operator's ruling of 2026-11-14, the model mount's name plural as the suite's profile,
the appliance walk and Weaver Web name it. It is the default of the agent's
`models-root` (`weaver-admin-Spec` section 9), which `check-model` reads beneath. **A
configured models root replaces it**: where the agent's root names another folder, that
folder is the model mount, and `/mnt/weaver/models` is neither read nor required.

**What the agent waits for is written down when it is made**, on the operator's approval
of 2026-12-30, by `deploy/create-agent.sh` in the agent's root, in `required-at-load`
(`weaver-admin-Spec` section 9):

- **On an appliance the lines are written.** The image's own record,
  `/etc/weaver-appliance/MANIFEST`, is the mark of one. Where a disk is not mounted at
  the making, or is the machine's own, the script says which and stops, since the agent
  could not load.
- **On any other machine the file is written empty**, whatever is mounted there. The
  model and the state may lie on its own disk.

| Line | Its path on an appliance | What `not_ready` names when it is away |
|---|---|---|
| `models_disk <path>` | the models root | `models_disk` |
| `state_disk <path>` | the mount that holds the agents' folder | `state_disk` |

**The state disk's line stands because the agent's folder lies on that disk**, the
declaration in it, so nothing of the agent can be read without it. The script asks which
disk the folder lies on, and not under which mount: a btrfs subvolume of the machine's
own disk, as `/var` is one on our image, is mounted at every start and guards nothing.
It makes only agents that elect state, so on an appliance it stops where the folder lies
on the machine's own disk, and names the key `agent-directory` and the state disk's
folder. An agent that elects no state and lies elsewhere needs no such line.

- Each line stands at most once, in any order. The path is absolute. The file is root's,
  and nobody else may write it, as for every file of the agent's root.
- **An empty file asks for no mount.** So does no file at all, which is an agent made
  before this: its `validate` and each start say once, on standard error and in
  `admin.log`, that no mounts were asked for.
- **A file that does not read or parse refuses every verb**, `force-unload` too, as the
  root's other keys do: `ConfigInvalid`, with the key named on standard error.

**A disk is there where its path is the root of a mount** (`statx` with
`STATX_ATTR_MOUNT_ROOT`), so a bind mount of a folder counts and a plain folder does
not. A kernel that does not know the attribute refuses, and so does a point that holds
`autofs` alone: the look starts no automount at the path itself, so such a disk must be
mounted first. A folder above it is walked as in any path. A mount that keeps nothing
across a restart is not told from another. A bind whose source sits on a disk that did
not come up is a mount all the same, and is not caught.

**The driver and the cards are asked too, and are not written in that file.** The
declaration says what they are:

- the need is the highest number in any model's `devices`, the classifier's and each
  `consults` entry's among them, plus one;
- the driver is there where `/proc/driver/nvidia` holds `version`, and the cards are the
  folders in its `gpus`. The root's `driver-folder` names another place for a machine
  with a stand-in;
- **a machine with no card misses the card, and not its driver**, although the driver
  does not stay loaded without one: where the driver is away and the machine's bus
  (`/sys/bus/pci/devices`) holds no NVIDIA display device, the refusal names `card`,
  with 0 found;
- fewer cards than the need refuse. **More do not**: a machine that a person runs by
  hand may hold a card that this agent does not use.

**When each is asked:**

| What | Asked by | When |
|---|---|---|
| the state disk | every verb but `show`, `unload` and `force-unload` | before the territory is opened, since it lies on that disk |
| the models disk | `load`, `replay` and `validate` | once the declaration is parsed, before anything starts |
| the driver, then the cards | `load` and `replay` | the same |

`validate` asks for no card, and the runs that lay a prompt or a state start no model
and ask for none of the last two rows. So an agent can be looked at, laid and updated on
a machine that has no card just now.

**The refusal is `NotReady`**, naming the first that is missing in the order above, and
for the cards the count `needed` and the count `found` (`weaver-types-Spec` section
4.2). Nothing was started and nothing changed. The caller may ask again once the part is
there.

**A bind mount of a folder is a mount**, on the
operator's word of 2026-12-12: the operator chooses the layout, a disk for each mount or
folders on a disk the machine already uses, and the check asks only that something is
mounted at each required point. What it catches is a disk mounted straight at the point
that did not come up, such as one missing at boot under `nofail`, which leaves the point
a plain folder. It judges the mount and not what lies on it, and it mounts and repairs
nothing. **Specified, not yet built:** the sizes of the required mounts are reported.

**A layout on a disk the machine already uses shares that disk's room.** On the machine's
own disk, what state and the model hold shares room with the territory and the system,
and can fill it. The choice stays the operator's. **A model read beneath the agent's
models root lies on the one filesystem mounted there**, with no mount beneath it, since the model
check opens every part of the artifact with `RESOLVE_NO_XDEV`, per `weaver-admin-Spec`
section 4, step 2. A bind mount of a folder meets that, and a recursive bind of a tree
holding another mount does not.

The form of the report and the surface it crosses are a cell of section 9. The judgment
of a size is the console's, per the charter's section 7.5. How the state mount meets the
agent's territory is a later item, per the charter's section 7.5.

## 2. State a version cannot read

Per `weaver-admin-PRD` sections 4.1 and 7.2.

**The refusal of state this version cannot read stands for save points.** The inventory
of `weaver-admin-Spec` section 4 judges a save point's stamp, its check and its digest,
and a save point that fails refuses the load. The member answers the enter's `restored`
ask with a refusal naming a schema mismatch, so the coordinator loop refuses the enter
before it authors `load`, per `weaver-state-Spec` section 3.

**State is transferable, and reproducibility is not claimed across versions**, per the
charter's section 7.2: an upgrade moves the state and the model to a new version of the
harness. A version that reads the state loads it. A version that cannot read it refuses
it as above. The record of an upgrade is a cell of section 9.

## 3. The firewall table

Per `weaver-admin-PRD` sections 2 and 7.3.

**The mechanism is nftables**, the operator's substrate ruling of 2026-11-14.

**Admin writes one named table and nothing else of the firewall.** **Each agent's table
is its own**, one table per agent on the operator's ruling of 2026-11-15, per the
charter's section 2. The table never carries the machine's whole policy. On an appliance
the base policy, input dropped but SSH, stands outside admin's table, and what carries
it is a later item of the charter's section 7.3, open in section 9.

**Every load replaces the table before it opens anything, and the table is not
persisted**, on the operator's ruling of 2026-11-15. Admin writes the table to the
kernel and to no file that a boot reads, so a reboot removes it, and a table that a run
left open stands until the next load replaces it. Nothing else recovers it. The unload
closes the ports the load opened, per the charter's section 2.

**No declaration member names a port as of 2026-11-15**, so no load has a port to open.

**What this document does not elect.** The table's name, the shape of its rules, how a
declaration names a port, the table's place in the load and the unload, what the
rollback does with a table that a refused load opened, and how the run card records the
open ports are fixed by no ruling or measurement as of 2026-11-15. `weaver-admin-PRD`
section 11 names the documents that settle them, and section 9 carries each. **How a
port that a declaration names gets through the appliance's base policy** is open in the
charter's section 10. In nftables each base chain gives its own verdict and a drop in
any one is final, so an accept in admin's table alone does not open a port there. This
document does not write that admin's table opens a declared port on an appliance.

## 4. Start, stop, and a reboot

Per `weaver-admin-PRD` sections 7 and 7.1.

**Starting and stopping the agent are its load and unload through admin.** The console
asks for either through admin-con, per `weaver-admin-operator-contract`.

**Nothing of this framework starts the agent after a reboot.** Admin runs per verb and
is not resident, and it lays no persistent unit, timer or other start of its own. An
operator's own packaging that starts the agent is the operator's, per the charter's
section 7.

## 5. The trace's handoff

Per `weaver-admin-PRD` sections 2, 4.1 and 7.5.

**Admin hands the worker its record's sink**, under root, per the charter's section 2
and load step 4. Admin's start step connects to the weaver-admin service's socket under
the purpose `intake` and hands the connected socket to the worker, per
`weaver-admin-Spec` section 5. No trace is written to a disk of the machine.

**The trace streams to Weaver Web**, on the operator's approval of 2026-12-17. The
service holds each agent's untaken lines in a fixed buffer in RAM, and the admin
connector carries them to Weaver Web, which decides what is kept. The agent has no
switch that turns its trace off, no sink that discards it and no retention setting.
This replaces the ruling of 2026-11-15 that the operator chose the trace's destination
when the agent was created. `weaver-admin-operator-contract` section 8.5 states the
feed, the buffer, the full-buffer setting and what is lost when the service or the
machine stops.

This document elects nothing new for the handoff.

## 6. What is enforced, and by which instrument

Per apex section 11. Each election above is listed with what catches its failure.

- **The refusal of a save point** (section 2): the workspace's save-point corpus
  (`crates/weaver-types/tests/fixtures/save-points/`), read by both crates' tests, per
  `weaver-admin-Spec` section 4.
- **What a start finds missing** (section 1): the tests of
  `crates/weaver-admin/src/ready/`, admin's own of the order and of the verbs that ask,
  and `deploy/test_plans.py` for what `create-agent.sh` writes. No test mounts a disk.
- **The report of the mounts' sizes** (section 1): not built, and no instrument.
- **Admin's table, its replacement at every load and its absence after a reboot**
  (section 3): no instrument exists as of 2026-11-15.
- The act that adds the check and the act that adds the table each owe walks and
  perturbation tests in the manner of `weaver-admin-Spec` section 10, before any code,
  per `weaver-admin-PRD` section 11's entry for the load additions.

## 7. Held elsewhere

- **The carry set**: its build from a named commit, its manifest and identity, and its
  install. `deploy/REDEPLOY.md` section 3a and the deploy scripts represent it, and the
  requirements are `weaver-admin-PRD` section 7.2's. The operating system and the driver
  are the run box's, per that section, the operator attaches and mounts the disks at the
  two mount points, per its section 7.5, and what carries section 7.3's base policy is a
  later item, open in section 9.
- **The console's side**, in `weaver-web-PRD` and its Spec in `toddwbucy/WeaverWeb`:
  enrollment's console half, the connectors' keys and certificates, the one-time secret,
  what the console does with a clone, the connectors' units and how they come up after a
  reboot, the model store and the model's pull, and the display of
  the storage report.
- **The build's two settings**: the compiler's flag and the list of architectures that
  are the two settings of `weaver-admin-PRD` section 7.2. The deploy scripts
  (`deploy/bootstrap-stack.sh`, `deploy/update-stack.sh`) hold them as #570 sets them.
- **The install record and the hardware read at each load**, per `deploy/REDEPLOY.md`
  section 3 and `deploy/verify-load.sh`. The guest's processor joining that read is an
  edit owed, per `weaver-admin-PRD` section 11.
- **The evidence, and the measurements still owed** before a Spec relies on the claim of
  `weaver-admin-PRD` section 7.1. They stay with the experiments of
  `toddwbucy/WeaverTools` and its issue 28.

## 8. Open rulings

None of this document's own. The operator's one open ruling that bears on it, what the
run card is, is carried in `weaver-admin-PRD` section 10. A stopped agent against a
machine that is down is a cell of the charter's section 10, settled by an act. State and
save points on an appliance, with how the state mount meets the agent's territory, are a
later item, per the charter's section 7.5.

## 9. Open cells, each with what settles it

- **The form of the storage report, and the surface it crosses to the console.** Settled
  by the act that adds the check, with the edit to `weaver-admin-operator-contract` that
  `weaver-admin-PRD` section 11 owes. Two mounts on one filesystem share its room, so the
  report names the filesystem each stands on and does not count one room twice.
- **The table's name, the shape of its rules, how a declaration names a port, the
  table's place in the load and the unload, what the rollback does with a table that a
  refused load opened, and the run card's record of the open ports.** Settled by the
  act that adds the table and the act that adds the declaration's port member, per
  `weaver-admin-PRD` sections 10 and 11.
- **What carries the base policy, input dropped but SSH, on a machine the operator
  presents.** Admin's table does not carry it, per section 3. Settled by the operator's
  ruling of where the policy is laid, per `weaver-admin-PRD` section 10.
- **How a port that a declaration names gets through the appliance's base policy.**
  Settled by the act that adds the declaration's port member, in `weaver-admin-Spec` and
  the document of whatever carries the base policy together, per `weaver-admin-PRD`
  section 10.
- **The record of an upgrade.** Which record carries an upgrade, and how state made
  under an older version is marked as used under the newer one. Settled by the act that
  writes it, per `weaver-admin-PRD` section 11.
