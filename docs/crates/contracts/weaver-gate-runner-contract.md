# weaver-gate / weaver-runner - contract

**Status:** DRAFT, in act `act/runner` (the brief of 2026-12-19). The runner's account,
`weaver-<agent>-runner`, is a seventh account for each agent, on the operator's ruling
of 2026-12-19: `create-agent.sh` makes it, admin stands the runner under it as it
stands the state member, and it is in no other account's group and has no sudo.

**Date filed:** 2026-12-19
**Document ID:** `weaver-gate-runner-contract`
**Parent:** `weaver-gate-PRD` section 2, the agent-opened seam
**Editorial:** Per the Working Rules.

---

## 0. What this document is

The agreement over the seam between the gate and the runner: what crosses it, what
each crossing means, what each party may rely on, how it fails, and what the runner is
allowed to reach.

**This is the gate's agent-opened seam, and the runner is its first registered tool.**
`weaver-gate-PRD` section 2 gives the gate two outward seams. On the world-opened seam
the world opens every exchange (`weaver-gate-world-contract`). On this one the agent
opens every exchange and a registered tool answers. The seam is single-initiator: the
gate opens, the runner answers, and the runner never opens an exchange.

**The runner is external** (the operator's ruling of 2026-10-15, #172). The gate is the
agent's boundary, and the runner is on its far side. It runs under its own account,
which the operator provisions, so the gate forks no process for it (`weaver-gate-PRD`
sections 7 and 10: a registered service's process is the operator's to provision). The
shell the gate forks per call (`weaver-gate-Spec` section 8) is not changed by this
document.

**The two parties:**

| Party | Runs as | Does |
| --- | --- | --- |
| `weaver-gate` | the agent's uid, `weaver-<agent>` | dials the runner for each request the harness hands it, judges the runner's uid, and carries the answer back on the execution exchange (`weaver-harness-gate-contract` section 2) |
| `weaver-runner` | its own uid, `weaver-<agent>-runner` (the operator's ruling of 2026-12-19) | binds the socket, admits the gate's uid alone, runs each request inside its layers, and answers it |

**What crosses:** two requests, `run_python` and `write_file`, their answers, and the
gate's cancel. Nothing else. A new request arrives only by an amendment of this
contract. A request to read a file is not here, and comes as its own amendment.

## 1. The channel

**A Unix stream socket that the runner binds and the gate dials** (the planning seat's
answer of 2026-12-19). The socket is `runner.sock` in `runner/` in the agent's run
directory, `<coordination-root>/weaver.run/<agent>/runner/` (`weaver-admin-Spec`
section 6). Admin's start step lays `runner/` before it stands the runner, owned by the
runner's account and grouped to the agent's own group, mode `2750`, so the socket the
runner binds there takes the agent's group. The runner binds the socket mode `0660`.
Only the runner's uid and the agent's group reach the socket file. No other account can
connect.

**Each side judges the other by `SO_PEERCRED`, before it reads or writes a byte:**

- The runner admits a peer whose uid is the agent's, `weaver-<agent>`. It closes every
  other connection with nothing sent.
- The gate requires the peer's uid to be the runner's, which the raise's grant names
  (section 9). A socket answered by any other uid is a runner the gate does not trust:
  the gate closes it and answers the call `errored` `runner_untrusted`, with nothing
  sent.

**One connection for each request.** The gate connects, sends one request line, may
send one cancel line, and reads one answer line. The runner closes the connection after
the answer. A connection carries no second request. A connect on a Unix socket costs
microseconds, and a connection for each request means no exchange can stand on a
connection after its answer.

**The framing is newline-delimited JSON**, one object a line, UTF-8, with no line past
the request bound of section 4. A file's bytes travel in the line as base64.

**The runner serves one request at a time.** A connection that arrives while a request
runs is answered `refused` `busy` before its line is read, and closed. The gate's
executions are serial (`weaver-harness-gate-contract` section 2), so `busy` means a
second dialer, a stale connection or a fault.

## 2. The requests

Each request carries an `id`, 16 lowercase hexadecimal characters, which the gate makes
for the call. The answer repeats it. The `id` joins the gate's record of the call to the
runner's answer, and the runner gives it no other meaning.

### 2.1 `run_python`

```json
{"run_python":{"id":"0123456789abcdef","code":"print(1 + 1)\n","timeout_ms":30000}}
```

- **`code`** is the program, a JSON string of at most the code bound (section 4). The
  runner writes it to a file in the private `/tmp`, and runs the pinned interpreter on
  that file with `-I`, its working folder the agent's folder (section 6). `-I` reads no
  `PYTHON*` variable and no user site, and keeps the interpreter's own site-packages, so
  the pinned libraries import.
- **`timeout_ms`** is the caller's clock, an integer from 1 to the declared maximum
  (section 4). It is the one kill clock: at it the request is killed (section 3).
- The program reads standard input from `/dev/null`.

### 2.2 `write_file`

```json
{"write_file":{"id":"0123456789abcdef","path":"src/solution.py","base64":"cHJpbnQoMSkK"}}
```

- **`path`** is relative to the agent's folder: one to 16 components, each 1 to 255
  bytes of `A` to `Z`, `a` to `z`, `0` to `9`, `.`, `_` and `-`, and neither `.` nor
  `..`, joined by `/`, at most 1024 bytes in all. A path out of this grammar is refused
  `path_refused`, and nothing is written.
- **`base64`** is the file's bytes, standard base64 with padding. Its decoded length is
  at most the file bound (section 4).
- **The write replaces the file whole, or leaves it as it stood.** The runner makes any
  missing parent folder, writes the bytes to a temporary name in the same folder, syncs
  it, and renames it over the path. It opens every component beneath the folder's
  descriptor and follows no link, so a link the agent's own code made cannot carry a
  write outside the folder. A path where a folder stands, or whose parent is a file, is
  refused `path_refused`.
- The new file's mode is `0644`. A file the agent's code made keeps the mode it set.

## 3. The answers

**Every request gets exactly one answer, of one of four kinds**, as the shell's
executions do (`weaver-gate-Spec` section 8), so the record reads every tool one way.
The speaker of each kind is its meaning:

| Kind | Speaker | Means |
| --- | --- | --- |
| `result` | the program, or the write | it ran to its end, and the account is its own |
| `refused` | the runner | nothing ran and nothing was written |
| `errored` | the runner's machinery | nothing ran, because a step before the program failed |
| `killed` | the clock, the cancel or the unload | the program was ended before its own end |

**`result`, for `run_python`:**

```json
{"result":{"id":"0123456789abcdef","exit":0,"stdout":"2\n","stderr":"","stdout_dropped":0,"stderr_dropped":0,"wall_ms":41}}
```

`exit` is the exit status. A program ended by a signal of its own (not the runner's
kill) carries `signal` in place of `exit`. A nonzero exit or a signal is a result: the
program's own answer.

**`result`, for `write_file`:**

```json
{"result":{"id":"0123456789abcdef","path":"src/solution.py","bytes":8,"sha256":"<64 hex>"}}
```

**`refused`:** `{"refused":{"id":"...","word":"<word>","detail":"<text>"}}`. The words:

| Word | When |
| --- | --- |
| `request_malformed` | the line does not parse, names no request or two, lacks a member, carries a member not named here, or names an `id` out of its shape. Where the `id` cannot be read the answer carries `id` `null` |
| `request_late` | no complete line within 10 seconds of the connect |
| `request_too_large` | the line passes the request bound before its newline |
| `timeout_refused` | `timeout_ms` is not an integer from 1 to the declared maximum |
| `code_too_large` | `code` passes the code bound |
| `path_refused` | the path is out of its grammar, or a folder or a file stands where the write needs the other |
| `file_too_large` | the decoded bytes pass the file bound |
| `folder_full` | the folder's quota refuses the write (section 6) |
| `busy` | a request already runs (section 1) |
| `stopping` | the runner is stopping |

**`errored`:** `{"errored":{"id":"...","detail":"<text>"}}`. The runner's machinery
failed before the program ran: the request's cgroup could not be made, a layer could
not be applied, or the interpreter could not be started. Nothing ran.

**`killed`:** `{"killed":{"id":"...","by":"clock"|"cancel"|"unload","stdout":"...","stderr":"...","stdout_dropped":0,"stderr_dropped":0,"wall_ms":30004}}`.
What the program wrote before the kill rides with it, bounded as a result's is, and it
is never a result. `by` names the end: the caller's clock, the gate's cancel, or the
unload's interrupt (section 5).

**Both pipes are drained while the program runs**, each kept up to the capture bound
(section 4). The rest is read and discarded, and its byte count is the `_dropped`
member. A pipe left unread would fill and block the program, and turn a program that
writes much into a false kill.

**Every end kills the request's cgroup whole before the answer is sent**: the program's
own exit, the clock, the cancel and the unload alike. The runner writes `cgroup.kill` of
the request's cgroup and waits for it to empty, within 5 seconds. A program's children
and their children are in the cgroup and end with it, a new session or a double fork
included.

**The runner never answers a request it cannot contain.** Where the write of
`cgroup.kill` fails, or the cgroup is not empty within its bound, the runner exits with
the request unanswered. The gate meets the end of the connection and answers the call as
section 7 says.

## 4. The bounds

**Each bound is declared**, with a default here, and the operator may set it in the
agent's declaration within the range given. The declaration's table and its keys are
`weaver-types-Spec` section 2's, in R2. The defaults let the agent run the benchmark it
is measured on: the baseline's HumanEval+ runs under a 4 GiB address-space cap, and its
BigCodeBench under 30 GiB, with 1024 processes and 240 seconds a task.

| Bound | Default | Range | Holds | Instrument |
| --- | --- | --- | --- | --- |
| Request line | 16 MiB | fixed | one line, its newline excluded | the runner's read |
| Code | 1 MiB | 1 KiB to 8 MiB | `code`'s UTF-8 bytes | the runner's judgment |
| File | 8 MiB | 1 KiB to 12 MiB | `write_file`'s decoded bytes; the request bound holds the base64 | the runner's judgment |
| Clock | 240 s maximum | 1 s to 3600 s | `timeout_ms`'s largest value | the runner's kill of the request's cgroup |
| Address space | 4 GiB | 256 MiB to 64 GiB | each process of a request, soft and hard alike | `RLIMIT_AS` |
| Processes | 1024 | 16 to 4096 | every process of the runner's uid at once | `RLIMIT_NPROC`, soft and hard alike |
| Open files | 1024 | 64 to 65536 | each process's descriptors | `RLIMIT_NOFILE` |
| A file's size | 1 GiB | 1 MiB to 16 GiB | any one file a request writes | `RLIMIT_FSIZE` |
| Core files | none | fixed | no core of a request's memory | `RLIMIT_CORE` 0 |
| Private `/tmp` | 1 GiB | 64 MiB to 32 GiB | the tmpfs's pages | the tmpfs's `size=` |
| Private `/dev/shm` | 1 GiB | 64 MiB to 32 GiB | the tmpfs's pages | the tmpfs's `size=` |
| The folder | 4 GiB, 100000 files | 64 MiB to 1 TiB | the folder's bytes and files | the filesystem's project quota (section 6) |
| Capture | 1 MiB each | 64 KiB to 16 MiB | stdout and stderr each, in the answer | the runner's drain |

**`RLIMIT_NPROC` bounds the request here, as it cannot bound the shell.** It counts
every process of a uid. The shell runs as the agent's uid, beside the worker's organs,
so the gate's Spec does not use it. The runner's uid runs the runner and one request, so
the count is the request's, plus the runner's own threads. The kernel counts every
thread as a process here, so a request of many threads meets the bound sooner than its
process count says.

**What `RLIMIT_AS` does not cover.** It is the one memory bound in this act, and it is
weaker than it reads:

- **It counts address space reserved, not memory used.** A thread reserves its stack,
  and the C library reserves an arena of 64 MiB for a thread that allocates. Sixteen
  idle threads of the interpreter need 1039 MiB of address space and touch little of
  it (measured on 2026-12-19). A numerical library that starts a thread for each
  processor can meet the cap with little memory in use. The baseline's caps of 4 GiB and
  30 GiB carry the same effect, so the comparison meets it on both sides.
- **Below its floor a process can hang rather than fail.** With 4 and with 16 threads
  standing, every cap just under the floor left the interpreter hung for 10 seconds and
  more, not ended. **The runner's clock is the end of a hung request**: it kills the
  request's cgroup at the caller's timeout whatever the program is doing.
- **It is for each process, not for the request.** 1024 processes at 4 GiB each are 4
  TiB of address space. The process bound limits the count, and nothing in this act
  limits the sum.
- **It does not count the pages of a tmpfs** (the private `/tmp` and `/dev/shm`, which
  their `size=` bounds instead), the page cache of the folder's files, or the kernel's
  own memory.
- A cgroup `memory.max` would bound all of these together. It needs a memory controller
  delegated to the runner's cgroups, which this act does not elect (the planning seat's
  answer of 2026-12-19). It is the open question of section 10.

## 5. Ordering, the cancel and the unload

**On one connection, in this order:** the gate's request line, then at most one cancel
line from the gate, then the runner's one answer line, then the runner's close.

- **The cancel** is `{"cancel":{"id":"...","by":"cancel"|"unload"}}`. It brings the clock
  forward: the runner kills the request's cgroup at once, as at the clock, and answers
  `killed` with the `by` the cancel named. `unload` is the unload's interrupt
  (`weaver-gate-Spec` section 8, `ToolInterrupt`), so the record reads the call as never
  finished and re-runnable at the reload.
- **A cancel that crosses the answer is dropped.** The first end wins: an answer the
  runner sent before the cancel reached it stands, and the call is recorded with that
  answer. A cancel for a `write_file` is dropped too: a write is short and is not
  interrupted part way.
- **The gate's end of the connection before the answer is a cancel `by` `cancel`.** The
  runner kills the request's cgroup and has no one to answer. A dialer that disappears
  leaves no program running.
- **The runner waits for the request line for 10 seconds** from the connect, then
  answers `request_late`.
- **The gate waits for the answer** for the caller's timeout and 10 seconds more, the
  kill and the drain included. Past that the gate closes the connection and answers the
  call as section 7 says.

## 6. The runner's folder

**The folder is the one place the runner writes.** It is
`<agent-directory>/<agent>/weaver-<agent>/runner/`: inside the agent's territory, beside
the state member's room `state/` and never beneath it, owned by `weaver-<agent>-runner`,
mode `0700`, with no access entry. Admin's inventory judges it on its descriptor, opened
without following a link. A folder out of that shape refuses the load
`BoundaryUnverified`, naming the folder.

**Its passage is the runner's mount namespace, not the territory's groups.** The
territory is `root:weaver-<agent>-state 0710`: it gives passage to the state group
alone. The runner is in no group of the territory, so it cannot reach the folder by its
path. A descriptor handed to it would not serve either: code that names an absolute
path, as `tempfile`, `pathlib` and test runners do, would meet the territory's search
bit. Admin's start step therefore binds the folder at a fixed path in the runner's own
mount namespace before it drops to the runner's uid (section 8). Inside that namespace
the folder is `/work`.

**What the runner reaches of the agent's machine, and what it does not:**

| Place | The runner's reach | Why |
| --- | --- | --- |
| `/work`, its folder | read and write, never execute | the bind is `noexec`, and Landlock grants every right but execute beneath it |
| its private `/tmp` and `/dev/shm` | read and write, never execute | tmpfs mounts of its own namespace, `noexec` |
| the pinned interpreter's tree | read, and execute on the interpreter's one file and the ELF loader | Landlock |
| the state member's room `state/` | none | the room is `0700` the member's; the runner is in no group of the territory; Landlock grants nothing there |
| the trace | none | since act S the trace exists only in the weaver-admin service, whose socket admits root and the admin connector; the runner's uid is neither, and Landlock refuses the connect (section 8) |
| the agent's home, the territory's other files, the declaration | none | modes and groups, and Landlock |
| the network | none | the seccomp filter refuses every socket family but `AF_UNIX`, and Landlock handles TCP with no port granted |

**The folder is kept across requests.** A file one request writes, the next reads.
Whether the folder is kept across loads or emptied at each load is open (section 10).

**The folder's quota** is a project quota, set by `create-agent.sh` on the folder as it
sets one on the agent's home (`--home-quota`, #585). The runner's seccomp filter refuses
every file attribute change, as the shell's does (`weaver-gate-Spec` section 8.1), so
the runner cannot move its writes out of the project. Where the folder's filesystem
offers no project quota, the folder is bounded by `RLIMIT_FSIZE` for each file and by
nothing in sum, and `create-agent.sh` says so as it lays the folder.

## 7. Failure

| What fails | The gate's answer to the call | The runner's state |
| --- | --- | --- |
| No socket stands, or the connect is refused | `errored` `runner_unreachable`; nothing ran | not standing; nothing to clean |
| The peer is not the runner's uid | `errored` `runner_untrusted`; nothing sent | the gate trusts nothing it said |
| The runner answers `refused` or `errored` | that answer, carried | standing |
| The runner closes the connection with no answer | `killed` `by` `fault`; never re-run automatically | the runner could not contain the request, or died; its processes are in the runner's cgroup |
| No answer within the caller's timeout and 10 s | the gate closes the connection, which the runner reads as a cancel; the call is `killed` `by` `fault` | the runner kills the request on the close |
| A line that does not parse, or out of the contract's shape | `errored` `runner_malformed` | the gate closes the connection |

**A runner that dies leaves no program behind it for long.** The request's processes
are in the runner's cgroup, and each request's leader carries a parent-death signal of
`SIGKILL`. Admin's unload kills the runner's cgroup whole. A runner that died is not
restarted within the load: the gate answers every later call `runner_unreachable`, and
the next load stands a runner again.

**The runner never answers what it cannot contain** (section 3), and the gate never
answers a call as a result unless the runner said `result`.

## 8. The runner's account and layers

**The runner is secured like any untrusted user on a controlled machine**, as the shell
is (`weaver-gate-Spec` section 8.1, the operator's rulings of 2026-10-15 on #29): every
primitive an unprivileged process can apply to itself, the mount namespace admin's start
step gives it, and no system-wide policy. **The layers are the wall, not a list of
programs.** The shell's wall holds its compiled applet set. Python with `os` and
`ctypes` reaches anything a native program can, so a program list would hold nothing. A
native program the agent's code writes and runs through the ELF loader stays inside
every layer below: measured on 2026-12-19, it was refused a socket, refused
`/etc/passwd`, and refused a write outside the folder.

**Admin's start step, as root, before it drops to the runner's uid:**

1. Puts the runner in its own cgroup, delegated to its uid, with a `request/` cgroup
   beneath it for the running request (`weaver-admin-Spec` section 6.1, in R2).
2. Unshares a mount namespace for the runner, with propagation private.
3. Binds the folder at `/work`, `noexec,nosuid,nodev`.
4. Mounts a private tmpfs on `/tmp` and on `/dev/shm`, each `noexec,nosuid,nodev`,
   mode `1777`, with its declared size.
5. Drops to `weaver-<agent>-runner`: its own uid, its own group, no supplementary
   group, no capability.

**The runner, for each request, in the request's child before the exec:**

| Layer | Primitive | What it holds | Evidence |
| --- | --- | --- | --- |
| identity | the runner's own uid, in no other account's group, with no sudo (the operator's ruling of 2026-12-19) | what the account may touch at all | the account's provisioning by `create-agent.sh` (R2) |
| privilege | `PR_SET_NO_NEW_PRIVS` | no setuid or file capability raises the program; both filters below need it | the kernel refuses each filter without it |
| containment | the request's cgroup | every process of the request ends at the request's end | the runner's kill at every end (section 3) |
| the wall | Landlock, ABI 6 or later, handling every filesystem right the kernel offers: every right but execute beneath `/work`, `/tmp` and `/dev/shm`; read on the interpreter's tree; execute and read on the interpreter's one file and the ELF loader alone; read on each shared library of the interpreter's closure, file by file, never a library root; read and write on `/dev/null`, read on `/dev/urandom`; where the kernel offers `RESOLVE_UNIX` (ABI 9), connect to a pathname socket granted beneath `/work` and `/tmp` alone; TCP bind and connect handled with no port granted; signal and abstract-socket scoping | which files the request reads and writes, which programs start, which sockets it can reach by path, which processes it signals | measured with the machine's interpreter on 2026-12-19: start with execute on two files, a library left out failing its import, writes and reads outside refused. `RESOLVE_UNIX`'s grant is to be measured in R3 |
| sockets | a seccomp filter: the architecture word checked, every x32 call refused, `io_uring_setup` refused, and `socket` and `socketpair` refused for every family but `AF_UNIX`; every refusal answers `EACCES` | no network socket exists at all. `AF_UNIX` stays because the interpreter's event loop makes its wake pipe with `socketpair`, a duplex `multiprocessing.Pipe` is a socket pair, and `multiprocessing`'s manager listens on a pathname socket in `TMPDIR` | measured on 2026-12-19: with every family refused, `asyncio.run`, `Pipe()`, `Pool` and the manager failed; with `AF_UNIX` let through they ran, and `AF_INET` was still refused |
| file attributes | the same filter: `file_setattr` refused, and `ioctl` refused for `FS_IOC_FSSETXATTR`, `FS_IOC_SETFLAGS` and `FS_IOC32_SETFLAGS` | the request cannot move its files out of the folder's project quota | as the shell's (`weaver-gate-Spec` section 8.1) |
| resources | the rlimits of section 4, soft and hard alike | runaway processes, descriptors, file sizes and address space; no core | section 4 |
| environment | `HOME=/work`, `TMPDIR=/tmp`, `PATH` the interpreter's `bin/`, `LANG=C.UTF-8`, and no other variable | nothing: a convenience, not a control. `TMPDIR` keeps temporaries in the private `/tmp` | measured: without it `tempfile` finds no usable folder |

**Every layer fails closed.** Where the kernel's Landlock ABI is below 6, or a layer, a
mount or the cgroup cannot be set, the request is answered `errored` with nothing run.
Where any step of admin's list above fails, the runner is not stood and the load rolls
back naming the step.

**`multiprocessing` needs `/dev/shm`.** Its semaphores are POSIX semaphores, files in
`/dev/shm`. A `Pool` and a `ProcessPoolExecutor` failed with `/dev/shm` not granted and
ran with it (measured on 2026-12-19). The shared `/dev/shm` is every account's, so the
runner gets a private one and is granted nothing on the machine's.

## 9. The interpreter

**One pinned interpreter, at a root-owned path the stack's scripts lay**, as the shell's
busybox is. It matches the baseline's evaluation environment, so that the agent's score
compares with the baseline's (the planning seat's answer of 2026-12-19):

- CPython 3.10.22;
- BigCodeBench's evaluation pins at bigcode-project/bigcodebench 09dd993f, and
  setuptools 79.0.1, the one difference the baseline records;
- installed through the baseline's committed lock, the five packages with no CPython
  3.10 wheel built locally;
- 2.8 GB installed, 42,865 files (from the baseline's record).

The raise's grant names the interpreter's path and the runner's uid, and the gate
judges the runner's peer against that uid (section 1). The grant's shape is
`weaver-types-Spec`'s, in R2.

**What the comparison must name, where the runner differs from BigCodeBench's own
image:** that image takes a floating `python:3.10-slim`, installs numpy 1.24.3 and
pyarrow 14.0.1 before the pins and `datasets==2.17.0` after them, and adds system
packages (`g++`, `python3-tk`, `r-base`, `libgdal-dev`, `python3-matplotlib`). The
runner matches the baseline's lock, not that image.

## 10. Open questions

- **A memory controller.** A cgroup `memory.max` and `pids.max` on the runner's
  cgroups would bound a request's sum, which `RLIMIT_AS` and `RLIMIT_NPROC` do not
  (section 4). Electing it means enabling the controllers on a delegated subtree, which
  meets the shell's own `pids` question (`weaver-gate-Spec` section 8.1).
- **The folder across loads.** Kept until the operator clears it, or emptied at each
  load.
- **Pathname sockets under `RESOLVE_UNIX`.** Below ABI 9 nothing bounds the request's
  connect to a pathname socket its uid can open, so the runner's uid, its groups and the
  sockets' own modes are the only bound. Whether the runner refuses to stand below ABI
  9, as the shell refuses below 6, is to be ruled.

## 11. State table

**The runner's states, for one connection:**

| State | Means |
| --- | --- |
| R0 | listening; no request runs |
| R1 | a connection admitted; reading its request line, at most 10 s |
| R2 | a `run_python` running in the request's cgroup; draining both pipes |
| R3 | ending: the request's cgroup killed and emptying, at most 5 s |
| R4 | the answer sent; closing |

**The events, and who may cause each:**

| From | Event | Cause | To |
| --- | --- | --- | --- |
| R0 | connect, peer the agent's uid | gate | R1 |
| R0 | connect, any other peer | anyone | R0, closed with nothing sent |
| R1, R2, R3 | connect | anyone | `busy` to the new connection; the state does not change |
| R1 | a request line refused (section 3) | gate | R4, `refused` |
| R1 | no line in 10 s | gate | R4, `request_late` |
| R1 | a `write_file` within its bounds | gate | the write, then R4 with its `result`, or `refused` `folder_full` or `path_refused` |
| R1 | a `run_python` within its bounds | gate | R2, or R4 `errored` where a layer fails |
| R2 | the program exits | the program | R3, then R4 `result` |
| R2 | the clock | the runner | R3, then R4 `killed` `clock` |
| R2 | a cancel line | gate | R3, then R4 `killed` with its `by` |
| R2 | the gate's end of the connection | gate | R3, then R0 with no answer |
| R3 | the cgroup does not empty in 5 s, or its kill cannot be written | the kernel | the runner exits, the request unanswered |
| R4 | a cancel line | gate | dropped |
| R4 | the close | runner | R0 |
| any | `SIGTERM` | admin's unload | a running request killed `by` `unload`; R0 refuses with `stopping`; the runner exits |

**The invariants:**

- **I1.** At most one request runs at a time.
- **I2.** No answer leaves the runner while a process of the request stands: every
  answer of a `run_python` follows its cgroup's emptying.
- **I3.** A `refused` or an `errored` answer means nothing ran and nothing was written.
- **I4.** The runner writes nowhere but `/work`, `/tmp` and `/dev/shm`.
- **I5.** A `killed` answer never carries a result, and a `result` never follows a kill.
- **I6.** The runner opens no exchange and sends nothing before a request line, except
  `busy` and nothing at all to a peer it does not admit.

## 12. Prohibitions

- The runner opens no network socket and listens on no socket but `runner.sock`.
- The runner reads no part of the agent's territory but its folder, and no file of the
  state member's, the trace's or admin's.
- The gate passes `code` and `path` uninterpreted. It neither rewrites the program nor
  maps a path, and a path the gate cannot carry is refused by the runner, never by a
  nearest match.
- No request runs outside the layers of section 8, and no layer is skipped because a
  kernel lacks it.

## 13. Vocabulary

| Term | Meaning here |
| --- | --- |
| the runner | `weaver-runner`, the process under `weaver-<agent>-runner` that answers this seam |
| a request | one `run_python` or one `write_file`, on one connection |
| the folder | the runner's folder in the territory, `/work` in its namespace |
| the request's cgroup | `request/` beneath the runner's own cgroup, where a `run_python` runs |
| the clock | the caller's `timeout_ms`, the one kill clock |
| the pinned interpreter | the interpreter of section 9, at its root-owned path |

## 14. What this document changes elsewhere

Each is a child of this act (R2), after this contract is graded:

- `weaver-harness-gate-contract` section 2: the agent-opened seam is addressed, and the
  execution exchange resolves `run_python` and `write_file` beside `sh`.
- `weaver-gate-PRD` section 2: which end binds the agent-opened seam is closed, the
  runner binding.
- `weaver-gate-Spec` section 8: the dial, the peer's uid, the answers carried, the
  failure answers of section 7.
- `weaver-types-Spec` section 2: `tool-set` names `run_python` and `write_file`, and the
  bounds of section 4 are the declaration's keys.
- `weaver-admin-Spec` sections 4, 6 and 9: the account, the runner stood at load in its
  cgroup and mount namespace, the folder and its inventory, `runner/` in the run
  directory, and the unload's kill of the runner's cgroup.
- The runner's own PRD and Spec, under `docs/crates/weaver-runner/`.
- `create-agent.sh` and `HowToDeployANewAgent.md`, in the code act that lays the
  account and the folder.
