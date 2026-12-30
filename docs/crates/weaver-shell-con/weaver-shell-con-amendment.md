# The runner becomes shell-con: amendment

**Status:** DRAFT. **Specified, not yet built:** every clause below. SHC-1, the names,
SHC-2, the call that goes through as it came, SHC-3, a config, but for what section 3
keeps for `bash`, SHC-4, the folder in memory, and SHC-5, the save and the return, are
built, and their clauses stand in the documents they belong to.

**Version:** 0.1 **Date filed:** 2026-12-30 **Document ID:**
`weaver-shell-con-amendment` **Parent:** `weaver-shell-con-PRD` **Seam:**
`weaver-gate-shell-con-contract` **Editorial:** Per the Working Rules.

## 0. Authority and scope

**SHC-0.** The operator approved the design on 2026-12-29: the runner becomes shell-con,
and bash and Python are configs of it. On the same day the operator approved that the
shell is limited by what its account may touch, that the model's name for it is `bash`,
and that after a crash the agent's memory and its files go back together, to the last
turn that both have safely on the drive. The planning seat accepted the parts and their
order on 2026-12-30.

**What shell-con is:** the program through which the model works on the machine and its
files. It is a program of the agent's own, on a Unix socket behind the gate. It opens no
network, holds no key and shares no code with gate-con or admin-con. No person types
into it. A session that stays open between two calls is not in this design.

**This amendment names what changes, and nothing else changes.** A fact of
`weaver-gate-shell-con-contract`, "the contract" below, holds as it stands unless a clause
here replaces it. Each part's code act carries its clauses into the documents of the
table, so that a document in main always says what main's code does. When the last part
is in, this file goes.

**What the building changed.** The plan put the store at `/run/store` in shell-con's
namespace. **The store has no path there, and gets none**: a program runs as shell-con's
account, Landlock judges no `chmod`, and so a program that could name the store could
close it for every later load. Admin hands it over as descriptor 3
(`weaver-shell-con-Spec` section 5).

| Clause | Part | What | Destination |
| --- | --- | --- | --- |
| SHC-3 | 8 | What is left: what `bash` adds | the contract 8 |
| SHC-6 | 6 | The list of changed files, `tool.files` | `weaver-trace-Spec` 3; the contract 3, 5; `weaver-coordinator-gate-contract` 2; `weaver-link-Spec` |
| SHC-7 | 7 | The limit on all memory | `weaver-admin-Spec` 6.1; the contract 4, 10; `weaver-types-Spec` 2, 4.2 |
| SHC-8 | 8 | bash | the contract 2, 8; `weaver-types-Spec` 2, 2.2; `weaver-admin-Spec` 4, 9; the build scripts |
| SHC-9 | 9 | The shell leaves the gate | `weaver-gate-PRD` 2, 7, 10; `weaver-gate-Spec` 2, 8, 8.1; `weaver-coordinator-Spec` 2.2; `weaver-admin-Spec` 6.1, 12; `weaver-internal-Spec` 2 |
| SHC-10 | 10 | The files are written behind | `weaver-state-Spec` 3.1; `weaver-coordinator-state-contract` 2; the contract |
| SHC-11 | 11 | The folders the operator lists | `weaver-types-Spec` 2; `weaver-admin-Spec` 4, 6; the contract 6, 8 |

Parts 2 to 7 are one stack. Parts 8 and 9 are the second, with a live trial between
them. **Part 10 follows part 9 at once, before part 11, and no agent that a person
relies on elects these tools before part 10 is in** (the planning seat's word of
2026-12-30). Until then a crash takes such an agent back to its last save point
(`weaver-shell-con-Spec` section 12.6).

## 3. A config

**SHC-3.** A config is in the crate (`weaver-gate-shell-con-contract` section 8,
`weaver-types-Spec` section 2). What is left of this clause is what `bash` adds, built
with SHC-8.

| A config says | `bash` (SHC-8) |
| --- | --- |
| The files it may start | bash and busybox |
| What it may read beside the work places | the folder of command names |
| How the arguments become a command | `--noprofile --norc -c <command>` |
| Its variables | the contract's four, with its own `PATH` |
| Its limits | `[shell-con.bash]`, with the keys, ranges and defaults of `[shell-con.python]` |

- **bash cannot start Python, and Python cannot start bash**: a request's domain grants
  what its one config needs. They share the folder.
- `[shell-con]` also takes `memory-bytes` (SHC-7).

## 6. The list of changed files

**SHC-6.** After each call that ran, shell-con says which files changed. The list goes
on the trace alone. The model gets a number.

    model -> coordinator loop -> gate -> shell-con -> bash | Python | write_file
                    ^                        |
                    |<------- answer --------|   to the model and the trace
                    |<---- list of files ----|   to the trace alone

**When it is made:** after the kill and the emptying (the contract, section 3), so
nothing runs that could change a file meanwhile. After a program shell-con reads every
file again and compares with the picture it holds from the call before. After a
`write_file` it looks at the one path and the folders made for it, since nothing else
ran. On 2026-12-29 reading and taking the SHA of 100,000 files took 1.0 s for files of 4
KB and 3.0 s for 4 GiB in all.

**How it crosses.** On shell-con's seam it is one line before the answer line. The gate
hands it on, as text it does not read, as a message of the open execution (`continue`),
and then the answer, which closes. The coordinator loop writes it to the trace as
`tool.files`, before `tool.call.completed` and with the same `exchange`, and gives it to
no model.

```json
{"files":{"id":"0123456789abcdef","count":2,"digest":"<64 hex>","files":[
 {"path":"a.py","kind":"file","what":"changed","bytes":210,"before":"<64 hex>","after":"<64 hex>"},
 {"path":"out","kind":"folder","what":"made","bytes":null,"before":null,"after":null}],
 "left_out":0,"unread":0}}
```

| Member | Says |
| --- | --- |
| `count` | how many entries changed |
| `digest` | the SHA-256 over all of them, each as one line of `what`, `kind`, `bytes`, `before`, `after` and `path`, tab-separated, sorted by path. It covers those left out |
| `files` | the entries, in the order of their paths, as many as fit |
| `left_out` | how many do not fit |
| `unread` | how many files the time did not reach |

- `kind` is `file`, `folder`, `link` or `other`. `what` is `made`, `changed` or
  `removed`. `before` and `after` are a file's SHA, or that of a link's target, and
  `null` elsewhere. A path is spelled as in `weaver-shell-con-Spec` section 11.
- **A change is a change of content, of kind, of mode or of a link's target.** Where the
  mode alone changed, `before` and `after` are equal. A new time alone is no change. A
  rename is one `removed` and one `made`.
- **The line is at most 60,000 bytes as the message carries it**, about 250 entries.
- **Every `result` and every `killed` has its line, at `count` 0 too.** A `refused` and
  an `errored` have none, since nothing ran. A `shell_con_lost` has none, and a reader
  then knows that nothing is known.
- **The answer gains `files_changed`**, the count, and `files_unread` where it is not 0.
  Both are inside the answer's room.
- **What it cannot show:** a file made and removed inside one call, and what lay in
  `/tmp`.

**Its time is 10 seconds of its own**, beside the 15 for the kill and the emptying.
Where they run out, the files not yet read keep their old picture and are counted in
`unread`, so a change among them shows in a later call's list. **The call's deadline is
then the clock and 40 seconds and not 30**: shell-con answers by 25 past the clock, the
gate waits until 30 past it, and its kill at a loss takes at most 10 more. At the
defaults the tools of a turn take at most 220 seconds in the worst case, of the 240 that
the consumer waits (`weaver-coordinator-gate-contract` section 2).

**The kind's place.** `tool.files` is on the channel `tool`, of the origin `tool`. No
election carries it to state before SHC-10. It joins the link's list of kinds in the
same part, so a server built before it refuses a line of that kind until it is built
anew.

## 7. The limit on all memory

**SHC-7.** It comes before any agent has bash.

- **`memory-bytes`** in `[shell-con]`: 8 GiB by default, 1 GiB to 128 GiB. The parse
  refuses one that is below the sum of `folder-bytes`, `tmp-bytes`, `shm-bytes` and 1
  GiB, since the pages of the three count and stay counted after the program has ended
  (measured on 2026-12-29).
- **Two limits.** `shell-con/` gets `memory.max` at the number. `request/` gets 256 MiB
  less, and `memory.oom.group`, so that the program is ended whole and shell-con is not.
  Both get `memory.swap.max` 0.
- **A program that passes it is answered `killed` `by` `memory`**, with what it wrote
  until then. shell-con reads the count of kills in `request/memory.events` before and
  after. `KillCause` and the record's `by` gain the word.
- **Admin steps aside first.** The kernel enables a controller for the children of a
  cgroup only where that cgroup holds no process, and admin's start step stands in the
  agent's scope. So it moves into a leaf of its own, `start/`, and then enables `memory`
  on the scope, on the agent's cgroup and on `shell-con/`. The rest of
  `weaver-admin-Spec` section 6.1 stands. The leaf is removed as the start step exits
  the scope, or by the run end.
- **A machine whose scope offers no `memory` refuses the load** of an agent that elects
  a tool of shell-con's, `BoundaryUnverified`, naming it.
- `address-space-bytes` stays, for the comparison with the baseline (the contract,
  section 9).
- **Not in it:** whether all agents and the model together fit the machine. That is
  issue #998.

**To measure first, before the code:** that PID1's scope offers the controller to a
child root makes, with the layout above.

## 8. bash

**SHC-8.** The model's name for the tool is `bash`.

**The limit is what the account may touch** (the operator's approval of 2026-12-29,
which replaces the ruling of 2026-10-16 that the commands be for reading alone). The
account has its home folder, its `/tmp`, and the folders the operator lists (SHC-11).
Inside them it has the normal commands of a shell. Account rights and Landlock hold it
from the first day, and SELinux adds to them.

**Two files, and no loader.** bash 5.3 is built static, from GNU's source, pinned by its
SHA-256 as busybox's source is, with no job control and no network redirections. busybox
stands beside it for the commands and is no shell any more: `ash` leaves its
configuration. A static file needs no ELF loader, so a call of bash may start exactly
these two files, and the way around the list through the loader stays closed
(`weaver-gate-Spec` section 8.1, M8). bash 5.3 built static at the first try and ran
arrays, `[[ ]]` and here-documents (measured on 2026-12-29).

**To try first, before the code:** bash under Landlock with busybox beside it.

**The commands** are busybox's configuration, which stays the one source of the list. To
the fourteen of today it adds, with the names that bash holds itself left to bash:
`awk`, `basename`, `chmod`, `cmp`, `comm`, `cp`, `diff`, `dirname`, `du`, `env`,
`expand`, `expr`, `find`, `fold`, `gunzip`, `gzip`, `ln`, `mkdir`, `mv`, `nl`, `od`,
`paste`, `patch`, `readlink`, `realpath`, `rm`, `rmdir`, `sed`, `seq`, `sha256sum`,
`sleep`, `split`, `stat`, `tac`, `tar`, `tee`, `timeout`, `touch`, `unexpand`, `unzip`,
`xargs` and `xxd`. No command in it opens a network, mounts, or changes an account, and
no other interpreter but `awk` and `sed` is in it.

- **Admin lays the folder of names**, `/run/bin` in shell-con's namespace: one link for
  each command to busybox, and `bash` and `sh` to bash, so `bash script.sh` runs. It is
  `PATH`, and it is no wall.
- **A script does not start by its own name.** The folder is `noexec`, so a call says
  `bash script.sh`.
- **`system()` in `awk` and what else asks for `/bin/sh` fails**, since that path is not
  there.
- **`<(...)`** needs `/proc`, which is not there. bash is built to use named pipes in
  `/tmp` instead (`bash_cv_dev_fd=absent`). Where the trial shows that this does not
  hold, the tool's text says that `<(...)` does not work.
- **Its filter refuses every socket**, as the shell's does today. Its other layers are
  the contract's section 8.3.
- **Its clock is the declared maximum**, as `run_python`'s is, within what is left of
  the turn's time. The shell in the gate has 30 seconds.
- **Its answer is `run_python`'s**, member for member.
- **The keys of the root** are `bash-binary` and `busybox-binary`, each a fixed path
  under the stack's prefix, judged as `shell-binary` is today. Both files' SHA-256 are
  on the `load` event.
- **The grant gains `bash: Option<BashIdentity>`**, the two files' SHA-256, the
  record's and not the gate's.
- **bash is under the GPL's third version and busybox under its second.** An image that
  carries them carries their licences and says where their source is.

**`sh` and `bash` do not stand together.** Until SHC-9 lands, `sh` still names the shell
in the gate, and a `tool-set` that elects both refuses.

## 9. The shell leaves the gate

**SHC-9.** After a live trial of SHC-8, and not before it.

**No program runs under the agent's own account any more.** That is the reason for the
part. The shell in the gate runs beside the worker's organs, under the account that owns
the agent's sockets.

This replaces the ruling of 2026-08-18 on the tool boundary where it says that the shell
is the gate's own verb. What it says of the inward callables stands. The gate holds no
tool. It passes calls to shell-con.

| It goes | Where it is today |
| --- | --- |
| The gate's `tools` that start and confine a program, about 1,300 lines, and their tests | `weaver-gate-Spec` sections 8 and 8.1 |
| `tools/` in the agent's cgroup, the gate's descriptor 4, and the worker's kill of it | `weaver-admin-Spec` section 6.1, `weaver-coordinator-Spec` section 2.2 |
| `ShellGrant`, and `sh` in `tool-set`, which then refuses by name and says `bash` | `weaver-types-Spec` section 2 |
| `commands/` in the run directory, `shell-binary` | `weaver-admin-Spec` sections 6 and 9 |
| `.tmp` in the agent's home | `weaver-gate-Spec` section 8.1 |
| The rule that lets the gate start `weaver_shell_t` | `weaver-admin-Spec` section 12.3 |

**What must not be lost with it:** each measurement M1 to M14 of `weaver-gate-Spec`
section 8.1 is moved to shell-con's tests or named in the pull request with the reason
it no longer applies. The gate still ends a lost shell-con whole, through its handle on
that cgroup.

## 10. The files are written behind

**SHC-10.** The drive follows the folder as it follows the state (`weaver-state-Spec`
section 3.1), so a crash loses little. It needs SHC-6, and one change to `schema.toml`,
which goes into the one change that is made before the release.

- **The writer** is one thread in shell-con. After a call's list is made it copies each
  changed file into the store, under its SHA, syncs, and then writes one line for the
  call into the file `calls`, synced: the run, the call's `id`, and the path and SHA of
  each change since the line before. Nothing waits for it. It holds names and no
  contents, since the contents lie in the folder.
- **`calls` names the list it follows**, and a save begins it anew.
- **A file that changes again before it was copied** gives another SHA. That copy is
  thrown away and the call gets no line. The next call that is whole carries its
  changes.
- **So a line is a point the folder can go back to**, and between two points there is
  none.
- **What runs is not written.** The list is made when a program has ended, so a call
  that still runs has nothing on the drive, however long it takes.
- **A drive that is full or gone stops the writer for that run**, and it says so. The
  agent goes on, and the unload's save refuses.

**State holds one row for each file**: path, size, SHA, the turn that last changed it,
and `waiting` or `saved`. State lands the rows from `tool.files` on the tee, so a replay
makes the same rows. Its account opens no file of the store. The line of a call's list
carries `saved_through`, the `id` of the last point, and with it the rows turn to
`saved`. The table's words come to the planning seat before any code.

**A load after a crash:**

1. shell-con reads `calls` at its start, drops a torn last line, and writes its points
   on its `ready` line, the newest 64.
2. Admin hands them to the worker, and the worker to the state member with `changes`.
3. The state member lands its changes file up to **the last finished turn T for which
   the last call that changed a file, in T or before it, is one of the points**, or that
   has no such call since the save point. It answers with that call.
4. The raise's `files` names the list and that call, and shell-con lays the list and
   then the lines up to the call.
5. `calls` is cut there, and the run goes on adding to it.

| State | The drive and the folder |
| --- | --- |
| B0, level | the last call has its line |
| B1, behind | calls wait for the writer |
| B2, stopped | the writer has stopped for this run. The points before stand |
| B3, left | the run ended without a save. `calls` stands for the next load |

| From | Event | To |
| --- | --- | --- |
| B0, B1 | a call that changed a file ends | B1 |
| B1 | the writer has written the last call's line | B0 |
| B1 | the drive is full or gone | B2 |
| B0, B1, B2 | a save is in place | B0, on a new `calls` |
| any | a crash, or a forced unload with no save point | B3 |
| B3 | a load of the save point it follows | B0, laid and cut at T |
| B3 | a load of another save point | B0, on a new `calls`. The old one is removed at the next save |

**The invariants:** no row says `waiting` after a load, and none names a content that
the store does not hold. State and files are of one turn. No call waits for the drive.

**The price:** one large file can hold several turns back. 4 GiB took 13 seconds to
write on 2026-12-29. A crash within them loses the turns since that call, though state
had them. The trace keeps them.

**`tool.files` then crosses the tee under every election**, its envelope, `count` and
`saved_through` at least, as `turn.closed` does.

**To measure first:** the copy of 100 changed files while the next program runs, and how
far behind a slow drive falls.

## 11. The folders the operator lists

**SHC-11.** The declaration may list folders of the machine for the model:

```toml
[[shell-con.places]]
name = "project"
path = "/srv/project"
access = "read"   # or "write"
```

- **A program sees each at `/run/places/<name>`.** `name` is 1 to 32 of `a` to `z`, `0`
  to `9` and `-`. At most 16 are listed.
- **Admin judges each at every load** and refuses a link, a network file system, the
  system's own folders, any agent's folder, the stack, `/etc/weaver`, the models, and
  every folder that holds one of these or lies in one.
- **Admin changes no rights.** Where the shell-con account cannot open the folder, the
  load refuses and says which right is missing, as a command the operator can run.
- **The mount is `noexec,nosuid,nodev`, and read-only for `read`.** The request's domain
  grants the same.
- **`show` names them, and so do the `load` event and the tools' text.** `write_file`
  writes in the home folder alone.
- **Three things differ from the home folder.** A listed folder is on the drive while
  the agent runs. It is neither saved nor brought back. And others may change it
  meanwhile: `tool.files` names its changes in a list of their own, `places`, as changed
  during the call and not as changed by the program. It judges them by size, times and
  inode, which show every change on a drive's file system (measured on btrfs on
  2026-12-29), and gives no SHA.

**Open:** the SELinux label of a listed folder. Its files keep the label they have, and
the domain is permissive until the act that enforces it, which must answer this.

## 12. Tests

Each is watched to fail when the property is removed (`weaver-agent-PRD` section 11).

| Clause | The test |
| --- | --- |
| SHC-3 | An agent with `bash` alone starts with no Python tree. Python cannot start bash, nor bash Python |
| SHC-6 | A file changed through a memory map, with its time set back, is listed. 1,000 changes give `left_out` and the digest of all. The line stands before the answer's, with its `exchange` |
| SHC-7 | A program that takes more than the limit is `killed` `by` `memory`, and shell-con serves the next call |
| SHC-8 | M1 to M14's questions put to bash. The commands compiled in are the list. No `ash` |
| SHC-9 | No process under the agent's account is a program that a call started |
| SHC-10 | A kill at each step of the writer, then a load: state and files are of one turn |
| SHC-11 | Each refusal. A write into a `read` folder fails |

**Live, on the test machine:** the mounts, the memory limit under root's scope, a save
on ext4 and XFS, bash's trial, and the same kill as in the trial of 2026-12-30.
