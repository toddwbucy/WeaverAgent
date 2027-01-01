# Redeploying the agent stack on a box

How a box that ran an earlier stack is taken down, archived, wiped and stood up again
from this tree, in an order a script can follow. Written 2026-09-30 for the development laptop,
and rewritten for the start step of #50, which took the agent out of systemd on the
operator's ruling of 2026-10-03. Every box-specific value is a parameter or a measured
fact, and the log of each run sits at `docs/project/redeploy-<date>-<box>.md`.

The scripts in this directory divide the work. `decommission.sh` takes down and
archives, `bootstrap-stack.sh` builds and installs on a clean box, `create-agent.sh`
makes one agent, `verify-load.sh` proves one agent loads and its constituents sit where
they should. `update-stack.sh` is for every later install on a box this runbook has
already stood up: it needs the stack record to read and a git tree to name the build,
and it refuses without them; a box with no agent root is updated all the same (#39).
It plans and installs the members, the shell, the loop runner and the engine libraries alike, so the
commit its closing line names is true of everything that commit builds (the
operator's ruling of 2026-11-09), and a verified install ends, after its verify, by
printing and recording the install tuple, whose keys section 3 lists under
bootstrap's step 6. Its `--install` unloads every
agent before it replaces a binary, waiting on each graceful unload up to 300 seconds
(`--unload-timeout <s>`) and then joining it with `force-unload`, which still takes the
leave's save point, and prints which ended the run. A box on the box-wide layout
of before 2026-10-01, which it refuses by name, is taken down and stood up again by
sections 1 to 4; an agent of an older form is recreated after its take-down by
`HowToDeployANewAgent.md` section 7. An agent with no loop laid is reconciled and not
loaded, since a serving load refuses it, and is named on standard error. An install on
a box whose agents all hold none has no load to verify it and stands, saying so, as on
a box with no agent.

## 0. Before touching anything: measure

Record in the run log, from the box, not from memory:

```sh
uname -n; uname -r
nvidia-smi --query-gpu=name,driver_version,memory.total --format=csv,noheader
nvcc --version | tail -1
grep -rhE --include=version.h '^#define CCCL_VERSION ' "$(dirname "$(dirname "$(readlink -f "$(command -v nvcc)")")")"/targets/*/include
rustup show active-toolchain
sudo deploy/decommission.sh            # the plan: what stands, discovered
```

The plan lists every configuration base under `/etc/weaver`, each agent root under a
base with its territory, the sudo rules `/etc/sudoers.d/weaver-*`, the
install prefixes the roots name, every agent with its accounts, whether each agent runs
(asked of the installed admin with `show`), any `weaver-worker@<agent>.service` unit a
box from before #50 still carries, and the territories, record and log directories.
A prefix that is one of the system's own directories, such as `/usr`, `/usr/local` or
`/opt`, is refused by name before anything is planned, and a directory below one, such
as `/opt/weaver`, is taken. Discovery is by rule, not by one layout. The agents are the
roots' names, the names of every `weaver-*` account and group with its reserved suffix
stripped, and the allow-lists and declarations of the box-wide layout before 2026-10-01. If it lists
something this runbook does not mention, the runbook is what gets amended.

**The plan's one write is admin's own.** Each agent's `show` is one of admin's verbs,
which admin records in that agent's `admin.log`. So the plan, which every mode makes
first and a run that then refuses makes too, adds one entry per agent there and changes
nothing else.

**What a stack consists of**, so a reader knows what the plan is enumerating:

| Piece | Where | Made by |
|---|---|---|
| Stack record: the box-wide defaults, one file per key, read by the scripts and never by admin, and the install tuple | `/etc/weaver/stack/` | bootstrap; update-stack rewrites `install-tuple` |
| Admin base, empty until an agent is made | `/etc/weaver/admin/` (root 0755, and a delegated invocation under sudo reads only this one) | bootstrap |
| Agent root: the agent's admin configuration, one file per key, copied from the stack record, plus `territory` and `operator` | `/etc/weaver/admin/<name>/` (root 0755, files 0644) | create-agent |
| Sudo rule: the agent's fixed command lines, granted to the box's weaver-admin account | `/etc/sudoers.d/weaver-<name>` (root 0440) | create-agent |
| The agent's own folder, where the operator's first `weaver-admin install-loop` lays the loop folder `loop/` with up to 8 loops by name, each `<name>.py` beside its cap file `<name>.cap` (`weaver-admin-Spec` section 4); no default loop is laid, so a new agent's folder holds none | `/etc/weaver/<name>/` (root:root 0755) | create-agent, once the agent is admitted |
| Members: `worker weaver-admin weaver-gate weaver-spu weaver-state weaver-loop-launch weaver-admin-service weaver-shell-con`, the last named by the record's `shell-con-binary`, beside `python-interpreter`, the pinned interpreter's one file under `<prefix>/lib/weaver-shell-con-python/`, whose tree these scripts do not lay (`weaver-admin-Spec` section 9) | `<prefix>/bin/` | bootstrap, update-stack |
| The weaver-admin service's units, `weaver-admin.socket` (the socket `/run/weaver-admin.sock`, `weaver-admin:weaver-admincon 0660`) and `weaver-admin.service` (under the weaver-admin account, `KillMode=process`, `LimitNOFILE=8192:8192`, logging its `RLIMIT_NOFILE` in one journal line at start), rendered from `deploy/units/` with `<prefix>/bin`, enabled and started where both box accounts stand, and otherwise by the first agent's creation (`weaver-admin-operator-contract` section 8) | `/etc/systemd/system/` (root 0644) | bootstrap and update-stack lay them, and install-carry from a carry set's `units/` (section 3a), and each enables and starts them where both box accounts stand. Otherwise create-agent enables and starts them. create-agent restarts a running service. decommission's purge disables, stops and removes them with the box's accounts (section 2) |
| The loop runner: `runner.py`, `weaver_board.py` and `grant`, no loop among them, since none ships with the stack (an update removes the `default-wires.py` an earlier stack laid), the grant computed on the box from the interpreter that stands (`WEAVER_LOOP_PYTHON`, default `/usr/bin/python3`), and the empty pycache folder beside it (`weaver-coordinator-Spec` section 2.5) | `<prefix>/lib/weaver-loop/` and `<prefix>/lib/weaver-loop-pycache/` (root:root 0755, files 0644) | bootstrap, update-stack, and install-carry from a carry set's `loop/`, the grant computed on the run box (section 3a) |
| The agent's shell (#29): the static `busybox` and its applet list `busybox.applets` | `<prefix>/bin/` (root 0755 and 0644), named by the record's `shell-binary` | bootstrap, update-stack |
| Engine libraries `libggml*`, `libllama.so*` (never `libllama-common`, which no member links) | `<prefix>/lib/`, reached by `/etc/ld.so.conf.d/weaver.conf` and named by the record's `library-path`, which admin sets as the worker's `LD_LIBRARY_PATH` | bootstrap, update-stack |
| Model artifacts, hash-pinned | `<prefix>/models/` | operator, by hand |
| Retired Python SPU, where an older install left it | `<prefix>/python-spu/` | archive and purge only, Python retirement below |
| The stack's own deploy copy, on a box installed from a carry set | `<prefix>/deploy/` (root 0755, files 0755 or 0644) | install-carry |
| Accounts: the agent's `weaver-<name>` (home `<agent-directory>/<name>/home`, 2750, in the agent's folder, #578), the member's `weaver-<name>-state`, shell-con's `weaver-<name>-shellcon` for an agent made with `--shell-con`, and the groups `weaver-<name>-admin` and `weaver-<name>-gate`; an agent laid by an earlier create-agent also has its own connector `weaver-<name>-admincon`, and one laid before the trace streamed to Weaver Web the relay's `weaver-<name>-relay` and the trace group `weaver-<name>-trace` | passwd | create-agent |
| The box's three accounts, one per box: `weaver-gatecon` (gate-con's, in each agent's gate group `weaver-<name>-gate`), `weaver-admin` (`weaver-admin-service`'s, in each agent's state and access groups, the rule's user, and the custodian of every agent's trace) and `weaver-admincon` (admin-con's, in its own group alone), no home, nologin | passwd | create-agent, at the first run that finds each absent; decommission removes them after every agent's accounts |
| Territory `weaver-<name>/` (root:weaver-<name>-state 0710, passage for the state group alone) with `agent.toml` and `system-prompt.md` (root:weaver-<name>-admin 0640), `admin.log` and `worker.log` once admin has run a verb (root:weaver-<name>-admin 0640), `save-points/` (root:weaver-<name>-admin 0750, the published save points 0640 and the manifest root 0644), `state/` (member 0700), and, with `--shell-con`, `shell-con/` (shell-con's 0700, the store the folder in memory is saved to); the whole agent but its trace, which streams to the weaver-admin service (`weaver-admin-operator-contract` section 8.5), on the operator's ruling of 2026-10-07 on #1 | the agent's folder `<agent-directory>/<name>/` (root:root 0755, beside the home, #578), the base the stack record's `agent-directory`, default `/var/lib/weaver-agent` | create-agent, admin for the logs and the save points |
| Run directory: `run.lock` and `admin.lock` | `<coordination-root>/weaver.run/<name>/` (root 0755, on tmpfs under `/run`) | admin, at its first verb |

No unit stands an agent. The stack's one pair of units is the weaver-admin service's,
which systemd keeps standing for the connector. `update-stack.sh` does not stop the
service for its install window, since the held rules answer every verb not granted.
**It refuses to restart the service while any agent is loaded**, naming each, and
restarts nothing: the service holds every loaded agent's record, so its restart ends
each such run unclean (`weaver-admin-operator-contract` section 8.5.5). Unload them
first, which also lets Weaver Web take each agent's trace. Before the verify it restarts
the service where its binary or a unit changed, the socket with it where the socket's
unit changed, since the verify's load dials the service's intake and must meet the
service this update installs. After a few
seconds each unit started or restarted must read active, and the service restarted by
systemd no time in them, and a service that exits at once rolls the install back, naming
`journalctl -u weaver-admin.service`. Where the step issued its restart, the rollback
restarts, onto what it put back, each unit that ran before the step and that the step
restarted or left down, stops a unit the step started, and checks each it restarted the
same way. It never stops the socket where the service ran before, since the service
requires the socket and would stop with it. A step refused before its restart, at its
`daemon-reload`, has the rollback restart and stop nothing. A unit the box held before the
update and the step enabled stays enabled, as the stack lays it where both box accounts
stand. A unit this run laid where the box held none is disabled, stopped and removed by
the rollback. Admin's start step stands the worker and its
state member as processes holding one run lock, in the agent's own scope
(`weaver-admin-Spec` section 6.1).

### Python retirement (2026-10-20, #180)

The Python worker, Python SPU and declaration key `loop-file` are retired. The
scripts stop before a build or provisioning when the stack or an agent names a
known retired executable, or the prefix still contains `python-spu/` or its binary
directory contains `pyworker`. Dangling links count as remnants. A declaration with
`loop-file` refuses before an update builds, and admin's parser names it as an
unknown field. The checks recognize the published paths and filenames, not the
language of an arbitrarily renamed executable. **The loop runner is not a retired
track**: it runs a wire file root lays in the agent's loop folder, under the launcher's
walls, and the stack lays it under `<prefix>/lib/weaver-loop/` (the table above,
`weaver-coordinator-Spec` section 2.5). The operator inventories any
custom deployment paths as part of the transition.

For a box carrying either Python track, use the decommission, archive, purge and
bootstrap sequence in sections 1 through 4. Keep the installed admin and old agent
configuration available until every old agent is unloaded. The decommission script
still knows the retired Python prefix, and its archive includes that prefix and
`bin/`, including pyworker, with the territories and records. Verify the archive
before purging. A dangling link at a retired path must also be recorded and removed
by the operator after confirming that no agent uses it. It is never silently
removed by an update. No agent is switched to a different implementation in place.
Recreate affected agents with the Rust worker and SPU, without `loop-file`.

A Rust-only installation can contain an unused pyworker installed by the old default
build. After confirming that no root or stack record selects it and no process runs
it, the operator may archive and remove that exact file before the ordinary update.
If the stack record itself selects pyworker, use the full redeploy sequence instead.
The update does not rewrite an agent's binary selection. An agent using an external
Python prefix follows the same unload, archive and retirement procedure for that
prefix, which the operator must inventory explicitly.

Python remains available for deployment and test tooling. The installed Rust worker
has no Python interpreter dependency. The Rust SPU retains its existing GGUF and
CUDA engine dependencies.

## 1. Decommission and archive

**Decommission's precondition**, stated once here and in `decommission.sh`'s header.
Decommission is a deliberate, destructive act on the whole box, run by the operator at a
root shell:

1. It first disables every agent's sudo rule, so no connector can start a load.
2. It then checks again for any live run, by each agent root's `show` and by any process
   under a `weaver-*` account, and refuses if it finds one.
3. A load the operator starts from a root shell while decommission runs is outside what
   it defends. The operator quiesces the box first.

```sh
sudo deploy/decommission.sh --archive <dir>
```

The archive directory is required: no default is assumed, since no directory stands on
every box, and `--archive` without one refuses. The bulk store may squash root to nobody, as the development laptop's mount of the hypervisor's export does,
so the script reads as root and writes every byte under the archive directory as the
operator, through `sudo -u`. Pass a directory the operator can create or already owns.
**It must be new or empty.** One that holds anything else is refused by name, and nothing
in it is changed. Only what an earlier archive that died left there, which that run
listed in `UNFINISHED`, is cleared for the next try.

Refuses while any agent runs: unload each with `sudo <prefix>/bin/weaver-admin unload
<name>` first. An agent `show` cannot answer for refuses too, never read as stopped. On
a box from before #50 it also refuses while any `weaver-worker@` unit is active: unload
those with the admin that started them. **The snapshot is taken behind a shut door**:
each sudo rule is first moved to `.weaver-<agent>.decommissioning`, a name sudo never
reads, and every agent is asked again, a run found restoring the rules and refusing. The
rules stay disabled until the purge removes them, and moving one back serves its agent
again without a purge. **An archive that dies or is stopped before it is whole puts the
rules back itself.** A rule a `create-agent.sh` or an `update-stack.sh --install` held as
`.weaver-<agent>.updating` and never put back, the run killed inside its window, is
found, archived and purged the same way. **A territory is archived and purged only where it stands as
`create-agent.sh` lays it**: each root's territory is looked at as root, and one that is
not root's and grouped `weaver-<agent>-state` is named with what was found and refuses
the archive and the purge (#99 area 2 review, H4). The archive holds:

- `box-facts.txt`: accounts, groups, units, sha256 of every installed binary,
  library and model, and the mode of everything archived. It records no PostgreSQL
  facts: an old box's `weaver_*` roles, databases and authentication lines are the
  operator's to inspect and drop by hand (section 2, #35).
- One `.tar.zst` per piece, owners, ACLs and xattrs preserved: `etc-weaver`,
  `sudoers-weaver`, `ld-so-conf`, `opt-<prefix path>` (bin, lib, deploy, python-spu, the
  backup-* directories, never models), `agent-<folder path>` for each agent's folder,
  `territory-<path>` for each root's own territory outside them, `var-lib-weaver`,
  `legacy-logs` (every legacy log a box from before #50 names, in one archive),
  `home-weaver-users`, `tmp-weaver`, and `systemd-weaver-admin`, the weaver-admin
  service's two units where they stand (section 2). A name built from a path carries the whole path,
  its slashes made dashes (`agent-var-lib-weaver-agent-m1`), and a name an archive
  already holds takes the first free `-2`, `-3`, so no archive is ever written over
  another.
- `PURGE-LIST`: the exact paths, users and groups the purge may touch, and each capped
  home's quota limit. Read it.
- `SHA256SUMS`, verified before the script says archived, and again before a purge.

Models stay in `<prefix>/models` on purpose: they are artifacts, not binaries or
configuration, and the redeploy loads them again. Check they are also on the bulk
store before relying on that. On 2026-09-30 the three 0.5b ggufs were under
`backups/opt-weaver-models-20260827` and the 8B gguf on the bulk store differed from
the installed one by 256 bytes, so the installed one is the only copy of itself.

The territories' archive holds each agent whole: its declaration, prompt draft, two
logs and published save points beside its state room and trace. **An agent's folder is
found wherever the agent was made** (#594): in the default base, in the one the stack
record names, and in the base of each folder the agent's own facts name, its root's
`territory` key (`<base>/<agent>/weaver-<agent>`) and its account's home
(`<base>/<agent>/home`). Such a base counts only where the folder stands as
`create-agent.sh` lays it (a directory, no link, root's, holding the territory or a home
the account owns), and it is guarded and its other entries named as left like any base,
so an agent made before the record moved has its home archived with its folder and its
cap's limit cleared. An entry of a base that is itself a base, or holds what the purge
takes, is not named as left. A box from before
2026-10-07 keeps its `~/.weaveragent/` directories where they stand, the operator's
own, neither archived nor purged: a territory base or a root's territory under the
operator's home (the stack record's `agent-directory` defaulted there from 2026-10-02
to 2026-10-07) is said in the plan and skipped. No base is archived or purged whole,
nor any path above a base or an agent's folder, whatever its name (`/var/lib/weaver`, a
log directory): the agents' folders inside it are archived and purged on their own, and
the rest of it is named in the plan as left. **A target that holds a base refuses**
(#606): an agent's folder, a root's own territory, a home under `/home`, a weaver entry
in `/tmp` or `/etc/weaver` that holds a base or another agent's folder would be archived
nowhere and purged nowhere while its accounts went, so the plan names it as `REFUSED`
with what it holds, and the archive and the purge refuse until the layout is unpicked by
hand (`HowToDeployANewAgent.md` section 7). A hand edit of the stack record reaches it:
an agent made inside another's folder, or the record alone naming a path in one. **A
legacy log path** (a box from before
#50) gives up its directory whole only where the directory is the agent's own, as
`create-agent.sh` laid it then (`<log-directory>/<agent>/admin.log`): named for an agent
the discovery found, root's, and holding nothing but the log and its rotations. Any
other directory, `/var/log` included, gives up the log and its rotations one by one,
each root's with one link, and the plan names everything else in it as left (#593). A
legacy log's directory that cannot be listed refuses the archive and the purge. An
archive made before #593 lists a legacy log's directory whole, and the purge refuses it
as a path it would not find: archive again, then purge.

## 2. Purge

```sh
sudo deploy/decommission.sh --purge <dir>        # the directory --archive wrote
```

Removes the sudo rules first, so no connector can start a run, then asks every agent
again and refuses if any runs. Disables and stops each agent's gate-con and admin-con instances and,
where the list names them, the weaver-admin service's units, stops any unit of a box
from before #50, then removes what the list names in the order below, removes a prefix
left empty, and prints what remains. After it, `getent passwd | grep weaver-` and
`ls /opt/weaver` should show nothing but `models`.

Where systemd manages the box and does not answer for the units of the two connectors, or
for the `weaver-worker@` units of a box from before #50, the plan says they could not be
read, and `--archive` and `--purge` stop before anything goes, root's record of a purge
already begun kept. A unit that systemctl refuses to stop, and that may still run, stops
the purge before the agents' files go. Disable it and stop it by hand (`systemctl
disable --now <unit>`), then rerun the purge: a unit still enabled counts as one that
may run.

**The order** (#140):

1. The config roots. Each root is withdrawn whole by one rename to a name no discovery
   takes, and then `/etc/weaver` goes. A stop leaves a root standing whole or not at
   all, never one half removed for its `weaver-admin show` to refuse, and it ends
   admission.
2. Each home quota limit on the list (#585), set to none: the project `create-agent.sh`
   gave a capped home, which is the agent account's uid, on its drive, taken only where
   the agent's folder carries that project as the script's mark. Only a limit the list
   names and the box still shows goes, and root's record carries it. A limit that will
   not go stops the purge here, the folders and the accounts standing, and the rerun
   removes it first. A rerun refuses a listed limit whose number now names an account
   the purge did not judge, or which `repquota` shows limited while no account it
   judged holds the number, or whose quotas cannot be read: that limit may be another's.
   Where an agent folder's mount or mark cannot be read, the archive and the purge
   refuse before anything goes, naming it. `HowToDeployANewAgent.md` section 7 says how
   to read or clear the mark, or a limit, by hand before the rerun.
3. Every other path on the list: the territories, the logs, the homes, the `/tmp`
   entries, the run directories, `/var/lib/weaver` where it spans no base, the `ld.so`
   confs, each prefix's `bin`, `lib`, `deploy`, `python-spu` and backups, and the
   weaver-admin service's two unit files where the list names them. (The sudo rules went
   before step 1.) The accounts still resolve, so every owner and group still reads by
   name.
4. The `weaver-*` users, then their groups, `userdel` taking no home: a home the purge
   judged went as a path in step 3, and one outside `/home` is left. A group `userdel`
   already removed with its user, as it removes a private group, is done. Where the list
   named the weaver-admin service's units, `systemctl daemon-reload` runs first, so
   systemd forgets the units before the accounts they name go.

**The SELinux module stays loaded** after a purge, and the plan prints the command that
removes it (`weaver-admin-Spec` section 12.6).

**The weaver-admin service's units go with the box's accounts** (#687). The archive
keeps and lists `weaver-admin.socket` and `weaver-admin.service` wherever they stand.
That holds for a stack taken down before its first agent too, where the accounts that
they name were never made (#856). The purge then disables and stops both together with
`systemctl disable --now`, before step 1, so the service runs nothing more and its
account can go. It removes the two files in step 3 and has systemd read its units again
before step 4. A disable that systemctl refuses stops the purge there, with root's
record kept, since `weaver-admin` cannot go while its service runs. A listed unit whose
file is already gone, removed by hand or by an earlier run, is stopped there too
wherever systemd still reads it as running, and a stop refused stops the purge the same
way, as does a state systemctl cannot read at all (the manager out of reach). A
daemon-reload that fails stops the purge before step 4, root's record kept and every
account standing, and the rerun, which disables only a unit whose file still stands,
reloads again before any account goes. A single agent taken down by hand leaves them
with the box's accounts (`HowToDeployANewAgent.md` section 7).

**The door** (#140). The sudo rules go first, and only rules this purge judged: a first
run removes a rule its PURGE-LIST names, every rule judged before any goes, and refuses
one it does not name (a rule made after the archive), which stands. Archive again to
take it. A rerun removes none: every rule judged went before the record was written, so
a rule standing at a rerun was put back or made since, and it refuses the rerun.

**Root's record, and the rerun** (#140). Once the door is shut and the runs are asked
again and none answers, before step 1, the purge writes root's record: the lines it
judged against its own derivation while the box stood whole, the prefixes that
derivation found, and what each act acts on as judged: every listed path's, every
directly contained entry's of a listed directory, every root's and every prefix's
identity, every listed account's and group's number, and the name of every legacy unit
(a box from before #50). A stop before the record leaves a box whose next purge is a
first run again. The record is `/var/lib/decommission-weaver/<the PURGE-LIST's sha256>`,
the directory root's `0700` and the file root's `0600`, written beneath held directory
descriptors with no link followed, synced, and carrying the sum of what it holds.
`/var/lib` is where a root tool keeps its state. The name begins with no `weaver`, so no
discovery glob of the deploy scripts reaches it, and the purge never removes it until
the end. The record is the script's own, written by root after a whole judgment, so a
rerun trusting it trusts nothing the operator-writable archive directory holds.

- A purge stopped at any point runs again against the same archive to completion: it
  acts on root's record instead of deriving again from a box it has half removed, and a
  path, user or group already gone is done.
- **A rerun acts on nothing the first run did not judge.** Before its first act, a rerun
  checks the whole of what it would act on: every unit it finds recorded, every root it
  finds recorded and unchanged, every listed path still standing unchanged with the same
  direct entries (none new, none replaced), and every account and group still standing
  at its recorded number. Anything else refuses the purge, naming it. Each removal then
  checks its own object again: `/etc/weaver` before any root is withdrawn, then each
  root, each path, each account and group. Only recorded units are stopped, and a prefix
  made again since it was judged is kept, not removed. So a `/tmp` name another
  principal takes after a reboot, a `/etc/weaver` or a root put back or made again, and
  an account made again under its name are never removed as root by name alone. A path's
  identity is its device, inode, owner uid and birth time, read without following a
  final link. Device and inode alone are reused once a path is gone, and the owner and
  the birth time tell a replacement from the original. The birth time is read to the
  nanosecond and reads 0 on a filesystem that keeps none. What the identity cannot rule
  out is a replacement on the reused device and inode with the same owner, on a
  filesystem without a birth time. Only that owner, or root, can make one. A purge begun
  with a script from before 2026-12-29 (#961) recorded whole seconds, and its rerun
  compares whole seconds. Two more it does not reach. A change deeper than a listed directory's
  direct entries (a file added two levels down) goes with the directory, as on a first
  run, the archive holding what stood when it was taken. An account made again by hand
  at its recorded number (as the archive's box facts give it) passes as the account
  judged.
- A root that cannot be withdrawn refuses the purge there, before step 2, since a root
  left standing with its territory gone would refuse every rerun.
- **A rerun's run check** is the same `show` of every root still standing, and once the
  roots are gone, the process check under the `weaver-*` accounts, which go last. With
  no root there is no admin to ask, and no load without one.
- A record that does not read back whole refuses the purge, naming the record. That is a
  record not root's `0600` file, not the record of this PURGE-LIST, or not holding what
  it summed. So does a record naming a line this archive's PURGE-LIST does not hold.
- No record where the list names `/etc/weaver` and it is gone refuses the purge: a purge
  has completed there, or one stopped without its record, and what it left is not
  derived again. Finish such a box by hand from the archive's PURGE-LIST. An account
  gone is not this sign, so an agent taken down by hand between the archive and the
  purge leaves the rest to purge.
- The record is removed last, after what remains is printed, and only where every
  removal was made: a removal that failed keeps it and refuses, naming the record, so
  the rerun finds the work left. An empty prefix that will not go is such a removal. A
  record that cannot itself be removed refuses completion, naming it, since a rerun
  would act on it again: look at what remains, then remove it by hand.
- To abandon a purge begun, and serve again from what stands, put back what the archive
  holds and remove the record by hand: `sudo rm /var/lib/decommission-weaver/<sum>`. A
  record left standing has no age: a purge against the same archive later acts on it for
  whatever is unchanged.

Not touched, because they are the operator's and not the stack's: the operator's home,
the operator's membership of `video` and `render` (the agents' memberships go with their
accounts), `/opt/cuda`, the bulk-store mount, and any PostgreSQL a box from before the
service engine's retirement still runs: its `weaver_*` roles and databases and its
authentication lines are the operator's to dump and drop by hand, since decommission no
longer discovers them (it matched every `weaver%` database,
#35).

**Then log out and log in again** before section 3 (#39). The operator's running session
still holds the gids of the groups the purge removed, and the accounts and groups that
bootstrap and `create-agent.sh` make next can reuse those numbers, so the old session
reports memberships that no longer mean what they meant. A fresh login clears it.

## 3. Build and install

From the WeaverAgent tree, on the pinned toolchain. Give the build its own target
directory if the box shares one with a gate.

```sh
deploy/bootstrap-stack.sh              # preflight, tests, release build, plan
deploy/bootstrap-stack.sh --install    # then install under sudo
```

`bootstrap-stack.sh`, `install-carry.sh`, `update-stack.sh`, `build-busybox.sh` and
`verify-lifecycle.sh` take an option with a value once, as `create-agent.sh` does. A second
one is refused before anything is read or made, the same value included, and both values
are named.

Where the box's models lie elsewhere than the model mount `/mnt/weaver/models` and
`<prefix>/models`, add `--models-root <path>` to both runs: the stack record then names it
as `models-root`, and every agent `create-agent.sh` makes reads its artifact beneath it at
`check-model` (`weaver-admin-Spec` section 9). The path is absolute, in printable ASCII,
spelled one way and not `/`, and is over no system tree, the admin base or the agents'
directory (below); it need not stand yet. Leaving the option out writes no key,
and each new agent's root names `/mnt/weaver/models`.

**An agent's sudo rule is written once, by `create-agent.sh`, and no update writes it
anew.** So an agent made before a verb came has no grant for it, and the service refuses
an ask of that verb `not_granted`. The operator adds the verb by hand, for `replay`:

```bash
sudo visudo -f /etc/sudoers.d/weaver-<name>
#   at the end of the line that begins with weaver-admin, add
#   , /opt/weaver/bin/weaver-admin replay <name>
sudo -n -l -U weaver-admin | grep -c 'weaver-admin replay <name>'    # 1
```

`keep-save-points` is added the same way, with its own name in place of `replay`, and so
is `install-state`, which an operator's agent made before 2026-12-14 may lack. Until its
rule has that line, the service refuses `install_prompt` and `install_state` with
`not_granted`, so Weaver Web can give the agent no prompt and no state. A rule with the line
`/opt/weaver/bin/weaver-admin seed <name>` keeps it to no effect, since admin knows that
verb no more, and it may be taken out. An observer's rule takes none of the three.
`visudo` checks the file before it replaces it. An agent that is taken down and made
again needs none of this.

**An agent made before the models root was configurable** has no `models-root` key and now
reads `/mnt/weaver/models`, where its `check-model` read the fixed mount
`/mnt/weaver/model` before. An agent whose artifact lies under `<prefix>/models` is
unchanged. One whose artifact lies under `/mnt/weaver/model` refuses `off-mount` at its
next `check-model` until its artifact moves beneath `/mnt/weaver/models`, or its root's
`models-root` names the folder that holds it, written as root with the root's owner and
mode (`HowToDeployANewAgent.md` section 0's agent-root row). The file holds one line: an
absolute path in printable ASCII ending in no space, spelled one way (no trailing `/`,
no empty, `.` or `..` component), not `/`, and neither, nor inside, nor holding `/etc`,
`/usr`, `/boot`, `/proc`, `/sys`, `/dev`, `/run`, `/root`, `/var/lib/weaver`,
`/var/lib/weaver-agent`, `/mnt/weaver/state`, the admin base or the agents' directory (`weaver-admin-Spec`
section 9). An empty file is not the default: remove the file for that. A value out of
these rules refuses that agent's `check-model` alone, `ConfigInvalid` with the reason on admin's
standard error, and every other verb, an unload among them, goes on.

**The two connectors come with the stack.** gate-con and admin-con are built from the
same commit and laid in `/opt/weaver-web/bin`, with their three units beside the
weaver-admin service's. No option names another copy. The run lays the units and neither
enables nor starts one: admin-con starts for an agent once it is paired, and gate-con
once its config is laid. `create-agent.sh` gives each agent gate-con's part
(`weaver-admin-Spec` section 4). An agent made before the box held gate-con gets it by
being taken down and made again.

**What the run laid is written down** in the stack record's `connectors`, one
`<sha256> <path>` line for each of the five files. An update replaces, and a take-down
removes, only a file that still has the digest written there. Any other file at one of the
five names is another install's: the plan and the install refuse before any change, name
the files and say what to do. They leave a file that is the very one they would lay, and
say in one line that it is the stack's from now on, so a take-down removes it. The two
programs go together: one alone, laid by no install of ours, is refused as well.

**An update restarts the connectors that run**, where one of their files changed. Its plan
names them, since the chat of a running agent is cut for a moment, and it rolls back where
one does not stay up.

What it does, so the log can say which step a failure was at:

1. Prints the box facts and refuses if there is no `nvcc`, if the CCCL version nvcc
   reads cannot be read or lies outside the 3.1.4-3.3.4 window, if `NVCC_CCBIN` (an
   absolute path or a name on `PATH`, never nvcc's directory form) names no executable
   file, if the prefix is one of the system's own directories (`/usr`, `/usr/local` and
   `/opt` are three; a directory below one is taken), if the stack record `/etc/weaver/stack`
   or `<prefix>/bin` already stands, or if `/etc/weaver/admin` holds anything. It refuses too where the
   shell's build lacks a tool (`build-busybox.sh --preflight`: tar with bzip2, make, a C
   compiler that links statically, python3, and curl unless `BUSYBOX_TARBALL` names
   the tarball), or the SELinux module's build lacks one (`make`, `m4`, `checkmodule`,
   `semodule_package`, or Fedora's macros, the package `selinux-policy-devel`), before
   the long build rather than after it.
2. Names the tree: the git revision, or `nogit-<lockfile sha>` on a tree without git.
3. `cargo test --release --locked -p weaver-trace -p weaver-coordinator -p weaver-state
   --features weaver-state/sqlite`. The selection is the
   crates the stack runs, with the store engine's feature on, so the engine an agent
   elects is tested before it is installed. A
   workspace-wide `cargo test --locked` also compiles and passes (#37). Cargo's output
   goes to a log in the target directory, named as the step begins: a crate that does
   not compile, a failed test or no test at all refuses, printing each `failures:`
   block through its `test result:` line and the first `error` and `panicked at` lines
   outside them (the log's last 20 where none stands), and naming the log, which is
   kept (#128). `update-stack.sh`'s test step does the same.
4. `cargo build --release --locked --workspace --exclude weaver-link --exclude
   weaver-connectors --features weaver-spu/cuda,weaver-state/sqlite`. The connectors'
   two packages are left out, since a build together with them compiles the agent's
   programs with other features. A second command builds them, `cargo build --release
   --locked -p weaver-connectors`. The engine is named, though it is the default,
   or the member refuses an agent electing it at load (measured 2026-09-11). The CUDA
   host compiler is `NVCC_CCBIN`, judged in step 1. A build that fails refuses with the
   first lines cargo names as the cause and the log's last 60, naming the log, and never
   goes on to install what an earlier build left in the target directory (#128). The
   engine is built with its OpenSSL lookup off (`CMAKE_DISABLE_FIND_PACKAGE_OpenSSL=ON`,
   weaver-spu-Spec section 1.1): nothing in the agent downloads a model, and the
   cpp-httplib bundled with llama.cpp does not compile against OpenSSL 4.1. The
   repository's `.cargo/config.toml` forces the variable for every cargo run started
   inside the tree, a hand run included, and both scripts export it as well from
   `deploy/engine-libraries.sh` for every cargo run they make, step 3's included. A
   cargo run started outside the tree (with `--manifest-path`, say) does not read the
   file and needs the variable in its environment. The engine's build script does not
   rerun when that variable changes, so an engine that an earlier build in the same
   target configured with the lookup on refuses right after the build, before anything
   is planned. A fresh `CARGO_TARGET_DIR` never meets it. `cargo clean --release -p
   llama-cpp-sys-2 --locked` also clears it, but removes every build of the engine in
   that target, those of every checkout sharing it included. Then
   `deploy/build-busybox.sh` builds the agent's shell (#29): busybox 1.36.1, its
   tarball fetched from busybox.net (or, on a box without the network, named by
   `BUSYBOX_TARBALL=<path>` in the environment of `bootstrap-stack.sh` or
   `update-stack.sh`, which pass it through as `--tarball`) and refused unless its sha256 is the pin, configured by the committed
   `deploy/busybox.config`, refused where `oldconfig` would change it, built static and
   refused where it names an ELF interpreter, and its applet list written from its own
   `--list`.
5. Installs the members (the table in section 1) to `<prefix>/bin` (root, 0755), and the `libggml*` and `libllama.so*` objects
   to `<prefix>/lib`, from llama-cpp-sys's `out/lib` or `out/lib64` under the target's
   `build/` directory, refused where both or neither stand (the copies at the target
   root are bare links that dangle), versioned file, SONAME link and bare link together. Writes `/etc/ld.so.conf.d/weaver.conf`,
   runs `ldconfig`, and refuses if `weaver-spu` still has an unresolved library. The
   members carry no RUNPATH. Installs `busybox` (root, 0755) and `busybox.applets`
   (root, 0644) beside them.
6. Writes the stack record `/etc/weaver/stack/`: the three binary paths,
   `shell-binary`, `shell-con-binary` and `python-interpreter`,
   `coordination-root=/run`, `library-path=<prefix>/lib`, and for the scripts alone
   `prefix` and `agent-directory`. Admin never reads it. An operator who wants
   `headroom-bytes` or `load-bound-seconds` on every agent writes
   it into the record before making agents. Creates the admin base `/etc/weaver/admin`
   empty (root 0755) and the agent directory `/var/lib/weaver-agent` (root 0755), under
   which each agent's folder holds its territory, root:weaver-<name>-state 0710, not
   setgid, and its home. Then prints
   and writes `install-tuple`, the box-side half of the deployment tuple, which
   `update-stack.sh` rewrites after each verified install. One `key = value` line
   per fact, in this order, with `unknown` where the box cannot answer
   (`deploy/install-tuple.sh` states each key); the values below are shapes:

   ```text
   commit = <40 hex>[-dirty]
   toolchain = nightly-<date>
   features = weaver-spu/cuda,weaver-state/sqlite
   engine = llama-cpp-sys-2 <version>
   engine-source = git+<fork url>?rev=<40 hex>#<40 hex>
   engine-vendored = <40 hex>
   nvcc = <release>, V<version>
   ccbin = <path> <its --version line>   (NVCC_CCBIN, the engine kernels' host compiler)
   member.<name> = <64 hex>              (one per installed member, the shell's two files among them)
   library.<versioned file> = <64 hex>   (one per engine library)
   loop.runner.py = <64 hex>             (and weaver_board.py, grant: the loop runner's folder as laid)
   runtime.cudart = <64 hex> <file>      (and cublas, cublaslt, curand)
   cccl = <major>.<minor>.<patch>         (CCCL_VERSION in the CCCL header nvcc reads first)
   selinux-policy = <version>-<release>   (the policy whose macros built the SELinux module)
   ```

   Each `runtime.` line is the file the installed SPU's library name leads to, as
   admin's start step resolves it, and that file's sha256. **Build facts only** (the
   operator's rulings of 2026-11-14): nothing in the record reads the hardware, so a
   stack built with no card serves any host's cards whose architecture the build's list
   names (`weaver-admin-PRD` section 7.2). The driver, `libcuda` and the
   cards are read at each load by `verify-load.sh` and never stored
   (`HowToDeployANewAgent.md` section 4), which also binds each runtime file to the
   file the loader resolves then. A record of the earlier form, which carries
   `driver`, `gpus`, `gpu.<n>` and runtime paths with no digest, is read with those
   lines left unread and binds no runtime file until `update-stack.sh --install`
   rewrites it.

The SPU is the Rust implementation. `create-agent.sh --spu /absolute/path/to/custom-spu`
can still select a separately installed Rust binary for one agent. The Python zipapp
and its installation procedure are retired.

## 3a. Carrying a stack to another box

On the operator's ruling of 2026-11-23 **the binaries are carried** (`weaver-admin-PRD`
section 7.2): a build box writes a carry set, and a run box installs it with no compiler
and no CUDA toolkit. On the build box, as the operator, never under sudo:

```sh
deploy/bootstrap-stack.sh --carry <dir>
```

It makes the checks of section 3 step 1 that concern the build (nvcc, the CCCL window,
`NVCC_CCBIN`, the shell's tools, the SELinux module's) and none that concern this box's
stack, which it neither reads nor writes, so a build box that runs an agent writes a set
beside it. It refuses, before the build:

- a tree that is not a clean git checkout, since a set names one commit;
- a `<dir>` that stands, or whose parent is not a directory the operator owns that no
  group or other can write, or with a directory above it that is neither the operator's
  nor root's, or that a group or other can write and is not sticky (a relative `<dir>`
  is read from the directory the operator ran the script in);
- a toolkit with no library directory for this host's target, and a `CUDA_LIB_DIR` that
  names any other directory.

**A build box needs no card where `CUDA_COMPUTE_CAP` is set.** The engine's kernel build
compiles for a fixed list of architectures, candle's for the one `CUDA_COMPUTE_CAP`
names, and, where it is unset, for the card's own (#636), so a box where it is unset and
no card answers stops at the build. The driver's own library, `libcuda`, which a box
with no driver lacks, belongs to the run box and is never carried. The operator names
the toolkit by the nvcc on `PATH` and the host compiler by `NVCC_CCBIN`, as for any
build.

It then tests and builds as section 3 steps 3 and 4 do, and reads the built SPU with
the engine's output directory and the toolkit's library directory as its library path.
It refuses unless every engine library resolves from the engine's output directory and
each of the four CUDA runtime files from the toolkit's library directory, no library or
symbol version is not found but the driver's, and no other library of the toolkit is
named. Every library the SPU takes from the engine's output directory must be one of the
engine's own, since the set carries those by name. Before it writes the manifest, it
reads the tree again and refuses if HEAD or a tracked file moved during the build (a
checkout made and undone before that read is not seen). It writes the set into a
directory beside `<dir>` and renames it to `<dir>` once the set is whole, never over a
directory that came to stand meanwhile, so `<dir>` is a whole set or does not stand:

```text
<dir>/
  MANIFEST      one row per entry, sorted by path; its sha256 names the set
  build-tuple   the build's half of the install tuple
  bin/          the members, busybox and busybox.applets
  lib/          the engine libraries, and libcudart, libcublas, libcublasLt and
                libcurand, each versioned file beside its links
  deploy/       every file deploy/deployed-copy.txt names, the list included
  connectors/   gate-con and admin-con
  units/        the unit templates of the weaver-admin service and the connectors,
                deploy/units/*.in
  selinux/      weaver.pp, the SELinux module built from deploy/selinux/
  loop/         the loop runner's runner.py and weaver_board.py
```

A set's directories hold files and links and no folder, so the unit templates and the
connectors travel in directories of their own and are never placed under the prefix: the
install lays the units rendered, and the connectors in `/opt/weaver-web/bin`. The loop runner's two files travel in `loop/`, each a file of mode
0644, and the install places them in `<prefix>/lib/weaver-loop/`. **No set carries the
grant**: it names the interpreter, the loader and the libraries of the box that runs
the loop, so the run box's install computes it there.

The manifest opens with `# weaver carry set 1` and `# commit <40 hex>`, and its rows are
`file<TAB><sha256><TAB><0755|0644><TAB><path>` and `link<TAB><target><TAB>-<TAB><path>`
(`deploy/carry_set.py`). `build-tuple` holds the lines of section 3 step 6, with
`build-os = <ID> <VERSION_ID>` (from os-release) after `ccbin`, the `loop.` lines of
the two carried loop files but no `loop.grant`, and a
`build-runtime.<name> = <sha256>` line for each carried runtime file in place of the
`runtime.` lines. The run's last line is the manifest's sha256. Record it with the set:
the install takes it as an argument.

The four CUDA runtime files, libcudart, libcublas, libcublasLt and libcurand, are
carried unmodified, as the toolkit installed them. The licence text that governs them
ships with the operator's CUDA toolkit, and the operator reads it there.

### Installing a carry set

On the run box, as the operator, with sudo for the install step, from the set itself:

```sh
<set>/deploy/install-carry.sh <set> <manifest sha256>            # plan: checks, no sudo
<set>/deploy/install-carry.sh <set> <manifest sha256> --install  # then install under sudo
```

The set brings the two connectors, and the install lays them with the rule section 3
gives: another install's file at one of the five names refuses in the plan, before any
change.

**One install at a time on a box** (#708). With `--install`, once sudo answers and
before step 1, the install takes the install lock and makes the checks above again
under it, so only checks made while it holds the lock admit it. The lock is a kernel
`flock` on `WEAVER_INSTALL_LOCK` (default `/run/weaver-install.lock`), one per box, since
a box holds one stack record. Its folder must stand, held closed by root and writable by
no other principal, or the plan refuses. The folder is judged as it resolves, and every
step after takes the lock at that resolved folder, never through a link above it. Root makes the lock's name where it is absent,
with `touch`, which never replaces a file that stands, and hands it to the running
account, `0600`, in place. The run's own shell then opens it and takes a flock on it
that does not wait, through the box's python3 (`fcntl.flock`, the same kernel lock
util-linux `flock` takes), and holds it to the run's end: through the placing, the
record's rename, the units and the undo. A second install that meets the lock held refuses at once, naming it, and places
and removes nothing. So does one whose open is refused because another install's account
set the owner since. The kernel releases the lock when the run ends, a SIGKILL included,
so a lock file left standing is only a file, and nothing removes it. The plan takes no
lock, and neither `bootstrap-stack.sh` nor `decommission.sh` takes it.

| Run state | Holds the lock | Event | Next state | On the box |
|---|---|---|---|---|
| plan | no | no `--install` | end | nothing |
| plan | no | `--install` | credential | nothing |
| credential | no | sudo refuses | refused | nothing |
| credential | no | sudo answers | locking | the lock's file made where absent, handed to this account, `0600` |
| locking | no | the open is refused (another account set the owner since) | refused | nothing more, no undo armed |
| locking | no | the flock is held by another run | refused | nothing more, no undo armed |
| locking | no | the flock is taken | checking | the lock held |
| checking | yes | a destination stands or is not closed | refused | nothing placed; the lock released at exit |
| checking | yes | the checks pass | placing | the undo armed |
| placing | yes | a refusal or a signal | undoing | |
| placing | yes | the record renamed into place | published | the record stands; the undo disarmed |
| placing | yes | the rename refused (a record stands) | undoing | |
| undoing | yes | the undo finishes, signals ignored | refused | what was placed removed; the lock released at exit |
| published | yes | the SELinux module does not load, or a folder takes no label | refused | the stack stays installed, no unit laid; the lock released at exit |
| published | yes | the units laid, enabled and started | installed | the lock released at exit |
| published | yes | the units' step refused | refused | the stack stays installed; the lock released at exit |
| any holding state | yes | SIGKILL | gone | the kernel releases the lock; what was placed stays |

- L1. At most one install per box is past locking at any time.
- L2. No install places a file, renames the record, lays a unit or runs its undo without
  holding the lock.
- L3. The checks that admit an install are made while it holds the lock. The plan's
  admit nothing.
- L4. An install refused at the lock changes nothing on the box but the lock file's
  existence and owner.
- L5. The lock is held only by a run that still exists, or by a child of it that still
  runs outside sudo. Nothing root runs holds it, since sudo closes the descriptor.
- L6. The lock file's presence means nothing: only a held flock counts, and nothing
  removes the file.
- L7. Only root makes the lock's name, and only the account that last set its owner, one
  that sudo grants root to, can open it.

A SIGKILL while placing leaves what was placed, as before: nothing can run an undo after
it, and the next install refuses on the standing `bin`, `lib` or `deploy`, naming them.

It needs no compiler and no CUDA toolkit, only python3 and ldd, and the interpreter the
loop runner runs under (`WEAVER_LOOP_PYTHON`, default `/usr/bin/python3`). Before sudo,
in the plan and the install alike, it computes the loop runner's grant from that
interpreter as section 3 does, and refuses one that does not resolve or is older than
Python 3.12. Like
`bootstrap-stack.sh`, it refuses where a stack record stands, the admin base holds
anything, `<prefix>/bin`, `<prefix>/lib` or `<prefix>/deploy` stands, or a place it
makes is not held closed by root. Before sudo, it refuses a prefix holding a character
outside `[A-Za-z0-9/._-]`, which the service's unit cannot name unquoted, as
`bootstrap-stack.sh` does. It refuses a set whose manifest's sha256 is not the
one named, and a set that holds any entry other than exactly those its manifest names.
It refuses to run from any deploy copy but that of the set it installs. It runs as the
operator from the set it checks, so it answers for the set only as far as the operator
trusts the digest given to it. The install then:

1. copies the set into a directory that root makes closed under the prefix, and checks
   that copy again, so what root places is what root checked. Root runs no code from
   the operator's set: it first finds by sha256 that its copy of the manifest is the
   one named and its copy of `deploy/carry_set.py` is the file that manifest names, and
   then runs that copy;
2. places `bin/`, `lib/` and `deploy/` under the prefix as root, with the manifest's
   modes, and never `units/`, `selinux/` or `connectors/`; lays the loop runner's folder `<prefix>/lib/weaver-loop/`
   with the files of `loop/` and the grant computed before sudo, and the empty pycache
   folder `<prefix>/lib/weaver-loop-pycache/`, each folder root's 0755 and each file
   root's 0644;
3. reads the placed SPU with `<prefix>/lib` alone as its library path, and refuses
   unless every library and symbol version resolves, the driver's own `libcuda`
   included, the engine and each runtime file resolve from `<prefix>/lib`, and each
   runtime file's sha256 equals the build's `build-runtime.` digest; and refuses unless
   the loop runner's folder holds the two files, each the build's `loop.` digest, and
   the grant, and nothing else, and the pycache folder is empty;
4. judges the deploy copy against the programs in `WEAVER_PROGRAM_DIRS` (by default
   `/usr/local/sbin`, `/usr/local/bin`, `/usr/sbin`, `/usr/bin`, `/sbin` and `/bin`);
5. writes the stack record as section 3 step 6 does, and the install tuple: the build
   half as carried, `loop.grant` of the placed grant, the lines `gate-con` and
   `admin-con`, a `runtime.` line for each runtime file as it resolves here,
   and `carry = <manifest sha256>`. It fills the record in a directory beside it and renames
   that directory into place last, so the record stands whole or not at all;
6. once the record stands, loads the SELinux module from root's checked copy and labels
   every folder of ours that stands (`weaver-admin-Spec` section 12.6; nothing where
   SELinux is off), then lays the weaver-admin service's units as section 3 does,
   each rendered from root's checked copy of `units/` with `<prefix>/bin`, in
   `/etc/systemd/system` (root 0644). systemd reads them again, and they are enabled
   and started where `weaver-admin` and `weaver-admincon` stand, which on a first
   install they do not, so `create-agent.sh` starts them with the first agent.

On any refusal or signal after step 1 and before the record stands, it removes what it
placed, root's copy, the record it was filling, and each directory it made. A refusal
at step 6 leaves the stack installed and the units as far as the step laid them, and
says so: the operator takes the box down, whose purge disables, stops and removes the
units with the box's accounts (section 2), and installs afresh as below.

**The grant is the run box's.** It is computed once, at the install, from the
interpreter that stood then. An interpreter replaced since (a distribution upgrade that
moves Python or its libraries) leaves the grant stale, and the launcher refuses every
load against it (`weaver-coordinator-Spec` section 2.5). A carried box takes no
`update-stack.sh`, so the way to a fresh grant there is the take-down and a fresh
install below.

**There is no loader entry and no ldconfig.** The runtime files are in `<prefix>/lib`
beside the engine libraries. The stack record names `library-path = <prefix>/lib`,
`create-agent.sh` copies that key into each agent's root, and admin gives it to the
agent's processes as their library path (`weaver-admin-Spec` section 6). An agent root
made by hand without `library-path` fails when its SPU is executed.

On a carried box, the deploy scripts are run from `<prefix>/deploy/`
(`HowToDeployANewAgent.md` section 1), except the take-down for a newer set, below.

**A newer set on a box that holds one.** `install-carry.sh` is a first install only, and
`update-stack.sh` refuses a box whose install tuple names a carry set. To put a newer
set on such a box, run the new set's own `deploy/decommission.sh` (section 1), which
archives and removes every agent on the box and the stack, `<prefix>/deploy/` included,
and then install the new set. Run the new set's copy, not
`<prefix>/deploy/decommission.sh`: the purge removes `<prefix>/deploy/`, so a rerun
after a removal that failed would find no script there. The agents are made again with
`create-agent.sh` after the install.

**Check the new set before the take-down.** `install-carry.sh` refuses a box that holds a
stack before it reaches the set's check, so on such a box nothing checks the set before
its `decommission.sh` runs under sudo. The operator checks it by hand first, as the
operator, with the manifest sha256 the set was carried with:

```bash
sha256sum <set>/MANIFEST
awk -F'\t' '$1 == "file" && $4 == "deploy/carry_set.py" {print $2}' <set>/MANIFEST
sha256sum <set>/deploy/carry_set.py
python3 -I <set>/deploy/carry_set.py check <set> <manifest sha256>
```

The first line must print the manifest sha256, and the second and third one digest: the
set's checker is then the file its manifest names, as `install-carry.sh` holds root's
copy to it, and only then is it run. The fourth prints the set's commit when every file
and link of the set, `deploy/decommission.sh` included, is as the manifest names it, and
otherwise refuses, naming the first difference. Together they answer for the set as far
as the operator trusts the digest the set was carried with, as the install does. They
hold for the set as it stood when they ran: whoever can write the set can still change
it before the take-down runs it.

## 4. Agents

The per-agent procedure in full is `HowToDeployANewAgent.md`, and this is the summary.
One at a time, as the operator, plan first, then `--apply`. The script refuses to merge
with anything half-made, so a name that already has an account, a group, a directory,
an agent root, a sudo rule or a declaration must be cleaned up first.

```sh
deploy/create-agent.sh m1 --artifact /opt/weaver/models/<base>.gguf --sha256 <hex> --file-type bf16
deploy/create-agent.sh m1 --artifact /opt/weaver/models/<base>.gguf --sha256 <hex> --file-type bf16 --apply
```

The base is declared by its SHA-256 and its precision, `bf16`, `f16` or `q8_0`, both
required, and `weaver-admin check-model m1` confirms them against the file as root before
the first load (`HowToDeployANewAgent.md` sections 2 and 4).

The store is the embedded sqlite engine, the default (the service engine retired on the
operator's ruling of 2026-10-02 on #1). The script lays the box's three accounts
(gate-con's, admin-con's and the weaver-admin account) where they are absent and judges
them by their shape where they stand (`HowToDeployANewAgent.md` section 0), makes the
agent's two accounts and its access and gate groups,
the agent's folder (root:root 0755, under the stack record's `agent-directory` made
canonical, #578) with the agent's home and the territory in it (root:weaver-<name>-state
0710, with no access entries), the declaration, which names no trace sink, and the
prompt draft in the territory
(root:weaver-<name>-admin 0640; `sudoedit` edits the declaration) and `save-points/`
beside them (root:weaver-<name>-admin 0750), and the agent root staged under a dot-name:
every key copied from the stack record, `territory` and `operator`. **The
territory is the state group's and passes it; the access group reads the files** (the
operator's ruling of 2026-10-08 on #1). The member holds the state group alone, the
box's weaver-admin account holds the state group for passage and the access group for
reading, the box's admin-con account holds its own group alone, the box's gate-con
account holds the agent's gate group for the gate's door, and the agent's own uid holds
neither the state nor the access group. It then proves the boundary (the weaver-admin
account holds the state and access groups and no group of the agent's own, admin-con's
its own group alone, and gate-con's the gate group and no agent's own group and nothing
of the territory, the member can write its state room and the agent's own uid can
pass neither it nor the territory, and the weaver-admin account reads the declaration
and writes nothing of the territory), installs the sudo rule once `visudo` passes it,
and only then moves the root into place, which is the admission. The operator joins
two groups: `weaver-<name>-state` to pass the territory and `weaver-<name>-admin` to read the declaration, the draft, the logs and the
save points. They need a fresh login before they apply (`newgrp` selects one group in
one shell). The gate's caller is the box's gate-con account alone, and the gate refuses
every `system` line: on the operator's ruling of 2026-12-02 the prompt is entered by
admin's `install-state` verb with the agent unloaded, through admin-con or from a root shell
reading the draft `system-prompt.md` (`HowToDeployANewAgent.md` section 4).

Every agent has a store (the operator's ruling of 2026-12-02): its system prompt is
state, and the store engine `none` is retired, refused at the parse. Karl, made without
one by hand, is taken down and made again with `create-agent.sh`
(`HowToDeployANewAgent.md` section 3). The determinism runs that compare against it
move to an agent made with the default store, its prompt entered through admin's
`install-state`; their scripts change in their own act.

Every agent has a schema (the operator's word of 2026-12-12): as its last step, once the
agent stands whole, `create-agent.sh` lays template 1 through admin's `lay-schema`, or the schema
`--schema`, `--schema-version` and `--schema-origin` name together, or none under
`--no-schema`, for an agent whose schema Weaver Web lays (`HowToDeployANewAgent.md`
section 4). **An agent made before the schema holds none,
and is taken down and made again under template 1** rather than laid by hand, so every
agent's store is made under the same schema. A declared schema is never rolled back:
`lay-schema` lays one once and refuses other bytes. Until its schema is laid, an agent's
`validate`, `load`, `restore` and `install-state` refuse `config_invalid` naming
`state-schema`, and `update-stack.sh` names it and asks it no load. **The election is
the laid schema's `[election]`**, and the declaration's `[state-election]` is retired:
an agent made before the schema carries the one `create-agent.sh` wrote, so its
`validate` refuses `config_invalid` naming `state-election` at the parse, and
`update-stack.sh` rolls back over it as over any refusal it does not name. Take such an
agent down before the update, and make it again after.

Then, for each, once its first loop is installed (`HowToDeployANewAgent.md` section 4),
since a new agent holds none:

```sh
sudo WEAVER_ADMIN_CONFIG=/etc/weaver/admin /opt/weaver/bin/weaver-admin validate <name>
sudo "$PWD"/deploy/verify-load.sh <name>   # unload, load, judge admin's answer, check the constituents, unload
```

`verify-load.sh` reads the agent's root, first unloads the agent (taking its leave save
point where a run stands), loads, and refuses a load that does not answer the idle
state, judging the load by admin's own answer, since the trace is no file on the
machine (`weaver-admin-operator-contract` section 8.5). It checks every constituent
`show` names (the agent's or the member's account, its leaf of the agent's cgroup
beneath the agent's scope), and unloads unless told `--keep`,
checking that nothing of the run is left and the agent's cgroup is gone. It needs no
scope of its own: admin's start step asks PID1 for the agent's scope and makes the
agent's cgroup beneath it (`weaver-admin-Spec` section 6.1, `HowToDeployANewAgent.md`
section 4). A failed load needs no clearing by hand: whatever it started dies with its
worker or is ended by the next `unload`. It does not retry the load.

`verify-load.sh` proves a load; a turn proves a turn, run as the box's gate-con account,
the one caller the agent's rule names: `sudo -n -u weaver-gatecon python3 -I - <name>
"<text>" < deploy/turn.py` (`HowToDeployANewAgent.md` section 4).

## 5. What to record in the run log

The box facts of step 0. The archive path and its `SHA256SUMS` line count. What
`--purge` printed under "what remains". The revision `bootstrap-stack.sh` named, its
test count and the install tuple it printed. Per agent: the declaration's sha256, the artifact's sha256, the load
event's `composer` and device, the constituents and their cgroup, and how long the load
took, and the deployment tuple `verify-load.sh` printed: its live rows (the driver and
`libcuda`) and row 7 (the cards) are the hardware half, which the install tuple does not
hold and nothing else records. Anything the scripts refused and what was done about it, since a refusal is the
thing the next box will hit first.

### A look at SELinux, for a trial

`deploy/selinux-record.py` says whether each program runs in its own SELinux domain and
what those domains would refuse (`weaver-admin-Spec` section 12.7). No install lays it.
Copy it and `deploy/selinux.sh` into one folder on the machine.

**First set auditd so that it survives a full disk.** Fedora's own setting suspends it
for good. In `/etc/audit/auditd.conf`, with the spaces, since auditd does not start on a
line without them:

```text
admin_space_left_action = rotate
disk_full_action = rotate
```

auditd reads the file at its start or when it is told to. Tell it, and see that it took the
file, which is a `DAEMON_CONFIG` record of this moment that ends in `res=success`:

```bash
sudo auditctl --signal reload
sudo ausearch --input-logs -m DAEMON_CONFIG -ts recent
```

Then run the script there as root:

```bash
sudo python3 -I selinux-record.py check <agent>    # with the agent loaded
sudo python3 -I selinux-record.py start
# load, use and unload each agent, and run every verb once
sudo python3 -I selinux-record.py stop <new folder>
```

`start` changes the machine: Fedora's rules that keep some refusals out of the record are
off until `stop`, and a reboot does not turn them on again. After a reboot run `stop` all
the same. A list that says `NOT WHOLE` is not used: the trial runs again. Nobody runs
`semodule -B` meanwhile, which turns those rules on unseen.

## 6. The hypervisor, where it differs

- Three cards. A declaration's `devices` names cards in the box's PCI bus order, which
  the harness sets as CUDA's order for the SPU, and `create-agent.sh --devices` chooses
  them (default `0`). Record `serving_device` from the first load and check it is the
  card intended. The two-card tests only the hypervisor can run are the SPU gate's
  business, not this runbook's.
- `CARGO_TARGET_DIR` is set there and shared. Export a fresh one for the install so
  the members are built from this tree and not compared against another project's
  output. Every engine the shared target held on 2026-11-11 was configured with its
  OpenSSL lookup on, which the build step refuses (section 3, step 4).
- The bulk store is local, and exported to the development laptop. Name the archive path on the
  hypervisor side.
- **`store/` in the records of `docs/project/` is the root of the bulk store on the
  machine at hand, not a relative path.** So `store/weaver-testing/x` is
  `weaver-testing/x` under the folder where that machine mounts the store. To find the
  folder, list the mounts with `findmnt` and take the one whose root holds
  `weaver-testing/`. It differs from machine to machine, so the records do not name it.
- `~/.cargo/config.toml` may carry a `CUDARC_CUDA_VERSION` override. Remove it
  (handoff of 2026-09-29, step 2).
- Its recorded runs used the `e69916a` stack and its CUDA user-space libraries. The
  purge removes `<prefix>/lib` and the `backup-*` directories, so if the hypervisor still
  needs that library set for the probe's B1 re-staging, the archive is where it will
  be, and `box-facts.txt` names each library's sha256.
