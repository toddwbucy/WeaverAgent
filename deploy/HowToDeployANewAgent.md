# How to deploy a new agent

**Subject to change.** This runbook runs ahead of the project's actual state. It is only as
authoritative as it remains functional, never above a Spec or a live run, and it stays a
moving target until the repository is locked down (the operator's word of 2026-10-15).

One agent, on a box that already runs the stack. First written 2026-09-30 from the
development laptop redeploy, and rewritten for the start step of #50, which took the agent out of
systemd on the operator's ruling of 2026-10-03: admin stands the agent itself, holds its
run by a run lock, and stands its state member beside it. The run that proved this
layout is logged under `docs/project/`. Standing the stack itself up is `REDEPLOY.md`,
and this document starts where that one ends.

Every command runs from the WeaverAgent tree, as the operator, never under sudo. The
scripts ask for sudo where a step needs it. **On a single-purpose appliance root is the
operator** (the operator's ruling of 2026-11-16, #576): there `create-agent.sh` and
`verify-lifecycle.sh` run as root with `--root-operator`, and their root steps run
without sudo, though root's own sudo still serves the weaver-admin account's rule
(sections 1, 2 and 4). On a workstation the operator is your own account, which can
sudo. `<name>` is the agent's name: a unix user, a group and a directory, so
`create-agent.sh` takes lowercase letters and digits, 2 to 16 characters, and refuses
`gatecon`, `pair`, `stack` and any name beginning `admin` (`weaver-admin-Spec` section
4). Paths below are the defaults, and a box's real values are in the stack record
`/etc/weaver/stack/`, one file per key, which `bootstrap-stack.sh` (or, on a box
installed from a carry set, `install-carry.sh`) wrote and the scripts read, and in each
agent's own root `/etc/weaver/admin/<name>/`, which is all admin reads besides the
territory that root names (`WEAVER_ADMIN_CONFIG` names another base, but a delegated
invocation under sudo always reads `/etc/weaver/admin`). **The whole agent lives in its
territory** (the operator's ruling of 2026-10-07 on #1): the declaration, the prompt
draft, the two logs and the published save points stand in the territory beside the
state room, root's, and nothing of the agent is in your home. **The trace is no file on
the agent's machine**: the worker's record streams to the box's weaver-admin service,
which holds it for Weaver Web's trace connection (`weaver-admin-operator-contract`
section 8.5, `weaver-admin-Spec` section 5). **Each agent has one folder, named after
it** (the operator's ruling of 2026-11-16 on the layout, #578):
`<agent-directory>/<name>/`, holding the territory `weaver-<name>/` and the agent's home
`home/` side by side. The base is the stack record's `agent-directory`, by default
`/var/lib/weaver-agent`, and on an appliance the state drive.

## 0. What an agent is, on disk

Admin makes none of the boundary: the accounts, groups, territory, declaration and root
are the operator's. It verifies them and refuses a load where any piece is missing, so
the pieces are made first and admin is asked last; what admin does make is named in the
table.

| Piece | Path | Owner and mode |
|---|---|---|
| Agent's folder | `<agent-directory>/<name>/`, the stack record's `agent-directory` (default `/var/lib/weaver-agent`, root 0755) | root:root 0755, made by create-agent before the home, holding the territory and the home side by side (#578) |
| Agent account, the worker's uid | `weaver-<name>`, home `<agent-directory>/<name>/home` | system user, nologin, home 2750; its group `weaver-<name>` is its own, held by no connector |
| Member account, the state store's uid (agents with a store) | `weaver-<name>-state`, no home | system user, nologin; its group `weaver-<name>-state`, the state group, is the territory's and stands for every agent, a storeless one included |
| shell-con account, shell-con's uid, with `--shell-con` | `weaver-<name>-shellcon`, no home | system user, nologin, its own primary group `weaver-<name>-shellcon`, joining no group; its uid and gid are its own, neither the agent's nor the member's, which admin's load judges (`weaver-admin-Spec` section 9); it owns shell-con's folder and reaches it only by the descriptor admin's start step hands it, since it cannot pass the territory |
| Access group, the territory files' | `weaver-<name>-admin` | system group, held by the box's weaver-admin account and the operator, never the member or the agent's uid; it reads and never writes |
| Gate group, the gate's door's | `weaver-<name>-gate` | system group, held by the box's gate-con account alone; admin's load lays `<coordination-root>/weaver.run/<name>/gate/` as `weaver-<name>:weaver-<name>-gate 2750`, and the gate binds `gate.sock` there |
| The box's gate-con account, gate-con's service user, one per box | `weaver-gatecon`, no home | system user below `UID_MIN`, nologin, its own primary group shared with no other account; laid by the first create-agent run that finds it absent and judged by its shape by every later one; holds each agent's gate group `weaver-<name>-gate` for the gate's door, and no agent's own group and no state or access group; the one uid each new agent's access rule names |
| The box's weaver-admin account, `weaver-admin-service`'s service user, one per box | `weaver-admin`, no home | system user below `UID_MIN`, nologin, its own primary group shared with no other account; laid and judged as gate-con's is; holds each agent's state group for passage and access group for reading, and no agent's own group; the account each agent's sudo rule names; the service it runs is the trace's custodian, holding each agent's record in RAM until Weaver Web has stored it (`weaver-admin-operator-contract` section 8.5) |
| The box's admin-con account, admin-con's service user, one per box | `weaver-admincon`, no home | system user below `UID_MIN`, nologin, its own primary group shared with no other account; laid and judged as gate-con's is; holds its own group alone, no rule and no reader role; it asks `weaver-admin-service` on the service's socket (`weaver-admin-operator-contract` section 8) |
| Territory | `<agent-directory>/<name>/weaver-<name>/`, in the agent's folder | root:weaver-<name>-state 0710, not setgid: the state group passes to what stands in it by name, which the member holds as its own and the operator and the box's weaver-admin account join; the agent's own uid passes not; none lists; the files' own modes are the wall beneath, and no access entry is set |
| State room (agents with a store) | `<territory>/state/`, where the member writes its save points | member 0700, unreachable by the agent's uid |
| shell-con's store, with `--shell-con` | `<territory>/shell-con/`, where the folder that `run_python` and `write_file` requests work in is saved; the folder itself lives in memory while the agent runs (`weaver-gate-shell-con-contract` section 6) | the shell-con account's, 0700, no access entry, holding nothing beside the `files/` and `lists/` that shell-con makes; laid by create-agent |
| Declaration | `<territory>/agent.toml` | root:weaver-<name>-admin 0640, written by create-agent as root; you edit it with `sudoedit`, and admin refuses any other owner, group or mode |
| Prompt draft | `<territory>/system-prompt.md` | root:weaver-<name>-admin 0640, written by create-agent; you read it through the access group and install it from a root shell with admin's `install-state`, while the agent is unloaded (section 4) |
| Each channel's conversation | `<territory>/conversations` | made by admin's `set-conversation`, root:weaver-<name>-admin 0640, one line per channel, absent where none is set; `install-state`, `install-tables` and `restore` empty it |
| Save points kept | `<territory>/save-points.kept` | made by admin's `keep-save-points`, root:weaver-<name>-admin 0640, one line of JSON with the number to keep and the marks, absent where nobody has set either, and the agent then keeps the newest ten |
| Install record | `<territory>/seeding.pending` | made by admin's `install-state` or `install-tables` directly before its run empties the conversations, root:weaver-<name>-admin 0640, naming the verb; removed once the install answers or the next serving load publishes the room, and while it stands `set-conversation` refuses beside an unconcluded install |
| Operations and worker logs | `<territory>/admin.log` and `worker.log` | made by admin at the first verb, root:weaver-<name>-admin 0640 |
| Published save points and their manifest | `<territory>/save-points/`: `<YYYYMMDDTHHMMSSZ>-<digest>.save-point` and `save-points.manifest` | the directory root:weaver-<name>-admin 0750; each save point root:weaver-<name>-admin 0640, the manifest root 0644, all written by admin |
| Agent root, which is the admission | `/etc/weaver/admin/<name>/`: `worker-binary`, `spu-binary`, `gate-binary`, `coordination-root` (and `library-path`, `headroom-bytes`, `load-bound-seconds`, `shell-binary`, `shell-con-binary` and `python-interpreter` where the stack record has them), copied from the stack record, `gate-con-binary` copied from it too where it names one (the stack's scripts write it, since they lay gate-con) with `gate-con-config` and `gate-con-key` beside it, plus `models-root` (the stack record's, or `/mnt/weaver/models` where it names none), `required-at-load` (the disks that a load waits for: both on an appliance, none elsewhere, `weaver-admin-Spec-vm-environment` section 1), `territory` (the territory's path) and `operator` (the operator's uid, 0 where root is the operator) | root, directory 0755, files 0644, and admin refuses a root that is not root-owned or is group- or world-writable |
| Agent's own folder beside the admin base | `/etc/weaver/<name>/`, the admin base's parent joined with the name; the loop folder `loop/` with up to 8 loops by name, each `<name>.py` beside its cap file `<name>.cap`, goes in it, laid through `weaver-admin install-loop` with the loop the operator builds | root:root 0755, made by create-agent once the agent is admitted, with no loop in it: no loop ships with the stack (the operator's ruling of 2026-12-08); admin's inventory looks in it for `loop/`, and a serving load of an agent without it is refused `ConfigInvalid` naming `loop` (`weaver-admin-Spec` section 4) until the first loop is laid (section 4) |
| Gate-con's part of the agent's folder | `/etc/weaver/<name>/gate/`: `gate-con.key`, which the root program's `gate-request` has gate-con write, and `gate-con.toml`, which its `gate-adopt` lays, each named by the agent's root's `gate-con-key` and `gate-con-config` | the folder root:weaver-gatecon 0750 with one access entry, weaver-admin's `r-x`, made by create-agent after the agent's folder where the stack record names `gate-con-binary`; the config root:weaver-gatecon 0640 with weaver-admin's one `r--` entry, laid by admin; the key root:weaver-gatecon 0640 with none, read by gate-con's group alone (`weaver-admin-Spec` section 4) |
| Gate-con's start | `weaver-web-gate-con@<name>.path`, the agent's instance of the connector's `.path` template, which starts `weaver-web-gate-con@<name>.service` once the config stands | enabled and started by create-agent where the stack record names `gate-con-binary`, the `.path` unit alone, which only waits; the service starts when `gate-adopt` lays the config. Admin starts no unit, and the stack's scripts lay the templates |
| Sudo rule | `/etc/sudoers.d/weaver-<name>` | root 0440, checked by `visudo` |
| Run directory | `<coordination-root>/weaver.run/<name>/`: `run.lock`, `admin.lock` | made by admin, root 0755 |

**The territory is the state group's and passes it; the access group reads the files**
(the operator's ruling of 2026-10-08 on #1). The operator joins two groups, except
root where it is the operator, which reads everything already and joins none:
`weaver-<name>-state` to pass the territory, and `weaver-<name>-admin` to read the declaration, the draft, the logs and
the save points without sudo. The operator joins neither `weaver-<name>` nor
`weaver-<name>-gate`: the gate's caller is the box's gate-con account alone
(`weaver-gate-world-contract` section 1, the operator's rulings of 2026-11-10). An agent
laid by an earlier create-agent.sh has no gate group, so its load refuses naming
`weaver-<name>-gate`: take it down and make it again (no old layout is carried forward,
the operator's ruling of 2026-10-08). The member holds the state group alone and reaches
its room by the territory's passage at 0710, which only that group has; it is not in
the access group, so it reads neither the logs nor the save points, and the trace,
whose content it receives only as the tee's distillate, is no file it could reach. The
box's weaver-admin account holds the state group for passage and the access group for
reading, and no group of the agent's own. The box's admin-con account holds no group
of the agent's. The box's gate-con account holds the gate group for the gate's door and
no group of the agent's own or the territory's. The agent's own uid holds
neither the state group nor the access group, so it cannot pass the territory. The
access group reads and never writes: the weaver-admin account cannot rewrite the
declaration. **The box's accounts reach
every agent laid with them, and the reach is the design** (`weaver-admin-Spec` section
2): WeaverWeb is the operator's console and holds every key, so per-agent accounts would
bound nothing. A session that predates the join needs a fresh login before the groups
apply: `newgrp` selects one group in one shell.

## 1. Before you start

- The stack is installed: `ls /opt/weaver/bin` shows the members (`deploy/REDEPLOY.md`
  section 0's table) and the shell's `busybox` and
  `busybox.applets` (#29), `ls /etc/weaver/stack` shows the stack
  record, and `ls /etc/weaver/admin` shows the agents already admitted, one root each.
- On a box whose stack was installed from a carry set (`deploy/REDEPLOY.md` section
  3a), the deploy scripts are run from the stack's own copy, `<prefix>/deploy/`, since
  the box holds no checkout: `<prefix>/deploy/create-agent.sh`,
  `<prefix>/deploy/verify-load.sh` and the others that copy holds. The take-down for a
  newer set is the exception: it runs the new set's own `deploy/decommission.sh`
  (`REDEPLOY.md` section 3a). The carry set carries the loop runner and its install
  computes the grant on the box. It carries no loop, and `create-agent.sh` lays none
  there, as on any box.
- The artifact is on the box, under `/opt/weaver/models`, and its hash is known, for a
  split or a directory the list section 2's command prints. An
  agent's identity is its artifact as much as its prompt, so record the sha256 in the
  run log with the declaration's.
- The name collides with nothing and is neither `gatecon` nor `pair` nor one beginning
  `admin`, which name the box's accounts and refuse: `id weaver-<name>`, `id
  weaver-<name>-state`, `id weaver-<name>-shellcon`, `id weaver-<name>-relay` and
  `getent group weaver-<name> weaver-<name>-state weaver-<name>-shellcon
  weaver-<name>-admin weaver-<name>-trace` fail (a relay account or trace group standing
  is an agent laid before the trace streamed to Weaver Web, taken down first by section
  7), the agent's folder `<agent-directory>/<name>`, `/etc/weaver/admin/<name>`,
  `/etc/weaver/admin/.<name>.partial` and `/etc/sudoers.d/weaver-<name>` are absent. The
  script checks all of this and refuses rather than merging, because a half-made agent
  that looks whole is worse than an absent one. A run that stops after it has laid
  anything, by a refusal, a failed step or a signal, ends naming what it laid, in order
  (`STANDS:`), and the one thing it was laying when it stopped, which may stand in part
  (`MAY STAND:`), for the take-down in section 7 (#600).
- `weaver-gatecon`, `weaver-admincon` and `weaver-admin` either are absent, and apply
  lays them, or stand in the box's shape: `getent passwd weaver-gatecon weaver-admincon
  weaver-admin` shows a uid above 0 and below `UID_MIN` and a nologin shell, and each
  one's primary group has no members and is no other account's. Each holds no group but
  what it may hold: `weaver-gatecon` its own group and agents' gate groups
  `weaver-<name>-gate`, and no agent's own group `weaver-<name>`, `weaver-admin` its own
  group and agents' `weaver-<name>-state` and `weaver-<name>-admin`, `weaver-admincon`
  its own group alone, and none any other group, `wheel`, `sudo` or `docker` among them.
  The plan says which it found, and refuses an account in any other shape.
- `/etc/sudoers` includes `/etc/sudoers.d` (`@includedir /etc/sudoers.d`).
- The box's sudo is the original sudo (`sudo --version` prints `Sudo version`), not
  sudo-rs, whose visudo refuses `Defaults:weaver-admin !pam_session`, a line the
  agent's rule carries (`weaver-admin-operator-contract` section 2). With `--apply`,
  `create-agent.sh` checks the include and the rendered rule before it makes anything,
  and names sudo-rs where visudo refuses the rule.
- The operator's own sudo runs commands as other accounts (`(ALL)`, not `(root)` alone):
  the wall checks run as the agent's accounts, and a drop that sudo refuses stops the
  run, naming sudo.
- **Running commands as an account.** A command a deploy script runs as another account
  is handed nothing of yours but what the step names, in either mode, since any process
  of that account's uid can read its environment and open its descriptors through
  `/proc` while it runs. `create-agent.sh`, `verify-lifecycle.sh`, `verify-load.sh` and
  `update-stack.sh` all run such commands through one helper, `deploy/account-drop.sh`
  (#590):
  - `runuser` or sudo itself starts under `env -i`, with sudo's default `secure_path` as
    `PATH` and nothing else. The command starts under a second `env -i`, with that
    `PATH` and the variables the step names alone. So no environment block a process of
    the account's uid holds carries anything of yours or of what sudo's `env_keep`
    names, and the command's own block holds that `PATH` and the named variables alone.
  - Its standard input is `/dev/null`, or a file the script opens for it. Every other
    descriptor the script holds is closed, and where `/proc` is not mounted, nothing is
    run.
  - Its standard output and standard error are pipes the script holds and copies on.
    After the command exits they get 5 seconds to drain: a process the command left
    holding them then is cut off, and the step fails saying so.
  - It runs under `setsid` (util-linux), with no controlling terminal. An interrupt or a
    hangup still ends it, since the script passes the signal on.

  **One window stays open, #605**, split from #590 and taken up after the first agent
  runs on an appliance (the operator's ruling of 2026-11-17): under sudo, the `timeout`
  that sudo starts as the account holds the terminal sudo hands it, until the `setsid`
  it starts takes the command out of that terminal, before the command's own `env` runs.
  `timeout` runs no code of the account's. In root mode `setsid` runs before `runuser`,
  so no process of the account's holds a terminal. In the operator's mode these drops
  find the credential `sudo -v` caches by sudo's default `timestamp_type`, the terminal.
  Under the non-default `timestamp_type=ppid` they do not, since their sudo's parent is
  a subshell of the script, so the run is refused at its first drop.
- `runuser` and `setsid` (util-linux) are on every box: `verify-load.sh` runs as root,
  and makes its reads as the agent's accounts through `runuser`, and refuses by name
  without them.
- On a single-purpose appliance, where root is the operator, `runuser` (util-linux) is
  on the box: in root mode the wall checks and the closing probe run as the agent's
  accounts through it, and no sudo credential is asked for. The include and the
  original sudo still bind, since the weaver-admin account's rule is sudo's, and root
  lists that rule through sudo at the end.
- With `--home-quota`, whose home cap is an ext4 project quota, the agent-directory
  stands on ext4 mounted `prjquota`, and `chattr`, `lsattr` (e2fsprogs), `repquota` and
  `setquota` (the quota tools) and `findmnt` are on the box. Without it the drive and
  these tools are not judged: shell-con needs no quota of the drive.

## 2. An agent with a store

`create-agent.sh` does the whole of section 0 and then proves the boundary. Plan
first. The plan needs no sudo and prints exactly what apply will make.

```sh
deploy/create-agent.sh <name> --artifact /opt/weaver/models/<artifact> --sha256 <hex> --file-type bf16
deploy/create-agent.sh <name> --artifact /opt/weaver/models/<artifact> --sha256 <hex> --file-type bf16 --apply
```

**The base's digest and precision are declared here** (`weaver-types-Spec` section 2),
and both are required. `--sha256` is the SHA-256 of the artifact's one file, as
`sha256sum` prints it, or for a split or a directory the files' digests comma-separated
in the order the weights hash reads them. `--file-type` is the precision the operator
chose: `bf16`, `f16` or `q8_0`, and a safetensors artifact takes `bf16` alone. The script
judges their shape and reads no model file. `check-model` confirms them against the files
before the first load (section 4).

**The list is in the canonical walk's order**, each directory's names sorted as bytes,
one directory at a time, dot-entries and all under them aside, links followed. A sort of
whole paths does not give it: `find | sort` puts `a-c` before `a/b`, since `-` sorts
before `/`, and `check-model` then refuses `ModelMismatch`. This prints the list for a
file, a split named by any of its shards, or a directory, reading each file once:

```sh
python3 -I - /opt/weaver/models/<artifact> <<'EOF'
import hashlib, os, re, sys

def walk(directory):
    for name in sorted(os.listdir(directory), key=os.fsencode):
        if name.startswith("."):
            continue
        path = os.path.join(directory, name)
        if os.path.isdir(path):
            yield from walk(path)
        elif os.path.isfile(path):
            yield path

def digest(path):
    sha = hashlib.sha256()
    with open(path, "rb") as file:
        for chunk in iter(lambda: file.read(1 << 20), b""):
            sha.update(chunk)
    return sha.hexdigest()

artifact = sys.argv[1]
split = re.fullmatch(r"(.+)-([0-9]{5})-of-([0-9]{5})(\.gguf|\.safetensors)",
                     os.path.basename(artifact))
if split and not 1 <= int(split.group(2)) <= int(split.group(3)):
    split = None
if os.path.isdir(artifact):
    files = list(walk(artifact))
elif split:
    stem, _, count, suffix = split.groups()
    files = [os.path.join(os.path.dirname(artifact), f"{stem}-{index:05d}-of-{count}{suffix}")
             for index in range(1, int(count) + 1)]
else:
    files = [artifact]
print(",".join(digest(path) for path in files))
EOF
```

**On a single-purpose appliance root is the operator**, and root runs both lines with
`--root-operator` added (the operator's ruling of 2026-11-16, #576). The root's
`operator` key is then 0, every root step runs directly, every look as another account
goes through `runuser`, and root joins no group. Root without the flag refuses, so a
workstation run as root by accident still refuses, and the flag under any other uid
refuses.

**An option that takes a value is given once.** `create-agent.sh` refuses a second one
before it reads or makes anything, the same value included. It names both values and
takes neither. This matters most for `--connector-role`: with `observer` and then
`operator`, a script that kept the last would write the wider sudo rule. `--schema`,
`--schema-version`, `--schema-origin` and `--no-schema` are each given once too, and a
repeat refuses with their own words. `--apply`, `--shell-con` and `--root-operator` take no
value, so a repeat changes nothing.

The store is the embedded sqlite engine, `--engine sqlite` and the default, the one
engine this build provides (#1, #86), and any other engine refuses as one this build
does not provide, `none` among them (section 3). `--session` names the session the
declaration opens, default `<name>-001`. `--spu <path>` gives this agent its own SPU,
written as its root's `spu-binary` in place of the stack record's (a separately
installed Rust SPU, for instance), and without it the agent serves from the stack's.
`--connector-role operator|observer` chooses which command lines the agent's sudo rule
grants the box's weaver-admin account, section 5, default `operator`. Four options set
the decoder (#580): `--devices i,j,...` names its device ordinals in the box's PCI bus
order, the given order kept as the shard order, default `0`. `--context-capacity n` sets
the session's context in tokens, default 32768. It refuses a count below the reply's
bound, as the script's own consistency rule: no load compares the two, but a turn
allowed more tokens than the whole context contradicts the declaration. **A load refuses
a context longer than the model was trained for**, unless the model's file names a
stretching of its positions, so give a smaller count for a model trained on fewer than
32768 tokens. `--reply-tokens n` sets that bound, the most tokens of one reply, default
4096. The script writes it as `max-tokens-per-turn`. `--turn-context
continuous|independent` writes the top-level election, and without it nothing is written
and the agent reads `continuous`. The election retires on the operator's ruling of
2026-12-02, context management being the loop's, and the option goes with the code act
that removes it. Each refuses before anything is made what a load refuses without the
model or the cards: an empty device set, an ordinal named twice, a capacity or a reply's
bound that is not a count from 1 to 4294967295, or a third turn-context word. An ordinal
the box has no card for, whether the model spans the devices, and whether each card has
room are the SPU's to judge at the load, which `verify-load.sh` shows. `--home-quota
<size>` caps the agent's home (#585), a whole size in binary units such as `512M`, `64G`
or `2T`: the home and the directories and regular files useradd laid in it take their
own ext4 project (a link the skeleton lays is passed over), the agent's uid, the home's
directories take the inherit flag, which ext4 sets on a directory alone (#600), and the
project's limits are set on the drive: the size, and one file per 16 KiB of it. The cap
bounds the agent's own writes in its home, so they cannot take the space or the inodes
the save points and the state room need on the same drive: it bounds the space and the
count of files. The shell the gate runs for the agent refuses the attribute changes
`chattr` makes (`weaver-gate-Spec` section 8.1, #587), so no command the agent runs
moves its files out of the cap's project. The agent's folder carries the same project,
the mark that tells `decommission.sh` the cap is this script's, without the inherit
flag: the script clears the flag on the folder before the mark, since a base that
carries it passes it on, and the territory and the state room made in the folder would
join the cap. Without the option the home is not capped. A malformed size, a base not on
ext4, an ext4 base not mounted `prjquota`, or a missing tool refuses before anything is
made. A project the drive already carries with any usage or any limit refuses once the
agent's account stands, since the project is its uid: take that account and its home
down by section 7, and free the project first only where it is a limit an earlier run of
this script left.

Apply first checks that `/etc/sudoers` includes `/etc/sudoers.d` and that visudo accepts
the rendered rule, and refuses before it makes anything otherwise. It then lays the
box's three accounts where the plan found them absent and judges them by their shape,
adds `weaver-gatecon` to the agent's gate group and `weaver-admin` to its state and
access groups, leaves `weaver-admincon` in its own group alone, makes the agent's
accounts and the territory, writes the declaration and the draft into it as root, then
stages the agent root under the dot-name `/etc/weaver/admin/.<name>.partial`, which
admin's name check never admits, and probes the boundary: the member can write its state
room, the agent's own uid cannot enter it nor pass the territory, the weaver-admin
account holds the state and access groups and no group of the agent's own, the gate-con
account holds the gate group and no agent's own, state or access group, the admin-con
account holds its own group alone, and the weaver-admin account reads the declaration
and can write neither it, the draft nor the save points directory. A refusal there is
the boundary being wrong, not the agent, and leaves the staged root in place to read and
remove. Each probe runs as the account it names (through `runuser` in root mode) through
the shell's own `[`, so a `test` command that ignores supplementary groups changes no
answer. Then the sudo rule is staged, checked with `visudo -cf` again, and installed,
and only after all of it does the root move to `/etc/weaver/admin/<name>/`, which is the
admission. The last step runs one line through the rule as `weaver-admin` (`validate`
for the operator role, `show` for the observer), the way `weaver-admin-service` does. A
process's groups are fixed at its start, so a running service takes the new agent's
groups only when it restarts: where the stack laid the service's units, the script
enables the socket and the service, restarts a running `weaver-admin-service`, and
starts both. After a few seconds both must read active, and the service must not have
been restarted by systemd in that time: a refused step, a unit not active or a service
systemd restarted stops the script, which says the agent stands made and names
`journalctl -u weaver-admin.service`. The agent needs no take-down then, only the
service. An agent made under another admin base is none of the service's, which is
left as it is. A gate-con already running takes the new agent's gate group only when
WeaverWeb restarts it.

The declaration the script writes is a working default: the artifact, the devices and
the context the options above name (`[0]` and 32768 tokens by default), the tools
`--tools` names (none by default, #29), surprisal on, and the store's engine, and no
sink, the record streaming to the weaver-admin service. Its `allowed-uids` names the
gate-con account's uid alone. It carries no system prompt: the prompt is state, on the
operator's ruling of 2026-10-06, and enters state through admin's `install-state` verb
alone (section 4), the gate refusing every `system` line. Beside the declaration the
script writes the draft, `<territory>/system-prompt.md`, a plain prompt that is yours to
edit. To change a value later, edit `agent.toml` before validating, all but `tool-set`:
a changed tool set makes a new agent (below). Both files are root:weaver-<name>-admin
0640: `sudoedit <agent-directory>/<name>/weaver-<name>/agent.toml` edits one, and you
read either through the access group. The fields are in
`docs/technical/weaver-agent/agent-declaration.md`, a snapshot of 2026-08-25 that still
shows an identity table, and `docs/crates/weaver-types/weaver-types-Spec.md` section 2
is the authority. A required key absent, or any key misspelled, refuses the parse by
name, and the optional keys (`tool-set`, `tool-answer-bytes`, `turn-tool-seconds`,
`binding-kind`, `gate-instruction`, `state-schema`, `state-store`, `lifecycle`,
`turn-context`, `shell-con`) carry the absence their Spec rules.
`state-schema` is admin's to write, by `lay-schema` alone (section 4), and the election
the state member applies is the laid schema's `[election]`: a declaration carrying the
retired `[state-election]` refuses naming it. `turn-context = "independent"` (#423), a
top-level key that `--turn-context independent` writes, answers every turn from the
seated prompt and that turn's request alone, the decode context returned to the prompt
before each turn and the load event naming the election. Absent, it is `continuous`, the
conversation accumulating as before. The key retires with a later code act
(`weaver-types-Spec` section 2): a flush is then the loop's alone.

**The tools are chosen when the agent is made: `--tools`.** It takes the registered
tools' names, comma-separated, each once and in any order: `sh`, `run_python` and
`write_file`. The script writes them into the declaration's `tool-set`, and without the
option it writes `tool-set = []`, no tool:

```sh
deploy/create-agent.sh <name> --artifact <path> --sha256 <hex> --file-type bf16 \
  --tools sh,run_python,write_file --shell-con --apply
```

It refuses an unknown name, a name given twice and an empty item, `--tools ""` among
them, before it makes anything. `run_python` and `write_file` run in shell-con, so a
list naming either refuses unless `--shell-con` is given too (below). What the tools need
must stand first: for `sh`, the stack record's `shell-binary` and its applet list, and
for the other two its `shell-con-binary`, and for `run_python` also its
`python-interpreter` and the interpreter tree's manifest. A key the record lacks, or a
file that is absent, a link or not held closed by root, refuses before anything is made,
since admin would refuse the agent at `validate`. The interpreter's tree is laid by
`deploy/shell_con_tree.py`, apart from the stack's scripts, so a record can name it
before it stands.

**A changed tool set makes a new agent, as a changed schema does** (the operator's
approval of 2026-12-24, `weaver-types-Spec` section 2). To change an agent's tools, take
it down by section 7 and make it again with the `--tools` it should have. Do not change
`tool-set` on a standing agent with `sudoedit`. Nothing stops you today: no verb
compares the tool set with the one the agent was made with, so an edited one loads where
its tools' own checks pass.

**How much of a tool's answer the model is given: `tool-answer-bytes`** (the operator's
approval of 2026-12-25, `weaver-types-Spec` section 2). It is a top-level key beside
`tool-set`, one number for every elected tool: 16384 bytes where the declaration is
silent, and 1024 to 61440 where it is named. A longer answer keeps the start of standard
output and the end of standard error and says how much was cut. The script does not
write the key. To change it, add it to `agent.toml`, as `tool-answer-bytes = 32768`,
above the first table, then validate and load again. An agent that elects no tool
refuses it by name. The model learns of the number only from the seated system prompt,
so print the tools' text and install the prompt again after you change it (section 4).

**How long a turn's tools may run in all: `turn-tool-seconds`** (the operator's approval
of 2026-12-25, `weaver-types-Spec` section 2). It is a top-level key beside
`tool-answer-bytes`: 180 seconds where the declaration is silent, and 1 to 3600 where it
is named. Every call of a turn spends from it. A call is killed when it runs out, and
later calls of that turn are refused, so the model answers with what it has. **For a
program that needs longer than 180 seconds, raise this and the `[shell-con]` table's
`clock-max-seconds` both**: a call ends at whichever comes first. Weaver Web states that
its connectors wait at least 240 seconds for a turn, so a larger number can outlast one.
The script does not write the key, and an agent that elects no tool refuses it by name.

**The shell** (#29). `--tools sh` offers the agent one tool, a POSIX `sh`
(busybox's ash) over the stack's listed commands (`<prefix>/bin/busybox.applets`), in
the agent's home, with no network, confined as `weaver-gate-Spec` section 8.1 states.
The agent's root needs `shell-binary`, which `create-agent.sh` copies from the stack
record. An agent made before the stack named it carries none and refuses at `validate`
until it is recreated. The model learns the tool from the system prompt alone, so put
the text admin prints for it in `system-prompt.md` before the prompt is installed
(section 4). That text does not list the commands: name the ones the agent needs
yourself.

**An adapted agent** (the weaver-spu adapter binding amendment, ADP-1, ADP-2 and
ADP-5). A LoRA adapter rides the base binding as its `adapter` table, declared with
four flags, all four or none:

```sh
deploy/create-agent.sh <name> --artifact /opt/weaver/models/<base> \
  --sha256 <hex> --file-type bf16 \
  --adapter /opt/weaver/models/<adapter>.gguf --adapter-sha256 <hex> \
  --adapter-scale 1.0 --base-blake3 <hex> --apply
```

The script computes nothing. `--adapter-sha256` is the adapter file's SHA-256, from
the conversion record, and `--base-blake3` is the BLAKE3 the base was trained against,
from the fixture report; both are 64 lowercase hexadecimal characters. `--adapter-scale`
is a finite decimal (`1.0`, `0.7`). The script refuses a partial set, a digest of
another shape and a scale that is not a finite decimal, before it makes anything. The
SPU checks both digests at admission, on the path the LoRA fixture proves: a file that
does not hash to the declared digest refuses `ArtifactUnreadable` at `adapter-hash`, and
a base that is not the declared one refuses `DeviceCannotAdmit` at
`adapter-base-identity`. The SPU's line in `worker.log` names the adapter's path, the
stage and the identity the check ran as.

**The adapter file takes the base's custody**: a regular file owned outside the agent's
uid, readable by it, and not writable by it (LoRA amendment LORA-2). A file the agent's
uid owns, or one it can write, refuses at `adapter-custody`. Admin checks only that the
path is named; the SPU resolves and judges it at admission. The adapter is part of the
binding, so adding, changing or removing it is a declaration edit followed by a reload,
like a change of base.

### An agent that runs Python: `--shell-con`

**`--shell-con` gives the agent shell-con's account and store**
(`weaver-gate-shell-con-contract` sections 6 and 8), on the operator's approval of
2026-12-22: give it to an agent whose `--tools` names `run_python` or `write_file`,
which the script refuses without it. `--shell-con` alone elects neither tool. Without it,
no part of shell-con's is laid, and the plan and the run each say so. Admin's load
refuses a declaration that elects `run_python` or `write_file` where shell-con's account
or its store is absent, so an agent made without `--shell-con` cannot elect shell-con:
take it down by section 7 and make it again with `--shell-con`. The name
`weaver-<name>-shellcon` is refused either way where an account or group of it stands.
With `--shell-con`, the account `weaver-<name>-shellcon` is laid after the member's, as
the member's is. Once the territory stands, `<territory>/shell-con/`, the store, is laid
shell-con's and 0700. **The folder the programs work in lives in memory**, at `/run/work`
in shell-con's own namespace, bounded by `[shell-con]`'s `folder-bytes` and
`folder-files`; a load whose mount of it is refused refuses. shell-con and its programs
together hold at most `[shell-con]`'s `memory-bytes`, 8 GiB where it is silent, the
folder's pages among them. The store is bounded by
`store-bytes`, which shell-con counts. **A store that holds anything beside `files/` and
`lists/` refuses the load**, naming the entry: an earlier build kept the folder there, so
take the agent down by section 7 and make it again. At `--apply`, once the territory
stands, the run checks that shell-con's uid cannot pass it, and refuses where it can. The
stack record's `shell-con-binary` and `python-interpreter` are copied into the root where
it names them; admin requires them only where the tool-set elects shell-con, and the
interpreter's tree is laid apart from these scripts.

**The box must hold every library the interpreter's tree needs from outside itself**
(`weaver-gate-shell-con-contract` section 9), and no script installs one. The tree built on
2026-12-24 needs `libgomp`, GCC's OpenMP runtime, which a clean box may lack: on Fedora,
`sudo dnf install libgomp`. Look before the install: `ls -L /usr/lib64/libgomp.so.1`
names the file where it stands. It also needs `libgcc_s`, `libstdc++`, `libz` and
`libexpat`, and no check at an appliance image's making looks for those four: where one
is missing, this install is the first to say so. The installer has no run that only
checks, but `deploy/shell_con_tree.py install` works out what the tree needs before it
moves anything that stands: where a library is missing it refuses with one `REFUSED:`
line that names the file and the library it needs, and leaves the box as it was. Install
the package that holds the library, then run the install again. Once the tree stands,
`<prefix>/lib/weaver-shell-con-python.closure` lists every file it reads from the box.

## 3. No agent without a store

**Every agent stands on its state member** (`weaver-types-Spec` section 2, the operator's
ruling of 2026-12-02). The store engine `none` is retired: a declaration electing it
refuses `config_invalid` naming `state-store.engine`, and `create-agent.sh` refuses
`--engine none` as an engine this build does not provide. An agent declared storeless
under an earlier build is taken down (section 7) and made again with `create-agent.sh`.

**`tunable-values` carries the six sampling defaults every generation sends**
(`weaver-coordinator-Spec` section 6.1): `temperature`, `top-k`, `top-p`,
`repetition-penalty`, `repetition-window` and `seed`, each required. A serving
declaration missing one refuses every load, the refusal naming `tunable-values.<name>`,
and `update-stack.sh` names each standing agent that lacks one before it builds.

**An agent carried between boxes keeps its declaration byte for byte**, with only the
paths and the access rule's uid changed, and its prompt is seeded on the new box from
the same draft (section 4): the determinism runs compare against both, and the load
event records the declaration's sha256.

## 4. Validate and prove the load

**The order for a new agent** is a loop, the state schema, `validate`, the prompt, then
the load. `create-agent.sh` lays template 1 as the schema unless told otherwise, so a
loop is what is usually missing. `validate` refuses until the loop and the schema are
laid, and its answer carries the text that tells the model its tools, so the prompt of
an agent with tools comes after it.

**First, a loop.** No loop ships with the stack, and `create-agent.sh` lays the agent with
none (the operator's ruling of 2026-12-08), so `validate` and every serving load refuse
`ConfigInvalid` naming `loop` until one is laid. Build the first loop in Weaver Web,
whose Apply lays it through admin-con's `install_loop`. From a root shell,
`install-loop` reads the operator contract's frame (section 8.9) on standard input, the
wire file after its header line, which names the loop, here `default`, and may name its
decode cap, 1 to 63, 8 where absent:

```sh
f=<the wire file>
{ printf '{"length":%d,"sha256":"%s","name":"default"}\n' "$(stat -c %s -- "$f")" "$(sha256sum < "$f" | cut -d' ' -f1)"; cat -- "$f"; } \
  | sudo WEAVER_ADMIN_CONFIG=/etc/weaver/admin /opt/weaver/bin/weaver-admin install-loop <name>
```

It answers `{"kind":"loop_installed",...}` naming the file's sha256, the loop and its
cap. An agent lays up to 8 loops by name, each a name of `a` to `z`, `0` to `9` and `-`,
and the run composes with `default` where it is laid. `read-loop` reads one back, its
line `{"name":"default"}` on standard input, or lists them all with `{"list":{}}`:

```sh
printf '{"list":{}}\n' | sudo WEAVER_ADMIN_CONFIG=/etc/weaver/admin /opt/weaver/bin/weaver-admin read-loop <name>
```

`remove-loop` removes one laid loop, its line `{"name":"<loop>"}` on standard input,
under the invocation lock. It answers `{"kind":"loop_removed","name":...}`, or
`{"kind":"no_loop"}` where no loop of that name is laid, and `admin.log` names the
removed file's sha256. A loaded agent keeps the loops its load read until the next
load. Removing the last loop is allowed, and a serving load then refuses as one with
no loop laid does:

```sh
printf '{"name":"triage"}\n' | sudo WEAVER_ADMIN_CONFIG=/etc/weaver/admin /opt/weaver/bin/weaver-admin remove-loop <name>
```

An agent laid with the retired layout's one `loop/wires.py` is refused by name until
`deploy/update-stack.sh --install` moves it: before each agent's validate it lays
`loop/default.cap` holding 8 and renames `wires.py` to `default.py`, printing one line
per agent moved. Where `default.py` already stands beside it, the update refuses naming
the agent and leaves both: remove the one that should not stay, as root, and run the
update again. Where `loop/` is a symlink or not a folder, it refuses naming the agent
too, and a rollback puts back every move the update may have made. The loop library's
`loop-runner/library/context-keeping.py` is one wire file to start from, and
`loop-runner/library/bare.py`, the bare loop (`Loops/bare-loop.md`), another: every turn
from the identity prefix, or an empty context where nothing is seated, one decode, for a
baseline. A third, `loop-runner/library/docs-lookup.py` (`Loops/docs-lookup-loop.md`),
asks a second decode where the turn's newest program failed, and needs that document's
two named queries in the laid schema. Seeding the prompt (below) needs no loop.

**Who owns the models folder.** On an appliance the setup hands the model mount to the
account of admin-con, `weaver-admincon`, mode 0755, and it stays that account's, since a
model is fetched whenever the operator confirms one in Weaver Web. What the fetch lays is
that account's too, folders 0755 and files 0644. So every agent's account reads a model
there and none can write one, and no agent joins a group for it. On a box that root
provisions by hand, keep the folder and its files root's, or another account's that is no
agent's, open to read and closed to every other writer.

**Then, the model's check** (`weaver-admin-Spec` section 4, the model's check at
pairing). With the agent down, `check-model` reads the declared base as root beneath the
agent's models root, its root's `models-root` (by default the model mount
`/mnt/weaver/models`), or `/opt/weaver/models`, and confirms its precision at the header and its
bytes against `sha256`, file by file. A console asks it at pairing through admin-con's
`check_model`. On a standing stack, run it from a root shell:

```sh
sudo WEAVER_ADMIN_CONFIG=/etc/weaver/admin /opt/weaver/bin/weaver-admin check-model <name>
```

It answers `{"kind":"model_checked","file_type":"bf16","files":1,...}`, or
`model_mismatch` naming the check, the declared and the found value and the path, or
`model_unread` naming the path and the reason, or `chat_form_untested` naming the kind
of model and its chat form (the operator contract section 8.13). It
reads the whole base, about 58.6 GB for a 30B model at 16 bits, and loads nothing.

```sh
sudo WEAVER_ADMIN_CONFIG=/etc/weaver/admin /opt/weaver/bin/weaver-admin validate <name>
sudo "$PWD"/deploy/verify-load.sh <name>
```

**Every load runs in the agent's own scope** (`weaver-admin-Spec` section 6.1): admin's
start step asks PID1 for the transient scope `weaver-<name>.scope` in `weaver.slice`,
moves itself into it, confirms the move by its own reading, and makes the agent's cgroup
beneath it. So a load needs no wrapper: a direct load from root's shell, a script that
loads, and a load through the agent's sudo rule from the service's own unit stand the
agent in the same place. The load refuses `boundary_unverified` where PID1 does not move
it within ten seconds, or where the scope carries no delegate mark, or where it, a file
delegated with it, or any cgroup above it is not root's (#166's guard: no account but
root may be able to move the agent's processes out of its cgroup). A scope still holding
an ended run's leftovers refuses `agent_running`, and `unload` ends them. The host needs
systemd's `busctl` at `/usr/bin/busctl`.

`validate` answers `{"kind":"validated"}`, with `tool_text` beside the kind where the
agent elects a tool (below), or a refusal naming the field or the boundary piece.
`verify-load.sh` validates, first unloads the agent (taking its leave save point where a
run stands), then loads, and prints the binding's base and adapter as declared (`none`
for a base-only agent). **It judges the load by admin's own answer**: the load must
answer the idle state, and `show` must name the run's constituents. The trace is no file
it could read: the record streams to the weaver-admin service, and Weaver Web reads it
there (`weaver-admin-operator-contract` section 8.5), so no verifier takes the feed from
Weaver Web's trace connection. It reads `show`'s constituents and checks each: it runs
as the agent's or the member's account, and it sits in the agent's cgroup beneath the
agent's scope, `weaver.slice/weaver-<name>.scope/weaver-<name>/` (the member in
`constituents/`, the worker in `worker/run/`). It then unloads, and checks that every
constituent is gone, the agent's cgroup is gone, and `show` reads unloaded. A load that
does not answer `idle` is refused, and the worker's own words are in
`<territory>/worker.log`, the state member's in `<territory>/state/state.log`. Each
turns over where a run starts and it holds 10 MiB or more, and the older file stands
beside it as `.1`. In the
record Weaver Web holds, a healthy first load writes `load`, plus `recall` where the
agent has been seeded; a load writes no `message.system`, the prompt being on the trace
only in the `Seeding` run that entered it. The load event's payload names the session,
the run, the store, the declaration's hash, the composer (`worker`), and the `stack`
hashes of the installed members.

**Then it prints the agent's deployment tuple**, through `deploy/agent_tuple.py` beside
it, before the constituents are read. The rows are those of the tuple survey of
2026-11-08 (1, 2, 3, 6, 7, 8 and 9), with the live rows, the state engine and the restore rows.
Each line ends in one status word: `recorded`, `derivable`, `absent` or `FAULT`. **The
helper is handed no record**: the trace is no file on the machine, so every row read
from the load event or a `model.measurement` (row 1 for a base-only agent, the state
engine, what the load restored, and the record's binding to the box) reads `absent`,
saying no load event was read, until Weaver Web can hand a run record back.
- **Row 1, the artifact and its weights hash.** The hash is admission's BLAKE3, which no
  tool on the box computes. For an adapted agent it is the declared `base-blake3`, since
  admission refuses a base that differs. For a base-only agent it is a record's latest
  `model.measurement` naming the path admission resolved (the declared file, or the
  container a declared directory resolves to), and `absent` where no record is read:
  the load itself records no hash.
- **Rows 2 and 3, the family, the chat template and the formats**, from the artifact's
  GGUF header. The header is read as the agent's own account, the one admission reads it
  as, and never as root. A declared directory is first resolved to its one container by
  admission's rule (a single `.gguf` or `.safetensors` file, or one split's first
  shard), and row 1 names that container.
- **Row 7, the devices.** Each declared ordinal names its card in the box's PCI-order
  list, read at this load with
  `nvidia-smi --query-gpu=pci.bus_id,name,memory.total --format=csv,noheader` and put in
  bus order. That order is the one the SPU sees, under PAIR-1's
  `CUDA_DEVICE_ORDER=PCI_BUS_ID` mask. The cards are read at each load and never stored
  (the operator's rulings of 2026-11-14: the install records build facts only), so they
  are judged against what the declaration elected and nothing else. An ordinal past the
  list is a `FAULT`. No list, as on a box where nvidia-smi reaches no
  card, reads `absent`, and nvidia-smi's failure sentence is never taken for a card.
- **The live rows, the driver and its library.** The driver's version, read with
  `nvidia-smi --query-gpu=driver_version --format=csv,noheader`, and `libcuda` as the
  loader resolves it for the agent's SPU, by the file its name leads to and that file's
  sha256. Both are the box's, read at each load and never stored. Two driver versions on
  one box are a `FAULT`, and so is a `libcuda` the loader cannot find.
- **Rows 8 and 9, the placement and the offload**, for a GGUF container: PAIR-3's even
  split of the header's layer count over the declared devices, and every layer
  offloaded. A container without the GGUF magic is served by the native path, and both
  rows read `absent`, as they do where no container kind is known.
- **The restore rows.** That the declaration names no save point, and what the load
  restored, from the load event's `lineage`: a reload restores the manifest's latest save
  point, which `restore` sets (section 5). A declaration still carrying the retired
  `[restore]`, which admin refuses, is a `FAULT`.

- **The box side and the binding.** The box side is the stack record's `install-tuple`,
  written by each install. Its own sha256 is printed as the box's identity, the one value
  a report cites for it. The record is then bound to the box:
  - The declaration's sha256 against the load event's.
  - The load event's `stack` digests against the install tuple's members, by name, with
    a name only one side carries printed as not bound.
  - Each engine library in the load event's library path against the install tuple's
    digest, hashed on the spot.
  - Each CUDA runtime file the install recorded (`runtime.cudart`, `runtime.cublas`,
    `runtime.cublaslt`, `runtime.curand`) against the file the loader resolves for the
    agent's SPU now, by path and sha256. The loader is read as root, with the config
    root's `library-path` resolved once and none of the operator's loader variables,
    and only on an SPU and a library directory admin's rule holds closed. Where it
    cannot be read, each runtime file the install recorded is a `FAULT` naming why,
    never passed unbound. A file that changed, moved or no longer resolves is a
    `FAULT`: the box has drifted from its install. A box updated since its install
    rewrites its record with `update-stack.sh --install`, and a box installed from a
    carry set takes a newer set by the new set's own `deploy/decommission.sh` and a
    fresh `install-carry.sh` (`REDEPLOY.md` section 3a). An agent made with
    `create-agent.sh --spu`, or whose config root names a library path other than
    the stack record's, runs something the install did not read, so its runtime rows
    are absent and say which.

  A digest the install tuple reads `unknown` (the install could not resolve or hash that
  file) is printed as not bound, never as a `FAULT`. An install tuple of the earlier
  form, which carries `driver`, `gpus` and `gpu.<n>` lines and runtime paths with no
  digest, is read with those lines left unread: a `tuple form` row names it, no runtime
  file is bound, and `update-stack.sh --install` rewrites it.

A `FAULT` line unloads the run and fails the script, `--keep` included, like every other
failed check.

`deploy/verify-lifecycle.sh --agent <throwaway>`, run as the operator, verifies a whole
lifecycle end to end on a throwaway agent it creates: create with the box's accounts,
load, an unseeded turn through the gate as gate-con, save points, restore by name, a measurement
with the throwaway agent's rule moved to the operator's uid and back, in which a turn as
gate-con is refused and an ordinary turn as the operator is answered, force-unload, crash recovery, the refusal by name of a
root of an older layout, the agent's own uid refused at the weaver-admin service's
socket, and
take-down. It plans unless given `--apply`, and `--keep` stops it before the take-down
so the checks it cannot make are made against the loaded agent. **With `--apply` it stops
at the first load today**: it lays no loop, and a load with none refuses `ConfigInvalid`
naming `loop`.

**On a single-purpose appliance root runs it with `--root-operator`** (#576), from
root's own login, and passes the flag to `create-agent.sh`. Root steps run directly, the
looks as the agent's accounts go through `runuser`, and no sudo credential is asked for.
The weaver-admin rule's listing still goes through root's sudo (`sudo -l -U`), and
`verify-load.sh`'s reads as the agent's accounts go through `runuser`, as every root
drop does (#590). Root reaches every file and the gate's socket by capability, and admin
exempts uid 0 from the reach judgment, so the checks that capability voids are made
another way. The groups check finds root in none of the agent's groups. The measurement
moves the rule to uid 0, where root's ordinary turn is answered. The perturbation moves the
rule to the admin-con account's uid, which does not hold the gate group
`weaver-<name>-gate`, and validate refuses. The final `show` is asked as gate-con, a caller
that is not root. At step 0 the run says that `update-stack.sh`'s reads through the
operator's groups cannot refuse as root. Step 8's refusal reads the root's key and fires
as root too. At step 3 the run says that a cause of 0 no longer tells whether admin read
`SUDO_UID` or fell back to 0.

`load` never ends a run that stands: it answers `agent_running` and leaves the decision
to its caller, who reads `show` and issues `unload`.

**A turn through the gate runs as the box's gate-con account**, the one caller the rule
names, with the agent loaded:

```sh
sudo -n -u weaver-gatecon python3 -I - <name> "<text>" < deploy/turn.py
```

The script is read from standard input, so `weaver-gatecon` needs no passage to the
checkout. It reads the agent's root under `/etc/weaver/admin`, dials the gate's socket
`<coordination-root>/weaver.run/<name>/gate/gate.sock` by the gate group, and prints the
model's answer.

**Tell the model its tools, before the prompt is installed** (`weaver-admin-Spec`
section 3, the operator's ruling of 2026-12-25). An agent with no tool skips this. The
seated system prompt is the only place the model reads of its tools, and nothing puts
them there but you. `validate` prints their exact text, with this agent's own numbers,
as `tool_text`: one line of JSON for each tool. This adds it to the end of the draft
after a blank line, byte for byte:

```sh
N=<name>; ADMIN=$(realpath -e -- <prefix>/bin/weaver-admin)
T=$(cat /etc/weaver/admin/$N/territory)
sudo "$ADMIN" validate $N \
| python3 -c 'import json, sys; sys.stdout.write("\n\n" + json.load(sys.stdin)["tool_text"])' \
| sudo tee -a -- "$T/system-prompt.md" >/dev/null
```

Where `validate` refuses, or the agent elects no tool, the middle line stops with a
Python error and the draft is as it was. Then read the draft whole and edit it with
`sudoedit`: say above the text that these are the agent's tools. The text says what each
tool takes and does. It does not say how the model must write a call, and a model whose
own template puts its tools between marks needs those marks and that instruction around
the text, in your words.

**Do it again when the text changes**: after an edit to `[shell-con]`, `tool-answer-bytes`
or `turn-tool-seconds`, and after a new stack is installed. Remove the old lines from
the draft, run the three lines again, and install the prompt again, which replaces all
of state (below). Nothing compares the two for you. This prints `True` where the
installed prompt holds the text `validate` prints now:

```sh
python3 -c 'import json, sys; v, p = sys.argv[1:]; print(json.loads(v)["tool_text"] in p)' \
  "$(sudo "$ADMIN" validate $N)" "$(sudo "$ADMIN" read-prompt $N)"
```

All three tools take under 3 KB of the prompt's 32768 bytes. Where the install refuses
`prompt_refused` naming `frame`, the draft is too long as it counts bytes (below):
shorten your own words and leave the tools' lines whole.

**Install the prompt through admin, with the agent unloaded** (`weaver-admin-Spec` section
4, the operator's rulings of 2026-12-02 and 2026-12-11). `install-state` reads the prompt on standard input in
the operator contract's frame (a line naming its `length` and `sha256`, then the bytes),
stands one run under the `Seeding` binding with no gate, no SPU and no generation, enters
the prompt into the state member as one turnless `message.system`, and publishes the
save point that holds it. Admin-con reaches the same verb through the operator
contract's `install_prompt` (section 8.12); at the box it is a root line:

```sh
N=<name>; ADMIN=$(realpath -e -- <prefix>/bin/weaver-admin)
T=$(cat /etc/weaver/admin/$N/territory)
sudo "$ADMIN" unload $N   # where it is loaded
sudo cat -- "$T/system-prompt.md" \
| python3 -c 'import hashlib, sys; b = sys.stdin.buffer.read(); sys.stdout.buffer.write(("{\"length\":%d,\"sha256\":\"%s\"}\n" % (len(b), hashlib.sha256(b).hexdigest())).encode() + b)' \
| sudo "$ADMIN" install-state $N
```

`install-state` is `seed` renamed, and `seed` stays its alias: the same verb under
either word, whose records name the word typed. `seed`'s removal moves to a later
version of the service, not yet named.

It answers `{"kind":"prompt_seeded","sha256":...,"bytes":...,"save_point":...}`: the
prompt's digest and size and the save point now the manifest's latest. The prompt is at
most 32768 bytes counted as JSON escapes it (a quote, a backslash, a tab, a line feed or
a carriage return two bytes each, every other character its UTF-8 bytes), and holds no
control character but tab, line feed and carriage return
(`weaver-admin-operator-contract` section 8.12). A frame that does not judge, a text
that is not UTF-8 or holds another control character, a prompt past that bound, or a
declaration whose session name is so long that the enter carrying the prompt would pass
64 KiB refuses
`prompt_refused` naming the cause before any lock is taken;
an agent that stands refuses `agent_running`. Admin keeps the prompt's copy as
`<territory>/prompts/<sha256>`. The prompt is state from here: every later load asks the
member for it and seats what the member holds, and the draft on disk is only what the
next `install-state` would read. Installing again replaces the prompt.

**An install replaces all of state.** The `Seeding` run restores no save point, so the
next load holds that install's prompt and entries alone: whatever a loop wrote since the
last install is gone from the next load, though it stays in the trace. Install again
only to start the agent's state over.

**Installing named entries beside the prompt** (the operator's ruling of 2026-12-10,
`weaver-admin-Spec` section 4). The same root line takes the state form: the frame's line
adds `"form":"state"`, and its bytes are one JSON object, `{"prompt":"...","entries":
[{"key":"...","value":...},...]}`. Up to 32 entries, each a key of 1 to 255 bytes and a
JSON value under the loop's write grammar (no fraction or exponent, nesting at most 64
deep, not `null` as the whole value), at most 61440 bytes compact. No key twice, and the
frame at most 262144 bytes. The run writes each entry into state as a `state.write` after
the prompt, in the order given, and a loop's `read` of the key answers it at every later
load while that install's state is the one loaded, until the loop writes the key
itself: a restore of a save point from before the install loads that older state, and a
later install without the key removes it. From a file holding the object, framed as its bytes stand so
admin judges them unchanged (a parse here would drop a member named twice and hide it):

```sh
sudo cat -- "$T/state-draft.json" \
| python3 -c 'import hashlib, sys; b = sys.stdin.buffer.read(); sys.stdout.buffer.write(("{\"length\":%d,\"sha256\":\"%s\",\"form\":\"state\"}\n" % (len(b), hashlib.sha256(b).hexdigest())).encode() + b)' \
| sudo "$ADMIN" install-state $N
```

It answers `{"kind":"state_seeded",...}`, naming the prompt as `prompt_seeded` does, the
save point, and each entry's key with the sha256 and byte count of its value's compact
spelling. An entry out of those rules refuses `prompt_refused` naming `entries`, before
any lock. **An entry whose key names a table of the laid schema carries that table's
rows** (the operator's ruling of 2026-12-11): its value is an array of objects, one per
row, `[]` the table with no row, each object holding only the table's columns, every
required column and the key present and not `null`, each value of its column's type (an
`integer` within -2^63 to 2^63 - 1, a `boolean`, a `text` string, a `json` any value),
and no key value twice. Anything else under that key refuses `prompt_refused` naming
`entries`, before any lock: under template 1 an entry keyed `entries` is that table's
rows, not a value. An entry whose key names no table lands as before. `install-state`
refuses `config_invalid` naming `state-schema` until the agent's schema is laid.
Admin-con reaches it through the service's version 8, `install_state`, or its
alias `seed_state`, which version 6 added (`weaver-admin-operator-contract` sections 8.14
and 8.16).

**Lay the state schema through admin, with the agent unloaded** (`weaver-admin-Spec`
section 4, the operator's rulings of 2026-12-11). `lay-schema` reads a `schema.toml`
on standard input in the frame `{"length":N,"sha256":"<hex>","form":"schema",
"version":V,"origin":"<string>"}`, then the bytes, at most 65536, under the grammar of
`weaver-types-Spec` section 2.1. It writes `<territory>/schema.toml` once and never
replaces it, then appends `[state-schema]` naming its sha256, the version and the origin
to `agent.toml`, and answers `{"kind":"schema_laid",...,"again":false}`. Laying the same
bytes again answers `again` true and writes nothing. A file that does not judge refuses
`schema_refused` naming the cause, and a schema laid already with other bytes refuses
naming `laid`:

```sh
V=1; O=<where the schema came from>
sudo cat -- <schema.toml> \
| V=$V O=$O python3 -c 'import hashlib, json, os, sys; b = sys.stdin.buffer.read(); sys.stdout.buffer.write((json.dumps({"length": len(b), "sha256": hashlib.sha256(b).hexdigest(), "form": "schema", "version": int(os.environ["V"]), "origin": os.environ["O"]}, separators=(",", ":")) + "\n").encode() + b)' \
| sudo "$ADMIN" lay-schema $N
```

Admin-con reaches it through the service's version 8, `lay_schema`
(`weaver-admin-operator-contract` section 8.16).

**`create-agent.sh` has laid one already** (the operator's word of 2026-12-12): template
1, `deploy/schema-template-1.toml` at version 1 with origin `weaveragent-template-1`,
unless `--schema <file> --schema-version <n> --schema-origin <string>` named another.
Its plan line `schema` names the file, its sha256, the version and the origin, and its
run step `schema` says what was laid. `--no-schema`, alone, lays none, for an agent
whose schema Weaver Web lays through `lay_schema`. The line above is for an agent made
with `--no-schema`, one whose lay was refused at creation, or one made before the
schema.

Admin-con reaches the same line through the service's version 4
(`weaver-admin-operator-contract` section 8.12): `install_prompt` runs `seed`, and from
version 8 `install-state`, `prompt`
reads back the prompt the next load seats, `save_points` lists what a load can restore,
and `restore_named` names one. An agent made before version 4 has no `seed`,
`read-prompt` or `list-save-points` line in its sudo rule, and is recreated. One made
before version 8 has no `install-state` or `lay-schema` line, so on a connection of
version 8 its `install_prompt` answers `not_granted`, and it is recreated too. One made
before version 9 has no `release-turn`, `refuse-turn`, `install-tables` or
`set-conversation` line, so on a connection of version 9 a `held_turn`, an
`install_tables` or a `set_conversation` answers `not_granted`, and it is recreated too
(`weaver-admin-operator-contract` sections 8.17 to 8.19). One made before version 10
has no `remove-loop` line, so on a connection of version 10 a `remove_loop` answers
`not_granted`, and it is recreated too (section 8.9). One made before the
`keep-save-points` verb has no `keep-save-points` line, so that ask answers
`not_granted`, and it is recreated, or its rule takes the line by hand as
`REDEPLOY.md` shows for `replay`. `deploy/prompt-trial.py` drives the prompt's
four asks against the standing service as the connector's account; its header gives the
command line. Its `seated` door, which read the next load's `seated` from a trace file,
refuses as retired until Weaver Web exports a run record.

**The gate refuses every `system` line**, from every dialer, root's and the operator's
included: the line is answered `{"kind":"refused", ...}` naming the role, and the agent
stands. `deploy/turn.py` sends `{"text": ...}` alone, and its retired `--system` refuses
by name.

**Whether a turn carries a prompt of the loop's own is the loop's.** The prompt seated in
state reaches the loop as `seated` at the load, per ADP-4 and section 6 of
`docs/crates/weaver-coordinator/Loops/basic-inference-loop.md`. The loop library's
context-keeping loop yields to it: where a prompt is seated it pushes no `SYSTEM_PROMPT`
of its own and no continuity line, and only where nothing is seated does its own prompt
lead a run's first turn (`weaver-coordinator-loop-contract` section 8). In a seeded agent's
record the prompt appears as the turnless `message.system` of the `Seeding` run.

## 5. Serving, stopping, unloading, and the agent's sudo rule

```sh
sudo /opt/weaver/bin/weaver-admin load <name>         # answers {"kind":"state","state":"idle"}
sudo /opt/weaver/bin/weaver-admin show <name>         # the state and the run's constituent pids
sudo /opt/weaver/bin/weaver-admin save-point <name>   # a save point now, published at once
sudo /opt/weaver/bin/weaver-admin unload <name>       # answers {"kind":"state","state":"unloaded"}
printf '{"save_point":"%s"}\n' <save point name> \
  | sudo /opt/weaver/bin/weaver-admin restore <name>  # make the named save point the latest, which the next load restores
sudo /opt/weaver/bin/weaver-admin force-unload <name> # stop the work at once, still taking the leave's save point
```

**The save points and the manifest.** Every unload takes a save point at the leave and
`save-point` takes one on demand; admin publishes each into `<territory>/save-points/`
under a name computed from its own bytes, `<YYYYMMDDTHHMMSSZ>-<digest>.save-point`,
root:weaver-<name>-admin 0640, and names it on one line of `save-points.manifest` there,
root 0644: the ordinal, the digest, the position it covers, where the trace names it,
how it arrived, and `files`, the list of the agent's files, where it names one. You read
both through the access group and write neither. The next load restores the latest line
of the manifest, the highest ordinal; where its file is gone or does not digest to its
line, the load refuses rather than restore an older one, and `restore` names another. A
file the manifest does not name is not loadable. To start from another state, put the
file in the directory as root, root:weaver-<name>-admin 0640, its name the one its bytes
compute, since `restore` refuses any other owner, group or mode:

```sh
sudo install -o root -g weaver-<name>-admin -m 0640 <file> <territory>/save-points/<save point name>
```

Then hand its name to `restore` on standard input, as above, which judges it and makes
it the manifest's latest, then `load`. A save point the manifest already names is
restored the same way, without the install. The manifest is root's; the one way a file enters it is the `restore`
verb, and removing the manifest makes every published save point unloadable until a
restore names one again.

**A graceful unload removes the save points older than the newest ten**, one line of
`admin.log` for each. A marked one is never removed, and a load after which nothing was
done costs none of the ten. The agent's files as they stood at a removed one go too, at
the next load. `keep-save-points` reads one line on standard input: the number, 1 to
1000, or one mark to lay or lift, by the sha256 that `list-save-points` answers
(`weaver-admin-operator-contract` section 8.22):

```bash
printf '%s\n' '{"keep":20}' | sudo /opt/weaver/bin/weaver-admin keep-save-points <name>
printf '%s\n' '{"mark":{"save_point":"<sha256>","owner":"person"}}' | sudo /opt/weaver/bin/weaver-admin keep-save-points <name>
```

An agent made before this verb, with no number and no mark, loses the save points past
the newest ten at its first graceful unload under it. `update-stack.sh --install` ends in
such an unload, so where the agent holds ten or more it first sets the number one above
what the agent lists, at most 1000, and says so. So this update removes none. Set your
own number or marks after it. Where you lay the files another way, run
`keep-save-points` before the agent's next load.

**Going back to an earlier build of the stack.** The first line of a save point says
which version of the format it is, as `"weaver-save-point"`. An earlier build refuses to
load an agent whose latest save point is of a version it does not know. So after the
first save by a build that writes a new version, going back means going back to a save
point from before the update, and what the agent did since then is not in it. Unload the
agent, name that save point with `restore` while the new build still stands, then put the
earlier build back. `update-stack.sh` refuses, before it moves a file, to install a build
that does not read an agent's latest save point. Where its own verify fails, it names the
save point from before the update by itself. An agent that had none before starts empty
again: the script keeps a copy of the manifest beside it and empties the one that
stands, and it deletes nothing. A build from before 2026-12-30 has no such
look: it meets the save point at the load of its verify, and puts back what stood.
**The save point from before the update stays only while it is one of the newest ten**, so
mark it before the update where you may go back later.

**`restore` reads one line, `{"save_point":"<name>"}`**, the name the published file
carries or its digest, at most 255 bytes, within 30 seconds (`weaver-admin-Spec` section
2). Anything else, nothing included, refuses `restore_unnamed` before any lock is taken.
It refuses `agent_running` while the agent stands, recovers the room as a load does, and
answers `{"kind":"restore_named",...}` naming the save point. The declaration names no
save point: a `[restore]` table in it, from an earlier build, refuses every verb that
reads the declaration, `validate` and `load` among them, `config_invalid` naming
`restore` until it is removed with `sudoedit`.

**An unload that cannot take its save point does not complete**, where the unload
stayed graceful. It answers
`{"kind":"save_point_not_taken","missed":...}` naming the leg that missed. Before the
`published` leg the run stays loaded with its lock, its gate lowered, and nothing is lost:
retry `unload`, which goes straight to the save point, if the member is alive, or `force-unload` if it is dead, which attempts the save point as
any unload does and, where it cannot be taken, records that on the trace; the next load
then restores the latest published save point with the reset recorded. The loss is your recorded choice. Where
`missed` is `published`, the run has already ended and the save point waits in the
member's room: retry `unload`, which publishes it first, and read `admin.log` if it
refuses again. An unload that turned forced, by the one definition of `forced` in `weaver-admin-Spec`
section 3 (joined by a `force-unload`, past a declared `[lifecycle]` bound, or with the
gate or SPU dead), does not stop there: it comes down without the save point,
the marker stands `Forced`, and the next load restores the latest published save point
and records `ForcedUnload`.

Or `sudo "$PWD"/deploy/verify-load.sh <name> --keep` to load with the read-back and leave
it serving. No unit file is involved. The worker and the state member are processes
admin started, detached from the invoking terminal, holding the
run lock between them, and they live in the agent's cgroup, which admin makes beneath
the agent's own scope (`weaver-admin-Spec` section 6.1). So logging out, or the end of
whatever invoked the load, does not end the agent, and root stopping the scope
(`sudo systemctl stop weaver-<name>.scope`) does, an unclean stop whose next load resets
to the latest save point. **The run stands only as long as the weaver-admin service
does**, which holds its record: a stop or restart of the service fails the run's next
record and ends its service unclean, as an organ death does
(`weaver-admin-operator-contract` section 8.5.5). `unload` kills the agent's cgroup whole before it answers
`unloaded`, so no process of the run, a tool's command that left its session included,
outlives it. `unload` asks the agent to leave,
letting it finish the turn in flight and write a wind-down summary before its save
point, which has no time limit unless the declaration's `[lifecycle]` table sets a
`drain-bound` and a `wind-down-bound`; with both set it ends the run within their sum
plus the forced unload's bound, which `weaver-admin-Spec` section 3 states. `force-unload`
stops the work at once and still saves the state, ending the run within that bound; issued while an `unload` is
in progress it joins it, waiting out one already finishing, and
beside any other command it refuses, reading which command holds the agent from the
verb that command records in `admin.lock`, one command at a time being yours to keep. Either then publishes the leave's save point, which takes as long as copying it does. Admin's
own acts on this agent are in `<territory>/admin.log`, and the worker's output in
`worker.log` beside it, both root's and yours to read through the access group.

**The agent's sudo rule** is `/etc/sudoers.d/weaver-<name>`, which create-agent writes
for the box's weaver-admin account, which `weaver-admin-service` runs as:

```text
Defaults:weaver-admin !pam_session
weaver-admin ALL=(root) NOPASSWD: /opt/weaver/bin/weaver-admin show <name>, /opt/weaver/bin/weaver-admin validate <name>, /opt/weaver/bin/weaver-admin load <name>, /opt/weaver/bin/weaver-admin unload <name>, /opt/weaver/bin/weaver-admin stop <name>, /opt/weaver/bin/weaver-admin save-point <name>, /opt/weaver/bin/weaver-admin restore <name>, /opt/weaver/bin/weaver-admin force-unload <name>, /opt/weaver/bin/weaver-admin read-loop <name>, /opt/weaver/bin/weaver-admin install-loop <name>, /opt/weaver/bin/weaver-admin gate-request <name>, /opt/weaver/bin/weaver-admin gate-adopt <name>, /opt/weaver/bin/weaver-admin seed <name>, /opt/weaver/bin/weaver-admin read-prompt <name>, /opt/weaver/bin/weaver-admin list-save-points <name>, /opt/weaver/bin/weaver-admin check-model <name>, /opt/weaver/bin/weaver-admin lay-schema <name>, /opt/weaver/bin/weaver-admin install-state <name>, /opt/weaver/bin/weaver-admin release-turn <name>, /opt/weaver/bin/weaver-admin refuse-turn <name>, /opt/weaver/bin/weaver-admin install-tables <name>, /opt/weaver/bin/weaver-admin set-conversation <name>, /opt/weaver/bin/weaver-admin remove-loop <name>, /opt/weaver/bin/weaver-admin replay <name>, /opt/weaver/bin/weaver-admin keep-save-points <name>
```

That is the operator role's twenty-five lines, `seed` staying as `install-state`'s
alias, whose removal moves to a later version of the service, not yet named. The
observer role's rule grants `show`, `read-loop`, `read-prompt` and `list-save-points`
alone, and never `seed`, `install-state`, `lay-schema`, `check-model`, `release-turn`,
`refuse-turn`, `install-tables`, `set-conversation`, `remove-loop`, `replay` or
`keep-save-points`. Each grant is one
fixed command line, so the service can pass no argument of its own, and it runs them
with `sudo -n`.
**The `load` line stands as an operator's load does**: admin's start step moves it out
of the service's unit into the agent's own scope (`weaver-admin-Spec` section 6.1). The
service's restart still ends every loaded agent's run, since the service holds each
run's record (`weaver-admin-operator-contract` section 3). So `create-agent.sh` holds
every agent's rule as `.weaver-<agent>.updating`, a name sudo never reads, from before it
asks that no agent is loaded until the restarted service has settled, and no load
through a connector begins in between. A load from a root shell is not held. The other
lines start no process.
`!pam_session` keeps sudo from opening a session for these lines. Since #166 a session
could not break the agent's lifetime, the start step leaving any containment, and it
stays because none is needed and the rule does not change. `sudo -n -l -U
weaver-admin` prints what every agent's rule grants it. One account holds every agent's
rule, by design (`weaver-admin-Spec` section 2). An agent laid by an earlier
`create-agent.sh` has no gate group and is made again (section 7). The two connectors,
gate-con and admin-con, are this repository's own (`crates/weaver-connectors`). The
stack's install builds and lays the programs and their units (`deploy/connectors.sh`),
and `create-agent.sh` puts gate-con in each agent's gate group. Admin-con reaches an agent through
`weaver-admin-service`'s socket alone, and the weaver-admin account holds the rule.

Two declarations naming one device serve one loaded agent at a time: the SPU refuses a
conflicted device and never evicts.

## 6. Record

In the run log, per agent: the declaration's sha256 (the load event carries it), the
artifact's sha256, the session, the store election, the load event's run reference,
and anything that refused and what was done about it. The next box hits the refusal
first.

## 7. Taking an agent down

**An agent whose account `weaver-<agent>-runner` stands** was made before the runner
became shell-con. Take it down by this section as it stands at the commit the agent was
made from, with that commit's scripts. `update-stack.sh` refuses while the account
stands.

`deploy/decommission.sh` takes every agent off a box, archiving first, and refuses while
`show` reports any of them running. `tools/take-down/take-down.sh` takes one agent off and
leaves the stack: it plans by default, acts with `--apply`, and does not stop the agent's
two connectors, which the line below does first. To take one agent down by hand, remove
the pieces of section 0 in reverse. Unload it, and check `show` reads unloaded with no
constituent.
Remove its sudo rule `/etc/sudoers.d/weaver-<name>` first, so the service can run
nothing more on it, then disable and stop its two connectors
(`sudo systemctl disable --now weaver-web-admin-con@<name>.service weaver-web-gate-con@<name>.path weaver-web-gate-con@<name>.service`),
so the config's going starts nothing, then its root `/etc/weaver/admin/<name>/`, which ends its admission,
then its own folder `/etc/weaver/<name>/` with any loop folder in it (archive a loop you
mean to keep) and gate-con's part (by hand, its key and config are removed, never
kept: an agent made again under the name enrolls anew by `gate-request`; `decommission.sh`
archives `/etc/weaver` but leaves out every connector's private key, naming each in the
archive's `LEFT-OUT`, removes them with `/etc/weaver` at the purge, and disables and stops
every agent's gate-con and admin-con instances), which `create-agent.sh` refuses while it
stands, and its run and runtime
directories, `<coordination-root>/weaver.run/<name>/` and
`<coordination-root>/weaver-<name>/`, the second holding the gate's and the harness's
sockets, which `decommission.sh` purges beside the first (both on tmpfs, so a reboot
also clears them). Archive the territory and remove it: it holds the declaration, the
prompt draft, the two logs and the published save points beside the state room, the
one record on the machine of what was done to the agent (the trace is Weaver Web's),
and create-agent refuses a
territory that stands, so the archive comes first. Remove the agent's `/tmp` entries
too, while its accounts still resolve, the paths going before the accounts as in the
purge's order (`deploy/REDEPLOY.md` section 2): once they are gone, an entry's owner
reads only as a number. They are the entries directly under `/tmp` named `weaver-*` or
`torchinductor_weaver-*` and owned by one of the agent's accounts, never chosen by name
alone, since `/tmp` is anyone's to write and another agent's name can begin with this
one's. **The box's three accounts stay**: they serve every other agent, and removing the
agent's groups below takes them out of the agent's groups. So do the weaver-admin
service's units, `weaver-admin.socket` and `weaver-admin.service`, which name two of
those accounts and serve every agent. `decommission.sh` disables, stops and removes
them with the whole stack (`REDEPLOY.md` section 2). `weaver-<name>-admincon` is
listed for an agent an earlier `create-agent.sh` laid with one, and the relay's account
`weaver-<name>-relay` and the trace group `weaver-<name>-trace` for an agent laid before
the trace streamed to Weaver Web:

```sh
for u in weaver-<name> weaver-<name>-state weaver-<name>-shellcon weaver-<name>-relay weaver-<name>-admincon; do
  getent passwd "$u" >/dev/null || continue
  sudo find /tmp -mindepth 1 -maxdepth 1 \( -name 'weaver-*' -o -name 'torchinductor_weaver-*' \) \
    -user "$u" -exec rm -rf -- {} +
done
```

Where `create-agent.sh` capped the home, remove its limit first, while the account
stands (#585). The cap is the script's only where the agent's folder carries the
account's uid as its project: `sudo lsattr -pd <agent-directory>/<name>` prints it, and
`id -u weaver-<name>` prints the uid. Then
`sudo setquota -P <uid> 0 0 0 0 <mount point>` sets its limits to none. Where the
folder carries project 0, the script set no cap, and a limit on that number is
another's. Never take the project from `lsattr` on the home, which the agent can
change.
Then `userdel -r` the agent's account, which removes its home in the agent's folder, and
`userdel` the member's and, where they stand, shell-con's, the relay's and the
per-agent connector's,
then delete the groups, which `userdel` leaves while a member remains and which a later
`useradd --user-group` of the same name would refuse on. **Last, remove the agent's
folder** `<agent-directory>/<name>/` (#578), which the territory's removal and
`userdel -r` have emptied, and which `create-agent.sh` refuses while it stands.

The groups, once the accounts are gone:

```sh
for g in weaver-<name> weaver-<name>-state weaver-<name>-shellcon weaver-<name>-trace weaver-<name>-admin weaver-<name>-gate weaver-<name>-admincon; do
  getent group "$g" >/dev/null && sudo groupdel "$g"
done
```

**Where `decommission.sh` refuses over a folder's mount or mark** (`findmnt`, `lsattr`),
it has archived and removed nothing, since a purge that took the folder and the account
would leave the limit with nothing to name it. Read the mark by hand as above, and rerun
once it reads. Or, where it carries the account's uid, set the limit to none by hand as
above, clear the mark with `sudo chattr -p 0 <agent-directory>/<name>`, and rerun.

**Where `decommission.sh` refuses over a target that holds a base** (#606), it has
archived and removed nothing. The plan's `REFUSED` lines name each target and what it
holds: an agent's folder, a root's own territory, a home, a weaver entry in `/tmp` or
`/etc/weaver` that is or holds a base, another agent's folder or another root's
territory. The archive skips such a path, so a purge would remove the accounts and leave
what they own with no archive copy. The layout comes from a hand edit: the stack
record's `agent-directory` moved into an agent's folder, its territory or its home, with
or without an agent made there since, or a root's `territory` key naming a path in
another root's territory. Unpick it by hand: take down by this section any agent made
inside another, set `/etc/weaver/stack/agent-directory` back to the base the agents were
made in (`sudoedit`), put back any `territory` key that was moved, and rerun.
`create-agent.sh` refuses a base inside an agent whose root stands under the admin base
it reads, so it does not make the nested layout while the outer agent stands.

**Where a rerun of the purge refuses over a home quota's limit**, the project's number names an account the purge did not judge, or `repquota`
shows the project with a limit while no account the purge judged holds the number, or
the quotas cannot be read. The limit may be another's: a later agent given the same uid,
or a project set by hand. `sudo repquota -P -n -v <mount point>` shows the project, and
`getent passwd <uid>` its account. Where it is the agent's own, set it to none by hand
as above and rerun. Where it is another's, leave it standing, and finish or abandon the
purge by `REDEPLOY.md` section 2.

**An agent of an older layout or an older declaration form is not migrated.** Admin and
`update-stack.sh` refuse it by name, and it is recreated with `create-agent.sh` after
its take-down by this section; nothing migrates it (the operator's ruling of 2026-10-08
on #1).
