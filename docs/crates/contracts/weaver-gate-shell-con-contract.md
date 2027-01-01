# weaver-gate / weaver-shell-con - contract

**Status:** MERGED. In `main` and the source of truth. shell-con's account,
`weaver-<agent>-shellcon`, is a seventh account for each agent, on the operator's ruling
of 2026-12-19: `create-agent.sh` makes it, admin stands shell-con under it as it
stands the state member, and it is in no other account's group and has no sudo.

**Date filed:** 2026-12-19
**Document ID:** `weaver-gate-shell-con-contract`
**Parent:** `weaver-gate-PRD` section 2, the agent-opened seam
**Editorial:** Per the Working Rules.
**Landing PR:** #858

---

## 0. What this document is

The agreement over the seam between the gate and shell-con: what crosses it, what
each crossing means, what each party may rely on, how it fails, and what shell-con is
allowed to reach.

**This is the gate's agent-opened seam, and shell-con is its first registered tool.**
`weaver-gate-PRD` section 2 gives the gate two outward seams. On the world-opened seam
the world opens every exchange (`weaver-gate-world-contract`). On this one the agent
opens every exchange and a registered tool answers. The seam is single-initiator: the
gate opens, shell-con answers, and shell-con never opens an exchange.

**shell-con is external** (the operator's ruling of 2026-10-15, #172). The gate is the
agent's boundary, and shell-con is on its far side. It runs under its own account,
which `create-agent.sh` provisions and admin's start step stands, so the gate forks no
process for it. This is the registered-service arm of the tool-uid cell
(`weaver-gate-PRD` sections 7 and 10), whose process this act moves from the operator's
hand to admin's start step (section 14). The shell the gate forks for each call
(`weaver-gate-Spec` section 8) is not changed by this document.

**The two parties:**

| Party | Runs as | Does |
| --- | --- | --- |
| `weaver-gate` | the agent's uid, `weaver-<agent>` | dials shell-con for each request the coordinator loop hands it, judges shell-con's uid, carries the answer back on the execution exchange (`weaver-coordinator-gate-contract` section 2), and ends a lost runner whole (section 7) |
| `weaver-shell-con` | its own uid, `weaver-<agent>-shellcon` (the operator's ruling of 2026-12-19) | binds the socket, admits the gate's uid alone, runs each request inside its layers, and answers it |

**What crosses:** three requests and their answers, and the gate's cancel. Nothing else.
`call` is one call of a tool, `run_python`, `write_file` or `bash` (section 2.4), and a
line of the files it changed may come before its answer (section 3). `lay` and `save`
are the two of the agent's files at the raise and at a save point (section 2.3). A new
tool
arrives only by an amendment of this contract. A request to read a file is not here, and
comes as its own amendment.

**Specified, not yet built:** bash and Python become configs of shell-con, on the
operator's approval of 2026-12-29. `weaver-shell-con-amendment` names each clause here
that changes, and which part changes it.

## 1. The channel

**A Unix stream socket that shell-con binds and the gate dials** (the planning seat's
answer of 2026-12-19). The socket is `shell-con.sock` in `shell-con/` in the agent's run
directory, `<coordination-root>/weaver.run/<agent>/shell-con/` (`weaver-admin-Spec`
section 6). In shell-con's own mount namespace the same folder is `/run/serve`
(section 8).

- **Admin's start step lays `shell-con/` empty at every start**, removing whatever a
  previous run left in it, so no stale socket stands. It is owned by shell-con's
  account and grouped to the agent's own group, mode `2750`, so the socket shell-con
  binds there takes the agent's group.
- shell-con binds the socket mode `0660`. Only shell-con's uid and the agent's group
  reach the socket file, and only root and shell-con's uid can make an entry in
  `shell-con/`.

**Each side judges the other by `SO_PEERCRED`, before it reads or writes a byte:**

- shell-con admits a peer whose uid is the agent's, `weaver-<agent>`. It closes every
  other connection with nothing sent.
- The gate requires the peer's uid to be shell-con's, which the raise's grant names
  (section 9). A socket answered by any other uid is a shell-con the gate does not
  trust: the gate closes it and answers the call `errored` `shell_con_untrusted`, with
  nothing sent.

**How shell-con proves itself to the dialer**, the demand of `weaver-gate-PRD`
section 2. A dialer's `SO_PEERCRED` reports the credentials captured when the socket
was put to `listen`, not those of the process that accepted. Three facts together make
the gate's check mean that the peer is shell-con:

1. The shell-con calls `listen` only after admin's start step has dropped it to its own
   uid, so the captured uid is shell-con's.
2. Only root and shell-con's uid can make or remove an entry in `shell-con/`, and admin
   lays `shell-con/` empty at every start.
3. A request's code runs under shell-con's uid too, so the uid alone does not tell
   shell-con from its request. Landlock grants a request nothing beneath `/run/serve`,
   so it can neither remove `shell-con.sock` nor bind a socket of its own there (section
   8).

**One connection for each request.** The gate connects, sends one request line, may
send one cancel line after a `call`, and reads one answer line. shell-con closes the
connection after
the answer. A connection carries no second request. A connect on a Unix socket costs
microseconds, and a connection for each request means no exchange can stand on a
connection after its answer.

**The framing is newline-delimited JSON**, one object a line, UTF-8. A request line is
bounded by the request bound of section 4, and the gate's read of an answer line by the
answer bound.

**shell-con serves one request at a time.** An admitted connection that arrives while a
request's line is awaited or its program runs is answered `refused` `busy` before its
line is read, and closed. One that arrives during a `write_file`, a `lay` or a `save`
waits and is served after it, since shell-con carries those out itself. A peer that is
not admitted gets nothing, `busy` included. The gate's executions are serial
(`weaver-coordinator-gate-contract` section 2), so `busy` means a second dialer of the
agent's uid, a stale connection or a fault.

## 2. The request

**A tool's request is `call`, and it carries the model's call as it came** (`lay` and
`save` are section 2.3's):

```json
{"call":{"id":"0123456789abcdef","tool":"run_python","arguments":"{\"code\":\"print(2)\\n\"}","timeout_ms":30000}}
```

- **`id`** is 16 lowercase hexadecimal characters, which the gate makes for the call.
  The answer repeats it. It joins the gate's record of the call to shell-con's answer,
  and shell-con gives it no other meaning.
- **`tool`** is the name the model called. The gate refuses a name the grant leaves out
  and reads no more of it. A name that shell-con was not started with (section 8) is
  refused `tool_unknown`.
- **`arguments`** is the string of the model's call, byte for byte as the coordinator
  loop handed it to the gate, once the line's string is read back. The gate parses none
  of it. shell-con parses it: one JSON object of the tool's own members (sections 2.1
  and 2.2), each a string, each required, no other named and none named twice.
  Arguments that are not that are refused `arguments_refused`.
- **`timeout_ms`** is the caller's clock, an integer from 1 to the declared maximum
  (section 4). Every call has a clock (`weaver-coordinator-gate-contract` section 2),
  and it is the one kill clock of the request. **The caller is the coordinator loop, and
  it states each tool's own clock** by the interim rule of that section (the operator's
  approval of 2026-12-24): the declared maximum for `run_python`, which the raise's
  grant carries to the coordinator loop as `clock_max_seconds` (`weaver-types-Spec`
  section 2), and 30 s for `write_file`, or the declared maximum where that is lower.

**A call reaches the gate as one message of at most 65,536 bytes, so code or content
past about 60 KB is refused before the gate sees it**, by the coordinator loop, and less
where it holds many quotes, backslashes or line ends (`weaver-coordinator-gate-contract`
section 2). That is the one bound on either, and the tools' text states it
(`weaver-types-Spec` section 2.2).

### 2.1 `run_python`

`arguments` is `{"code": "<program>"}`.

- **`code`** is the program. Its UTF-8 bytes are written as they are.
- **shell-con writes it to a file it names itself**, `/tmp/.weaver-request.py` in the
  private `/tmp`, opened `O_CREAT|O_EXCL|O_NOFOLLOW`. The private `/tmp` is emptied
  after every request (section 3), so the name is free at every request, and a name that
  stands refuses the request `errored` `start_failed`.
- shell-con runs the pinned interpreter on that file with `-I`, its working folder the
  agent's folder (section 6). `-I` reads no `PYTHON*` variable and no user site, and
  keeps the interpreter's own site-packages, so the pinned libraries import.
- At the clock the request is killed (section 3).
- The program reads standard input from `/dev/null`.

### 2.2 `write_file`

`arguments` is `{"path": "<relative path>", "content": "<text>"}`.

- **`path`** is relative to the agent's folder: one to 16 components, each 1 to 255
  bytes of `A` to `Z`, `a` to `z`, `0` to `9`, `.`, `_` and `-`, and neither `.` nor
  `..`, joined by `/`, at most 1024 bytes in all. A path out of this grammar is refused
  `path_refused`, and nothing is written.
- **`content`** is text, and its UTF-8 bytes are the file's.
- **The write replaces the file whole, or leaves it as it stood.** shell-con makes any
  missing parent folder, writes the bytes to a temporary name in the same folder, sets
  its mode to `0644`, syncs it, and renames it over the path. A path where a folder
  stands, or whose parent is a file, is refused `path_refused`.
- **It follows no link.** shell-con opens every component beneath the folder's
  descriptor with `RESOLVE_BENEATH|RESOLVE_NO_SYMLINKS|RESOLVE_NO_MAGICLINKS`, so a
  link the agent's own code made cannot carry a write outside the folder.
- **The written file's mode is always `0644`.** The rename puts a new file in the old
  one's place, so a mode the agent's code set on the old file is not kept.
- **At the clock before the rename,** shell-con removes the temporary and answers
  `killed` `clock`, and the path stands as it was. A write that reached its rename is
  answered with its `result`. A write is not cancelled part way (section 5).

### 2.3 `lay` and `save`

**Two requests beside `call`, neither the model's** (`weaver-shell-con-Spec` section
12.1). The gate sends them on the coordinator loop's word
(`weaver-coordinator-gate-contract` section 2), and neither is cancelled:

```json
{"lay":{"id":"0123456789abcdef","list":"<64 hex>","timeout_ms":120000}}
{"save":{"id":"0123456789abcdef","timeout_ms":120000}}
```

`lay` is sent once, at the raise and before any call, with `list` the SHA of the list to
lay, or `null` for an empty folder. `save` asks that the folder be written to the store.
`timeout_ms` is `FILES_BOUND_MS` (`weaver-types-Spec` section 3).

### 2.4 `bash`

**Built in the crate, not yet elected by anything** (`weaver-shell-con-amendment`
SHC-8): no declaration, admin start or gate names `bash` yet, and admin does not lay the
folder of command names that sections 8.1 to 8.3 speak of.

`arguments` is `{"command": "<text>"}`.

- **`command`** is the text of the shell's command. shell-con runs `<bash> --noprofile
  --norc -c -- <command>`, the text being one argument, with its working folder the
  agent's folder. The `--` ends bash's options, so a command that starts with `-` or `+`
  is a command still. **shell-con writes no file for it**, in `/tmp` or elsewhere.
- **A command that holds a NUL is refused `arguments_refused`**, since an argument ends
  at one, and nothing runs.
- At the clock the request is killed (section 3).
- The command reads standard input from `/dev/null`.

## 3. The answers

**Every request gets exactly one answer, of one of four kinds**, as the shell's
executions do (`weaver-gate-Spec` section 8), so the record reads every tool one way.
The speaker of each kind is its meaning:

| Kind | Speaker | Means |
| --- | --- | --- |
| `result` | the program, or the write | it ran to its end, and the account is its own |
| `refused` | shell-con | nothing ran and nothing was written |
| `errored` | shell-con's machinery, or the gate for its own words (section 7) | nothing ran, because a step before the program failed, or nothing was written. **The one exception is the gate's `shell_con_lost`**: the call's outcome is indeterminate, since the program may have run part way or the write may have landed |
| `killed` | the clock, the cancel, the unload or the limit on memory | the program or the write was ended before its own end, or a process of the program was killed for memory |

**`result`, for `run_python` and for `bash`:**

```json
{"result":{"id":"0123456789abcdef","exit":0,"stdout":"2\n","stderr":"","stdout_dropped":0,"stderr_dropped":0,"wall_ms":41}}
```

`exit` is the exit status. A program ended by a signal of its own (not shell-con's
kill) carries `signal` in place of `exit`. A nonzero exit or a signal is a result: the
program's own answer.

**The captured output, as it crosses.** Each stream is carried as a JSON string,
`stdout` or `stderr`, where its kept bytes are valid UTF-8 with no control character
but tab, line feed and carriage return. Otherwise it is carried as `stdout_base64` or
`stderr_base64`, standard base64 of the kept bytes, and the plain member is absent. The
member's name marks which, and no byte is replaced. **The bytes judged are those the
drain keeps.** Where it dropped any, its edge may stand inside a character: at most 3
bytes of that character are dropped there, only where that makes the rest such text, and
they are counted in `_dropped`. **The answer line is UTF-8, and no character is escaped
but those JSON requires** (the quote, the backslash and the control characters).

**`result`, for `write_file`:**

```json
{"result":{"id":"0123456789abcdef","path":"src/solution.py","bytes":8,"sha256":"<64 hex>"}}
```

**`refused`:** `{"refused":{"id":"...","word":"<word>","detail":"<text>"}}`. The words:

| Word | When |
| --- | --- |
| `request_malformed` | the line does not parse, is not one object with the one member `call`, `lay` or `save`, lacks a member of that request, carries one not named in section 2, names a key twice, names an `id` out of its shape, or `tool` or `arguments` is not a string. Where the `id` cannot be read the answer carries `id` `null` |
| `request_late` | no complete line within 10 seconds of the connect |
| `request_too_large` | the line passes the request bound before its newline |
| `tool_unknown` | shell-con was not started with the tool that `tool` names |
| `timeout_refused` | `timeout_ms` is not an integer from 1 to the declared maximum, or for a `lay` or a `save` to `FILES_BOUND_MS` |
| `arguments_refused` | `arguments` is not one JSON object of the tool's members, each a string, none twice, or `bash`'s `command` holds a NUL |
| `path_refused` | the path is out of its grammar, or a folder or a file stands where the write needs the other |
| `folder_full` | the folder has no room for the write, of bytes or of files (section 6) |
| `not_laid` | a `call` or a `save` before a `lay` that succeeded |
| `already_laid` | a `lay` after one that succeeded |
| `busy` | a request already runs (section 1) |
| `stopping` | shell-con is stopping |

**`errored`:** `{"errored":{"id":"...","word":"<word>","detail":"<text>"}}`. The
shell-con's machinery failed, and nothing ran or nothing was written. The words:

| Word | When |
| --- | --- |
| `cgroup_failed` | the request's child could not be moved into the request's cgroup, or the request cgroup's `memory.events` did not read before the program |
| `layer_failed` | a layer of section 8 could not be applied in the request's child |
| `start_failed` | the code's file could not be made, or the interpreter could not be started |
| `write_failed` | a `write_file` met an I/O failure other than a full folder; the temporary is removed and the path stands as it was |

**`killed`:**
`{"killed":{"id":"...","by":"clock"|"cancel"|"unload"|"memory","stdout":"...","stderr":"...","stdout_dropped":0,"stderr_dropped":0,"wall_ms":30004}}`.
What the program wrote before the kill rides with it, carried and bounded as a result's
is, and it is never a result. `by` names the end: the caller's clock, the gate's cancel,
the unload's interrupt (section 5), or the limit on memory.

**`memory` says that a process of the program was killed for passing the limit on its
memory** (section 4). shell-con reads `oom_kill` in the request cgroup's `memory.events`
before the program starts and again once the cgroup is empty, and a count that grew is
`memory`, whether the program was ended by that kill or went on and exited by itself,
a child of it having been the one killed. **A word shell-con acted on first stands**:
where the clock, a cancel or the unload ended the program, the answer says so, though
memory was passed before it. `memory` stands only over an exit or a signal of the
program's own. The kernel counts there every kill for memory of a process of the
request's cgroup, the machine's own shortage among them. No cancel line carries the
word. Where the count does not read after the program, shell-con exits with the request
unanswered, as where it cannot contain it: a count that does not read is never a count
of none.

**Both pipes are drained while the program runs.** shell-con keeps the first bytes of
stdout and the last bytes of stderr, each up to the number below, an error's last line
being the one that matters. The rest is read and discarded, and its byte count is the
`_dropped` member. A pipe left unread would fill and block the program, and turn a
program that writes much into a false kill.

**Every answer shell-con sends fits the declaration's `tool-answer-bytes`** (the
operator's approvals of 2026-12-24 and 2026-12-25), which it is told at its start.
`weaver-coordinator-gate-contract` section 2 states how that number is counted, and
`weaver-shell-con-Spec` section 8 how an answer is built to it. Where the two streams do
not fit beside the object's other members, each is sure of half of what is left and
takes what the other does not use. Stdout keeps its start and stderr its end, and the
bytes cut are added to that stream's `_dropped`. So `_dropped` counts every byte of the
program's output the answer does not carry, in the program's own bytes: what stdout
lost followed its kept text, and what stderr lost went before it.

**An answer that holds no stream has its one long text shortened** where it is past the
number. A `write_file`'s `result` keeps the end of its `path`, which holds the file's
own name, and gains `path_dropped` right after it; a `refused` or an `errored` keeps the
start of its `detail` and gains `detail_dropped`. Each count is the bytes of the text
that are gone. Neither text passes 1,024 bytes (section 2.2, `weaver-shell-con-Spec`
section 8), so only a declared number near its low end meets this. The file was written
at the path the call named, whatever is shown of it.

**The gate shortens nothing.** It reads the line's shape and judges the object against
its room, and one past the room is a loss (section 7).

**The list of changed files.** Every `result` and every `killed` of a `run_python`, a
`bash` or a `write_file` has one line before it on the same connection, the `files`
line, at `count` 0 too. A `refused` and an `errored` have none, since nothing ran or
nothing was written, and a `lay` and a `save` have none. A `shell_con_lost` has none,
and a reader then knows that nothing is known.

```json
{"files":{"id":"0123456789abcdef","count":2,"digest":"<64 hex>","files":[{"path":"a.py","kind":"file","what":"changed","bytes":210,"before":"<64 hex>","after":"<64 hex>"},{"path":"out","kind":"folder","what":"made","bytes":null,"before":null,"after":null}],"left_out":0,"unread":0}}
```

| Member | Says |
| --- | --- |
| `id` | the call's `id` |
| `count` | how many entries changed |
| `digest` | the SHA-256 over all of them, each as one line of `what`, `kind`, `bytes`, `before`, `after` and `path`, tab-separated, closed by a newline, `-` for a `null`, in the order of the paths as written. It covers those left out |
| `files` | the entries, in the order of their paths, as many as fit |
| `left_out` | how many do not fit |
| `unread` | how many files the time did not reach |

- Each entry has these six members. `kind` is `file`, `folder`, `link` or `other`.
  `what` is `made`, `changed` or `removed`, and a removed entry has the kind it had.
  `bytes` is the size of a file that stands, and `null` elsewhere. `before` and `after`
  are a file's SHA-256, or that of a link's target, and `null` elsewhere. A path is
  spelled as in a list of the folder's files: `%` and every byte outside `!` to `~` as
  `%XX`.
- **A change is a change of content, of kind, of mode or of a link's target.** Where the
  mode alone changed, `before` and `after` are equal. A new time alone is no change. A
  rename is one `removed` and one `made`.
- **The object is at most 60,000 bytes as the message of the gate's channel carries
  it**, its quotes among them, which is about 250 entries. This is a room of its own,
  apart from the answer's.
- **The answer gains `files_changed`**, the count, and `files_unread` where `unread` is
  not
  0. Both are inside the answer's room, after `wall_ms` of a program and after
  `sha256` of a `write_file`.
- **The comparison is made after the kill and the emptying**, so nothing runs that could
  change a file meanwhile. After a program shell-con reads every file again and compares
  with the picture it holds from the lay or the call before. After a `write_file` it
  looks at the one path and the folders on the way to it, since nothing else ran.
- **Its time is 10 seconds of its own, and 3 where the agent is unloading.** The
  coordinator loop waits 10 seconds for a call it interrupted, the kill and the
  comparison together (`weaver-coordinator-Spec` section 6), and an agent that lost its
  gate takes no save point. A file not read in that time keeps its old picture, is
  counted in `unread` and is read first the next time, so a change in it shows in a
  later call's list.
- **What it cannot show:** a file made and removed inside one call, and what lay in
  `/tmp`.
- **A call that has no answer to send**, because the gate's end closed, has no list. Its
  changes show in the next call's list.

**Every end of a program's request, a `run_python` or a `bash`, kills the request's
cgroup whole before the answer is sent**: the program's own exit, the clock, the cancel
and the unload alike.

1. shell-con writes `cgroup.kill` of the request's cgroup.
2. It waits for the cgroup's `cgroup.events` to read `populated 0`.
3. It empties the private `/tmp` and `/dev/shm`, whose `nr_inodes` bound what there is
   to empty (section 8.1).
4. It compares the folder, within its own time, and sends the `files` line and
   the answer.

Steps 1 to 3 together end within 15 seconds of the kill's write, half the containment
bound (`weaver-admin-Spec` section 6.1, the bound the gate and the worker hold for
`tools/`), so the comparison and the gate's kill at a loss fit beside them within the
call's deadline (section 5).

A program's children and their children are in the cgroup and end with it, a new
session or a double fork included.

**shell-con never answers a request it cannot contain.** Where the write of
`cgroup.kill` fails, or the cgroup or the two mounts are not empty within those 15
seconds, shell-con exits with the request unanswered. The gate meets the end of the
connection and ends shell-con whole (section 7).

**The answers to `lay` and `save`** are one object each:

```json
{"laid":{"id":"0123456789abcdef","files":812,"bytes":7340032}}
{"saved":{"id":"0123456789abcdef","list":"<64
hex>","files":812,"bytes":7340032,"skipped":0}}
{"errored":{"id":"0123456789abcdef","word":"store_full","detail":"..."}}
```

The words of an `errored` `lay` are `store_full`, `store_failed`, `list_missing`,
`list_damaged`, `folder_full` and `time_out`; of a `save`, `store_full`, `store_failed`
and `time_out`. Any other word, a `refused`, an `id` that is not the request's and an
answer of another shape are out of this contract's shape, so a loss (section 7). The
gate reads each answer within the answer line's bound (section 4), and waits for it
`FILES_BOUND_MS` and 20 seconds more.

## 4. The bounds

**Each bound is declared**, with a default here, and the operator may set it in the
agent's declaration within the range given. The declaration's table and its keys are
`weaver-types-Spec` section 2's, in R2. The defaults run HumanEval+ as the baseline
runs it: a 4 GiB address-space cap, 1024 processes and 240 seconds a task. For
BigCodeBench, which the baseline runs under 30 GiB, the agent's declaration raises the
address-space bound (section 9). **The 240 seconds are reached only where the
declaration also raises `turn-tool-seconds`**, the bound on all of a turn's calls
together, 180 by default (`weaver-types-Spec` section 2).

| Bound | Default | Range | Holds | Instrument |
| --- | --- | --- | --- | --- |
| Request line | 66,560 bytes | fixed | one request line, its newline excluded: the 65,536 bytes of the gate's message and 1,024 for this seam's own members | shell-con's read |
| Clock | 240 s maximum | 1 s to 3600 s | `timeout_ms`'s largest value | shell-con's kill of the request's cgroup |
| Containment | 30 s | fixed | a call's ending past its clock: shell-con's kill to an empty request cgroup and two empty temporary mounts within 15 s, and at a loss the gate's kill to an empty shell-con cgroup within 10 s; the comparison's 10 s stand beside it, so the call's deadline is the clock plus 40 s (section 5) | `cgroup.events` |
| Memory | 8 GiB | 1 GiB to 128 GiB, and at least the folder's bytes, `/tmp`'s, `/dev/shm`'s and 1 GiB together | what shell-con and its programs hold in memory together, a request's 256 MiB less, neither with any swap | `memory.max` and `memory.swap.max` of shell-con's cgroup and of the request's, `memory.oom.group` of the request's |
| Address space | 4 GiB | 256 MiB to 64 GiB | each process of a request, soft and hard alike | `RLIMIT_AS` |
| Processes | 1024 | 16 to 4096 | every process and thread of shell-con's uid at once | `RLIMIT_NPROC`, soft and hard alike |
| Open files | 1024 | 64 to 65536 | each process's descriptors | `RLIMIT_NOFILE` |
| A file's size | 1 GiB | 1 MiB to 16 GiB | any one file a request writes | `RLIMIT_FSIZE` |
| Core files | none | fixed | no core of a request's memory | `RLIMIT_CORE` 0 |
| Private `/tmp` | 1 GiB | 64 MiB to 32 GiB | the tmpfs's pages | the tmpfs's `size=` |
| Private `/dev/shm` | 1 GiB | 64 MiB to 32 GiB | the tmpfs's pages | the tmpfs's `size=` |
| Entries of `/tmp` and of `/dev/shm` | 65536 each | fixed | the files, folders and links of each mount, a hard link counting as one more, and so what shell-con empties at every end (section 3) | the tmpfs's `nr_inodes=` |
| The folder | 4 GiB and 100000 files | 64 MiB to 64 GiB, and 1000 to 1000000 files | the folder's bytes and files | the folder's tmpfs, its `size=` and `nr_inodes=` (section 6) |
| The store | 16 GiB | 64 MiB to 1 TiB, and at least the folder's bytes | what the saved folder takes on the drive | shell-con's count, told by `--store-bytes` |
| Comparison | 10 s, and 3 s at an unload | fixed | the reading of the folder for what a call changed (section 3) | shell-con's clock |
| `files` line | 60,000 bytes as the message carries it; 61,024 bytes as the gate reads the line | fixed | one call's list of changed files (section 3) | shell-con, which builds to it, and the gate, which judges it |
| Answer | `tool-answer-bytes`, 16,384 | 1,024 to 61,440 | one answer, as `weaver-coordinator-gate-contract` section 2 counts it | shell-con, which builds to it, and the gate, which judges it |
| Answer line | derived: the answer's number and 1,024; 17,408 bytes at the default | follows the number | one answer line, as the gate reads it | the gate's read |

**Each stream's drain keeps at most the number of bytes**, since nothing past it is ever
handed on. The line holds the object, which fits the number, and 1,024 bytes for the
member that names its kind.

**Each tool that runs a program has its own address space, processes, open files and
file size**, from the same ranges, and a request runs under its own tool's four.
`bash`'s reach shell-con on its argument vector. Its keys in the declaration are
**specified, not yet built** (`weaver-shell-con-amendment` SHC-8).

**`RLIMIT_NPROC` bounds the request here, as it cannot bound the shell.** It counts
every process of a uid. The shell runs as the agent's uid, beside the worker's organs,
so the gate's Spec does not use it. shell-con's uid runs shell-con and one request, so
the count is the request's, plus shell-con's own threads. The kernel counts every
thread as a process here, so a request of many threads meets the bound sooner than its
process count says.

**What `RLIMIT_AS` does not cover.** It bounds each process of a request, and the
limit on memory above bounds them together. By itself it is weaker than it reads:

- **It counts address space reserved, not memory used.** A thread reserves its stack,
  and the C library reserves an arena of 64 MiB for a thread that allocates. Sixteen
  idle threads of the interpreter need 1039 MiB of address space and touch little of
  it (measured on 2026-12-19). A numerical library that starts a thread for each
  processor can meet the cap with little memory in use. The baseline's caps of 4 GiB and
  30 GiB carry the same effect, so the comparison meets it on both sides.
- **Below its floor a process can hang rather than fail.** With 4 and with 16 threads
  standing, every cap just under the floor left the interpreter hung for 10 seconds and
  more, not ended. **shell-con's clock is the end of a hung request**: it kills the
  request's cgroup at the caller's timeout whatever the program is doing.
- **It is for each process, not for the request.** 1024 processes at 4 GiB each are 4
  TiB of address space. The process bound limits the count, and the limit on memory
  holds the sum.
- **It does not count the pages of a tmpfs** (the private `/tmp` and `/dev/shm`, and the
  folder, which their `size=` bounds), or the kernel's own memory. The limit on memory
  counts both.

**The limit on memory is the cgroup's** (`weaver-admin-Spec` section 6.1). The pages of
the folder and of the two temporaries count against it and stay counted after the
program that wrote them has ended, which is why the declared number holds all three full
and 1 GiB beside them. A request that passes its own limit is ended whole, shell-con
standing, and the next call is served. Whether every agent of a machine and its model
fit together is no part of it (#998).

**Where the machine runs out of memory anyway, the request goes first.** The request's
processes stand at an `oom_score_adj` of 1000 and shell-con at 500 (section 8.2), so the
kernel's out-of-memory killer takes a request's process before shell-con, and shell-con
before the state member, the worker or any other process of the agent's. **The same
holds at the limit of shell-con's own cgroup**, which the pages of the files shell-con
laid count against: a request that meets it there is ended whole, as at its own.

## 5. Ordering, the cancel and the unload

**On one connection, in this order:** the gate's request line, then at most one cancel
line from the gate, then the `files` line where a program or a write ran (section 3),
then shell-con's one answer line, then shell-con's close.

- **The cancel** is `{"cancel":{"id":"...","by":"cancel"|"unload"}}`. For a
  `run_python` it brings the clock forward: shell-con kills the request's cgroup at
  once, as at the clock, and answers `killed` with the `by` the cancel named, which is
  `cancel` or `unload` and never `memory`. `unload`
  is the unload's interrupt (`weaver-gate-Spec` section 8, `ToolInterrupt`), so the
  record reads the call as never finished and re-runnable at the reload.
- **A cancel that crosses the answer is dropped.** The first end wins: an answer
  shell-con sent before the cancel reached it stands, and the call is recorded with that
  answer.
- **A cancel for a `write_file` is dropped.** The gate knows no tool apart from the
  grant's names, so it sends the cancel line for every call, and shell-con drops the one
  of a call that starts no program, whose own answer then stands. A write is short,
  since the folder is in memory and no write waits for a drive. Its own clock bounds it
  (section 2.2), and it is not interrupted part way.
- **The gate's end of the connection before the answer is a cancel `by` `cancel`.**
  shell-con kills the request's cgroup and has no one to answer. A dialer that
  disappears leaves no program running.
- **shell-con waits for the request line for 10 seconds** from the connect, then
  answers `request_late`.
- **The call's deadline is the caller's clock plus the containment bound and the
  comparison's 10 seconds**, 40 seconds past the clock, as
  `weaver-coordinator-gate-contract` section 2 promises. The gate waits for the answer,
  and the `files` line before it, until 29 seconds past the clock, or past the cancel
  where it sent one first. Past that shell-con is lost, and the gate's kill takes at
  most 10 seconds more (section 7), which leaves the last second to answer the loss.
  shell-con's own ending takes at most 25 of the 29: 15 to kill and empty and 10 to
  compare (section 3). So an answered call completes by
  its deadline, and a gate that cannot contain exits by it, the coordinator loop's close
  then falling within that section's second arm.
- **The gate runs one call at a time, so the gate's other dialers wait while a request
  runs**, up to 40 seconds past the request's clock. The clock is at most the declared
  maximum, 240 s by default, and at most what is left of the turn's tool time, 180 s by
  default (`weaver-coordinator-Spec` section 6). Weaver Web states, as of 2026-12-24,
  that none of its connectors times out under 240 s and that a person's turn page
  answers 202 after 60 s by default: the consumer's stated behaviour, and no guarantee
  of this repository's (`weaver-coordinator-gate-contract` section 2).

## 6. shell-con's folder and its store

**The folder is the one place a request keeps what it writes, and it lives in memory.**
It is a tmpfs of shell-con's own mount namespace at `/run/work`, `0700` and the
account's, `noexec,nosuid,nodev,noswap`, with `size=` `folder-bytes` and `nr_inodes=`
`folder-files` and one (section 4). It starts each run empty, and the kernel drops it
with the last process that can see it. **A mount that is refused refuses the load**,
`noswap` included: without it the kernel may write the folder to a swap drive. A folder
that is full refuses a write as `folder_full`.

**The store is where the folder is saved.** It is
`<agent-directory>/<agent>/weaver-<agent>/shell-con/`: inside the agent's territory,
beside the state member's room `state/` and never beneath it, owned by
`weaver-<agent>-shellcon`, mode `0700`, with no access entry, and holding nothing beside
`files/` and `lists/`, which shell-con makes in it. Admin's inventory judges it on its
descriptor, opened without following a link. A store out of that shape, or holding
anything else, refuses the load `BoundaryUnverified`, naming it, and nothing is removed.
`create-agent.sh` lays it, with the account, only for an agent made with its
`--shell-con` (the operator's approval of 2026-12-22), and admin's load refuses a
declaration that elects `run_python` or `write_file` where the account or the store is
absent. No quota of a drive bounds it: shell-con counts what it holds against
`store-bytes`.

**Its passage is shell-con's mount namespace, not the territory's groups.** The
territory is `root:weaver-<agent>-state 0710`: it gives passage to the state group
alone. shell-con is in no group of the territory, so it cannot reach the store by its
path. Admin's start step therefore hands it over open (section 8). **The store has no
path in shell-con's namespace. It is descriptor 3, a detached copy of the folder, so a
program of a call has no name to call it by.** That matters because a program runs as
shell-con's account and Landlock judges no `chmod`: under a path, a program could put
the store out of shape and keep the agent from loading.

**What shell-con reaches of the agent's machine, and what it does not:**

| Place | shell-con's reach | Why |
| --- | --- | --- |
| `/run/work`, its folder | read and write, never execute | the mount is `noexec`, and Landlock grants every right but execute beneath it |
| its store, at descriptor 3 | shell-con's alone, and none for a request | the detached mount is `noexec,nosuid,nodev`, and it has no path |
| its private `/tmp` and `/dev/shm` | read and write, never execute | tmpfs mounts of its own namespace, `noexec` |
| the pinned interpreter's tree | read, and execute on the interpreter's one file and the ELF loader | Landlock |
| the state member's room `state/` | none | the room is `0700` the member's; shell-con is in no group of the territory; Landlock grants nothing there |
| the trace | none | since act S the trace exists only in the weaver-admin service, whose socket admits root and the admin connector; shell-con's uid is neither, its namespace's `/run` shows no host socket, and Landlock grants no connect there |
| the agent's home, the territory's other files, the declaration | none | modes and groups, and Landlock |
| every socket of the machine's | none | `/run` is an empty tmpfs in its namespace and `/dev/log` is covered, so no host socket is visible; `/tmp` is its own; Landlock scopes abstract sockets and grants a pathname connect beneath `/tmp` and `/run/work` alone |
| the network | none | the seccomp filter refuses every socket family but `AF_UNIX`, and Landlock handles TCP with no port granted |

**The folder is kept across requests** of one run. A file one request writes, the next
reads. It is saved to the store at each save point and laid from it at each load.

## 7. Failure

**A lost shell-con.** shell-con is lost when any of these happens, at a `call`, a `lay`
or a `save`:

- no socket stands for the first dial, or a connect is refused;
- at a `lay` or a `save`, the peer is not shell-con's uid;
- it closes a connection before the answer;
- it sends an answer line past the answer bound, a `files` line past its bound, an
  object past its room (section 4), or a line out of this contract's shape;
- it sends a `result` or a `killed` with no `files` line before it, a `refused` or an
  `errored` with one, or a second `files` line;
- it sends no answer within the gate's wait (sections 3 and 5).

The request it held may still be running: its processes are in shell-con's cgroup,
and only its leader carries a parent-death signal. So **the gate answers nothing until
everything shell-con started is known gone**:

1. The gate writes `cgroup.kill` of shell-con's whole cgroup, shell-con and the
   request alike. Admin's start step gives that one file to the agent's group,
   `weaver-<agent>`, which the gate's account holds and shell-con's does not (section
   8.1).
2. It waits for shell-con's cgroup to read `populated 0`, within 10 seconds, so the
   call completes by its deadline (section 5).
3. Then it answers what is open: a call `errored` `shell_con_lost`, whose outcome is
   indeterminate, since the program may have run part way or the write may have landed,
   and which is never re-run automatically; a save `failed` `shell_con_lost`; the raise
   `BoundaryUnverified`.
4. Then it writes `{"fault":"shell_con_lost"}` as the last line of its standard error
   and exits. The folder is gone with shell-con, so the run ends
   (`weaver-coordinator-gate-contract` section 2).

**Where the gate cannot contain the loss**, because its write of `cgroup.kill` fails or
the cgroup is not empty within the bound, the gate exits with the call unanswered, as it
does for a shell it cannot contain, and writes the same last line. The coordinator loop
closes the call `Killed { by: fault
}`, and the worker's kill and wait reach shell-con's cgroup as they reach `tools/`
(`weaver-admin-Spec` section 6.1, in R2).

**The other failures:**

| What fails | The gate's answer to the call | shell-con's state |
| --- | --- | --- |
| At a call, the peer is not shell-con's uid | `errored` `shell_con_untrusted`; nothing sent | the gate trusts nothing it said |
| shell-con answers `refused` or `errored` | that answer, carried | standing |
| shell-con is lost | `errored` `shell_con_lost`, after the kill above | ended whole for the load |

**What the operator sees when shell-con is lost.** A lost call's record carries
`shell_con_lost`, and the `fault` of the gate's death carries the gate's last line, so
the trace shows the loss and when. The gate writes one line naming the loss to the
worker's log before its last one. The next load stands shell-con again.

**shell-con never answers what it cannot contain** (section 3), and the gate never
answers a call as a result unless shell-con said `result`.

## 8. shell-con's account and layers

**shell-con is secured like any untrusted user on a controlled machine**, as the shell
is (`weaver-gate-Spec` section 8.1, the operator's rulings of 2026-10-15 on #29): every
primitive an unprivileged process can apply to itself, the mount namespace and the
credentials admin's start step gives it. SELinux adds a domain of its own to these,
which is not enforced yet (`weaver-admin-Spec` section 12). **The layers are the
wall, not a list of programs.** The shell's wall holds its compiled applet set. Python
with `os` and `ctypes` reaches anything a native program can, so a program list would
hold nothing. A native program the agent's code writes and runs through the ELF loader
stays inside every layer below: measured on 2026-12-19, it was refused a socket, refused
`/etc/passwd`, and refused a write outside the folder.

**A config is what shell-con needs to know of one tool that runs a program**: the files
it may start, what it may read beside the work places, how the arguments become a
command, its variables and its four limits. It is code in the crate. The declaration
elects it by the tool's name and sets its limits, and no declaration names a program to
run. `run_python` is a config (section 9), `bash` is a config (section 2.4), and
`write_file` runs no program and has none. **Only an elected config's files must
stand**: an agent with `write_file` alone needs no interpreter tree and no shell.
shell-con's own domain grants what its elected configs need, and a request's domain what
its one config needs, so Python cannot start `bash` or busybox, and `bash` cannot start
the interpreter or read its tree.

**`bash`'s files are two, each static**, `<prefix>/lib/weaver-shell-con-bash/bash` and
`<prefix>/lib/weaver-shell-con-bash/busybox`, so no loader is among what a command may
start. shell-con judges each at its start as it judges the interpreter's file: no link
followed at its last component, a regular file, root's, not writable by group or others,
and executable by every account. It takes each file's SHA-256 then.

### 8.1 Admin's start step, as root, before the drop

1. **The cgroup.** Admin makes shell-con's cgroup in the agent's scope, a root-owned
   directory with two leaves: `serve/` for shell-con and `request/` for the running
   request. shell-con's account owns the `cgroup.procs` of the three, so it can move a
   child from `serve/` into `request/`. `request/cgroup.kill` is shell-con's account's
   and the agent's group's, so shell-con and the gate can each write it. shell-con's
   own `cgroup.kill` is root's and the agent's group's, so the gate can end shell-con
   whole (section 7). The layout is `weaver-admin-Spec` section 6.1's, in R2. Admin
   then limits the memory of shell-con's cgroup and of `request/` (section 4), its start
   step having stepped out of the scope first.
2. **The mount namespace.** Admin takes a detached copy of the store and of `shell-con/`
   in the run directory by `open_tree`, before anything is mounted over them and before
   the unshare, since `open_tree` clones only a mount of the caller's own namespace. It
   sets `noexec,nosuid,nodev` on the store's copy itself by `mount_setattr`, and never
   attaches that copy. It then unshares a namespace for shell-con, with propagation
   private, then:
   1. holds the socket folder's copy, which the namespace's mounts never cover;
   2. mounts an empty tmpfs on `/run` and makes `/run/work` and `/run/serve` in it,
      mounts the folder's tmpfs at `/run/work` as section 6 says it, and attaches
      `shell-con/` at `/run/serve`, each `noexec,nosuid,nodev`;
   3. remounts the `/run` tmpfs read-only. No host socket under `/run` is visible in the
      namespace: the system bus, the journal and the name resolver's socket among them;
   4. covers `/dev/log` with `/dev/null` where it is a socket. Where it is a link into
      `/run`, the empty `/run` has already removed its target;
   5. mounts a private tmpfs on `/tmp` and on `/dev/shm`, each `noexec,nosuid,nodev`,
      mode `1777`, with its declared size and `nr_inodes=65536` (section 4).
3. **The credentials.** Admin clears the capability bounding set, the ambient set and,
   by `capset`, the inheritable set.
   It sets the secure bits `SECBIT_NOROOT` and `SECBIT_NO_CAP_AMBIENT_RAISE`, leaves
   `SECBIT_KEEP_CAPS` off, and locks all three. It then drops to
   `weaver-<agent>-shellcon`: its own uid, its own group, no supplementary group. The
   drop clears the permitted and effective sets, the inheritable set is already empty,
   and no later `exec` can raise one.
4. **The start.** Before it, admin writes `keep` in the run directory's `shell-con/`,
   which shell-con reads at `/run/serve/keep`: a regular file, root's, `0640` in
   shell-con's group, holding the list of each line of the save-point manifest that
   names one, each once, sorted, one SHA-256 in lowercase hex to a line, every line
   closed, and nothing else. It may be empty. Admin starts shell-con in `serve/` with
   `PR_SET_NO_NEW_PRIVS`, with the store's copy at descriptor 3 and no other descriptor
   above 2, and holds a pipe on its standard output (section 8.4). A copy, a
   `mount_setattr` or a hand-over that is refused refuses the load `BoundaryUnverified`,
   and `admin.log` names the store. Its standard error is `shell-con.log` in the agent's
   territory, which admin opens and shell-con only appends to (`weaver-admin-Spec`
   section 8). The declared bounds of section 4 reach it on its argument vector
   (`weaver-admin-Spec` section 6).

Where any step fails, shell-con is not stood, its cgroup is killed, and the load rolls
back naming the step.

### 8.2 shell-con's own checks, at its start

Before it binds, shell-con checks and refuses to stand where any fails:

- **The kernel's Landlock ABI is 9 or later**, so that pathname-socket connects are
  bounded (`LANDLOCK_ACCESS_FS_RESOLVE_UNIX`). Below 9 nothing would bound a request's
  connect to a socket its uid can open, and the trace row and the network row of
  section 6 would not hold. The shell refuses its raise `BoundaryUnverified` below its
  own floor, and shell-con refuses below this one, once at its start, not at each
  request. The appliance's kernel's ABI is measured on the test machine in R3, not
  assumed.
- Its permitted, effective, inheritable, ambient and bounding capability sets are
  empty, and its secure bits are those of step 3.
- It is in `serve/`, `request/` is empty, and `request/memory.events` reads.

It opens its own `oom_score_adj` before its domain and holds it. It stands at 500, and
at 1000 for the moment of each request's fork, so the child inherits 1000 and writes
nothing beneath `/proc`. Neither needs a privilege, since neither is below what
shell-con was started with. At one value for both the kernel's killer takes the larger
process first, which is shell-con where a request is many small processes (measured on
2026-12-30); a shell-con it takes is a lost shell-con (section 7).

shell-con then puts itself in its own Landlock domain. **Each request's domain stacks
beneath shell-con's, so a request holds only what both grant, and shell-con's grants
every right a request's does**, and beyond them only what shell-con itself serves:

- every right but execute beneath `/run/work`, `/tmp` and `/dev/shm`, and a
  pathname-socket connect beneath `/run/work` and `/tmp`;
- where `run_python` is elected, and not otherwise: read on the interpreter's tree;
  execute and read on the interpreter's one file and the ELF loader; read on each shared
  library of the interpreter's closure, file by file;
- where `bash` is elected, and not otherwise: execute and read on its two files, and
  listing and reading the folder of command names, `/run/bin`, with no execute there;
- read and write on `/dev/null`, and read on `/dev/urandom`;
- making and removing its socket beneath `/run/serve`, and making and writing the facts
  file there (`weaver-shell-con-Spec` section 5);
- beneath the store: making and listing folders, and making, reading, writing, cutting,
  renaming and removing files;
- write on `request/cgroup.procs` and `request/cgroup.kill`, and read on
  `request/cgroup.events`, which the request's child and shell-con use (section 8.3).
  `request/memory.events` is opened before the domain and read through that descriptor,
  so the domain grants nothing for it;
- TCP bind and connect handled with no port granted, and signal and abstract-socket
  scoping, as a request's are.

It grants nothing beneath `/proc` and nothing else beneath the cgroup filesystem. A
right a request's domain grants that shell-con's lacked would refuse the request at
its first use, so the two lists move together.

### 8.3 The request's child, in this order, before the exec

1. **Its cgroup, then its SELinux domain.** It writes its own pid to
   `request/cgroup.procs`. Failing, the request is answered `errored` `cgroup_failed`.
   Then it changes its own domain to `weaver_shell_t` by `lsm_set_self_attr`, where
   shell-con runs in a domain of ours, and changes nothing where it does not
   (`weaver-admin-Spec` section 12.3). A change that is refused answers `errored`
   `layer_failed`, naming the two rules it needs. It comes before step 2, since the
   kernel clears a parent-death signal at an exec that changes the domain.
2. **Its parent.** `PR_SET_PDEATHSIG` with `SIGKILL`, then a check that its parent is
   still shell-con. A child whose parent has already gone exits.
3. **Its session and its signals.** `setsid`, then an empty signal mask: shell-con
   holds `SIGTERM` blocked, a blocked signal crosses the exec, and a program's own child
   would not end on `terminate()`.
4. **Its standing at a shortage**, inherited: the `oom_score_adj` of 1000 at which
   shell-con stands for the fork (section 8.2). Nothing is written beneath `/proc`.
5. **Its resources.** The rlimits of section 4, soft and hard alike.
6. **Its descriptors.** Every descriptor above standard error marked close-on-exec
   (`close_range` with `CLOSE_RANGE_CLOEXEC`), so the exec closes them; standard input
   is on `/dev/null`, and standard output and error are the two pipes. None is closed
   here: the Landlock ruleset step 8 restricts with, the status pipe and the pipe that
   carries an exec's failure back to shell-con are still needed, and closing them
   would let a failed exec read as a started one.
7. **Its privilege.** `PR_SET_NO_NEW_PRIVS`.
8. **The wall.** The Landlock domain of the table below.
9. **The sockets and the rest.** The seccomp filter of the table below, last, because
   it refuses calls the steps before it make.
10. **The exec** of the config's program: the pinned interpreter, or `bash`.

A failure at steps 3 to 9 writes its word to the status pipe, and the request is
answered `errored` `layer_failed` with nothing run. An exec that fails writes its word
too, and the request is answered `errored` `start_failed`.

**Only Landlock stops a request moving itself out of `request/`.** shell-con's account
owns the `cgroup.procs` of `serve/` and of shell-con's cgroup, and a request runs under
that account. Landlock grants a request nothing beneath the cgroup filesystem, so it
cannot write them. Were it to escape `request/` all the same, shell-con's kill of
`request/` would miss it, and only the gate's kill of shell-con whole at a loss would
reach it.

**The layers, as they stand at the exec** of a `run_python`, whose config the programs,
the libraries and the variables named here are:

| Layer | Primitive | What it holds | Evidence |
| --- | --- | --- | --- |
| identity | shell-con's own uid, in no other account's group, with no sudo (the operator's ruling of 2026-12-19) | what the account may touch at all | the account's provisioning by `create-agent.sh` (R2) |
| capabilities | every set empty, the bounding set and the ambient set included; `SECBIT_NOROOT` locked | no capability is held or can be gained by any `exec` | shell-con's start check (section 8.2) |
| privilege | `PR_SET_NO_NEW_PRIVS` | no setuid or file capability raises the program; both filters below need it | the kernel refuses each filter without it |
| containment | the request's cgroup | every process of the request ends at the request's end | shell-con's kill at every end (section 3) |
| the domain | SELinux: the program runs in `weaver_shell_t` and shell-con stays in `weaver_shellcon_t` | nothing while the domains are permissive (`weaver-admin-Spec` section 12). Once they are enforced, the policy too holds a program away from shell-con's socket and files | the refusal test of `weaver-shell-con-Spec` section 6 |
| the wall | Landlock, ABI 9 or later, handling every filesystem right the kernel offers: every right but execute beneath `/run/work`, `/tmp` and `/dev/shm`; read on the interpreter's tree; execute and read on the interpreter's one file and the ELF loader alone; read on each shared library of the interpreter's closure, file by file, never a library root; read and write on `/dev/null`, read on `/dev/urandom`; a pathname-socket connect beneath `/run/work` and `/tmp` alone; nothing beneath `/run/serve`, the cgroup filesystem or `/proc`; TCP bind and connect handled with no port granted; signal and abstract-socket scoping | which files the request reads and writes, which programs start, which sockets it can reach by path, which processes it signals or traces | measured with the machine's interpreter on 2026-12-19: start with execute on two files, a library left out failing its import, writes and reads outside refused. The pathname-socket grant measured in R3 on 2026-12-20, against listeners bound outside the domain: a connect succeeds beneath `/run/work` and `/tmp`, and is refused beneath `/dev/shm` and outside them; a socket the request binds itself beneath `/dev/shm` is reached; a signal to its parent and a connect to an abstract name are refused |
| sockets | a seccomp filter: the architecture word checked, every x32 call refused, `io_uring_setup` refused, and `socket` and `socketpair` refused for every family but `AF_UNIX`; every refusal answers `EACCES` | no network socket exists at all. `AF_UNIX` stays because the interpreter's event loop makes its wake pipe with `socketpair`, a duplex `multiprocessing.Pipe` is a socket pair, and `multiprocessing`'s manager listens on a pathname socket in `TMPDIR` | measured on 2026-12-19: with every family refused, `asyncio.run`, `Pipe()`, `Pool` and the manager failed; with `AF_UNIX` let through they ran, and `AF_INET` was still refused |
| namespaces | the same filter: `unshare` and `setns` refused; `clone` refused with any `CLONE_NEW*` flag; `clone3` answers `ENOSYS`, since its flags are in memory the filter cannot read, and the C library falls back to `clone`; the mount calls refused | no user namespace, so no namespace in which the request would hold a capability | the R3 test below |
| file attributes | the same filter: `file_setattr` refused, and `ioctl` refused for `FS_IOC_FSSETXATTR`, `FS_IOC_SETFLAGS` and `FS_IOC32_SETFLAGS` | the request sets no flag on a file that outlives it, such as immutable | as the shell's (`weaver-gate-Spec` section 8.1) |
| resources | the rlimits of section 4, soft and hard alike, and `oom_score_adj` 1000 | runaway processes, descriptors, file sizes and address space; no core; the request first at a shortage | section 4 |
| environment | `HOME=/run/work`, `TMPDIR=/tmp`, `PATH` the interpreter's `bin/`, `LANG=C.UTF-8`, and no other variable | nothing: a convenience, not a control. `TMPDIR` keeps temporaries in the private `/tmp` | measured: without it `tempfile` finds no usable folder |

**At the exec of a `bash`** the layers are those above but for three:

| Layer | What differs for `bash` |
| --- | --- |
| the wall | in place of the interpreter's tree, file, loader and libraries: execute and read on `bash` and busybox alone, and listing and reading `/run/bin`. No loader is granted |
| sockets | `socket` and `socketpair` refused for every family, `AF_UNIX` too, as the shell's in the gate (`weaver-gate-Spec` section 8.1). The filter is otherwise the same program |
| environment | `HOME=/run/work`, `TMPDIR=/tmp`, `PATH=/run/bin`, `LANG=C.UTF-8`, and no other variable |

**A request cannot undo the namespace's mounts**, and two kernel facts hold it apart
from the filter:

- **Landlock denies mount changes.** A process in a Landlock domain is refused
  `mount`, `umount`, `pivot_root` and every change of a mount's flags, whatever its
  capabilities.
- **Inherited mounts are locked.** Were a request to reach a user namespace and a mount
  namespace of its own, the mounts it inherits from shell-con's namespace are locked
  there: their `noexec`, `nosuid` and `nodev` cannot be cleared, and they cannot be
  unmounted to show what is under them.

**R3 tests it:** a request that tries a nested `unshare` and a remount of `/run/work`
with execute is refused at each step, and with the filter left out by the test's own
instrument, the remount is still refused.

**Every layer fails closed.** No request runs outside the layers, and none is skipped
because a kernel lacks it: shell-con does not stand on such a kernel (section 8.2).

**`multiprocessing` needs `/dev/shm`.** Its semaphores are POSIX semaphores, files in
`/dev/shm`. A `Pool` and a `ProcessPoolExecutor` failed with `/dev/shm` not granted and
ran with it (measured on 2026-12-19). The shared `/dev/shm` is every account's, so
shell-con gets a private one and is granted nothing on the machine's.

### 8.4 Readiness

shell-con binds `/run/serve/shell-con.sock`, calls `listen`, and writes the line `ready`
on its standard output. Where a check of section 8.2 fails, it writes the check's word
in place of `ready`, and exits. Admin's start step waits for the line for 30 seconds.
`ready` stands shell-con, and the load goes on. A word, shell-con's exit or the
bound's end kills shell-con's cgroup and refuses the load: `BoundaryUnverified` for a
check of section 8.2, naming the check, and `BoundaryUnverified` naming shell-con
otherwise, `admin.log` saying which end it met (`weaver-admin-Spec` section 6).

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

**The machine must hold every library the tree needs from outside itself**, the `read`
rows of the closure file (`weaver-shell-con-Spec` section 3). The tree built on
2026-12-24 needs the C library's own, `libgcc_s`, `libstdc++`, `libz`, `libexpat` and
`libgomp`, GCC's OpenMP runtime, which a clean machine may lack. The tree's install
refuses, naming the library, where one is missing, and installs none. The appliance's
making refuses an image without `libgomp` (`deploy/appliance/README.md`,
`make/check-parts`).

The raise's grant names shell-con's uid, and the gate judges shell-con's peer against it
(section 1). Where `run_python` is elected the grant also holds that config's member,
`python`: the interpreter's path, the sha256 of its tree's manifest and the four limits.
The tree's path, its manifest and its install are `weaver-shell-con-Spec` section 3's.
The grant's shape is `weaver-types-Spec`'s, in R2.

**The bounds the benchmark runs under.** The address-space default stays 4 GiB, which
is HumanEval+'s cap in the baseline. The declaration of the benchmark run (s122) sets
30 GiB for BigCodeBench, with the default 1024 processes and a 240 s clock, which needs
`turn-tool-seconds` at 240 or more, since its default ends a call at 180 s.

**What the comparison must name, where shell-con differs from BigCodeBench's own
image:** that image takes a floating `python:3.10-slim`, installs numpy 1.24.3 and
pyarrow 14.0.1 before the pins and `datasets==2.17.0` after them, and adds system
packages (`g++`, `python3-tk`, `r-base`, `libgdal-dev`, `python3-matplotlib`).
shell-con matches the baseline's lock, not that image.

**The confinement differences that can change a score:**

- **No program starts but the interpreter.** A `subprocess` of `sh`, `ls` or any other
  program fails; a `subprocess` of the interpreter itself runs.
- **No `/proc`.** `psutil`, and code that lists processes or reads its own status
  there, fails.
- **No network.** A socket of any family but `AF_UNIX` is refused, so a download or an
  HTTP call fails.
- **No system file outside the interpreter's tree.** The machine's time-zone files and
  `/etc` among them.

**An acceptance test for R3.** The baseline's canonical solutions, run through
shell-con, must pass the same task set they pass in the baseline's own sandbox. Every
task that differs is named with its reason, and the benchmark run (s122) excludes it on
both sides.

## 10. Open questions

- **A memory controller.** **Answered** for memory (section 4). A `pids.max` on
  shell-con's cgroups is not elected: it meets the shell's own `pids` question
  (`weaver-gate-Spec` section 8.1).
- **The folder across loads.** **Answered** (`weaver-shell-con-Spec` section 12): it
  lives in memory, is saved with each save point, and comes back with it.

## 11. State table

**shell-con's states, for one connection:**

| State | Means |
| --- | --- |
| R0 | listening; no request runs |
| R1 | a connection admitted; reading its request line, at most 10 s |
| R2 | a `run_python` running in the request's cgroup; draining both pipes |
| R3 | ending: the request's cgroup killed and emptying, then `/tmp` and `/dev/shm` emptied, at most 15 s together |
| R4 | the folder compared where a program or a write ran, at most 10 s; the `files` line and the answer sent; closing |

**The events, and who may cause each:**

| From | Event | Cause | To |
| --- | --- | --- | --- |
| R0 | connect, peer the agent's uid | gate | R1 |
| any | connect, any other peer | anyone | the state does not change; that connection closed with nothing sent |
| R1, R2, R3 | connect, peer the agent's uid | gate | `busy` to the new connection, or, during a `write_file`, a `lay` or a `save`, it waits (section 1); the state does not change |
| R1 | a request line refused (section 3) | gate | R4, `refused` |
| R1 | no line in 10 s | gate | R4, `request_late` |
| R1 | a `write_file` that passes its judgments | gate | the write, then R4 with its `result`, `refused` `folder_full` or `path_refused`, `errored` `write_failed`, or `killed` `clock` before its rename |
| R1 | a `run_python` that passes its judgments | gate | R2, or R4 `errored` where a step of section 8.3 fails |
| R2 | the program exits | the program | R3, then R4 `result`, or `killed` `memory` where the count of kills for memory grew |
| R2 | the clock | shell-con | R3, then R4 `killed` `clock` |
| R2 | a cancel line | gate | R3, then R4 `killed` with its `by` |
| R1 | a `lay` or a `save` | gate | R4, `laid`, `saved` or `errored` |
| R2 | the gate's end of the connection | gate | R3, then R0 with no answer |
| R3 | the cgroup or the two mounts are not empty in 15 s, or the kill cannot be written | the kernel | shell-con exits, the request unanswered |
| R4 | a cancel line | gate | dropped |
| R4 | the close | shell-con | R0 |
| any | `SIGTERM` | admin's unload | a running request killed `by` `unload`; R0 refuses with `stopping`; shell-con exits |
| any | `cgroup.kill` of shell-con's cgroup | the gate at a loss, the worker at the gate's death, admin's unload | every process of shell-con's ends; nothing is answered |

**The invariants:**

- **I1.** At most one request runs at a time.
- **I2.** No answer leaves shell-con while a process of the request stands: every
  answer of a `run_python` follows its cgroup's emptying.
- **I3.** A `refused` or an `errored` answer from shell-con means nothing ran or
  nothing was written.
- **I4.** A request writes nowhere but `/run/work`, `/tmp` and `/dev/shm`.
- **I5.** A `killed` answer never carries a result, and a `result` never follows a kill.
- **I6.** shell-con opens no exchange and sends nothing before a request line but
  `busy`, and only to an admitted peer. A peer it does not admit gets nothing.
- **I7.** The gate answers no call while a process the call started may stand: after a
  loss it answers only once shell-con's cgroup reads empty, and where it cannot know
  that, it exits with the call unanswered.

## 12. Prohibitions

- shell-con opens no network socket and listens on no socket but `shell-con.sock`.
- shell-con reads no part of the agent's territory but its store, and no file of the
  state member's, the trace's or admin's.
- The gate passes `code` and `path` uninterpreted. It neither rewrites the program nor
  maps a path, and a path the gate cannot carry is refused by shell-con, never by a
  nearest match.
- No request runs outside the layers of section 8, and shell-con does not stand where
  a layer cannot be applied.

## 13. Vocabulary

| Term | Meaning here |
| --- | --- |
| shell-con | `weaver-shell-con`, the process under `weaver-<agent>-shellcon` that answers this seam |
| a request | one `run_python`, `write_file`, `lay` or `save`, on one connection |
| the folder | the tmpfs at `/run/work`, in shell-con's namespace |
| the store | `shell-con/` in the territory, descriptor 3 of shell-con |
| shell-con's cgroup | the root-owned cgroup admin makes for shell-con, with leaves `serve/` and `request/` |
| the request's cgroup | `request/`, where a `run_python` runs |
| the clock | the caller's `timeout_ms`, the one kill clock |
| the containment bound | 30 seconds, `weaver-admin-Spec` section 6.1's; a call's kill and emptying, 15 s, and the gate's kill at a loss, 10 s, are within it, and the comparison's 10 s are beside it |
| the `files` line | the list of what a call changed in the folder, sent before its answer (section 3) |
| the call's deadline | the caller's clock plus the containment bound and the comparison's 10 seconds (section 5) |
| a lost shell-con | a shell-con whose request the gate cannot read to its answer (section 7) |
| the pinned interpreter | the interpreter of section 9, at its root-owned path |

## 14. What this document changes elsewhere

Each is a child of this act (R2), after this contract is graded:

- `weaver-coordinator-gate-contract` section 2: the agent-opened seam is addressed; the
  execution exchange resolves `run_python` and `write_file` beside `sh`; and `Errored`
  takes the gate's words `shell_con_untrusted` and
  `shell_con_lost`, where `shell_con_lost` follows a kill of everything the call started
  and its outcome is indeterminate, never re-run automatically. The completion rule's
  sum is unchanged: a shell-con call's ending fits within it (section 5).
- `weaver-gate-PRD` section 2: which end binds the agent-opened seam is closed,
  shell-con binding, and the demand on how a registered tool proves itself is answered
  by section 1's three facts.
- `weaver-gate-PRD` sections 7 and 10: the registered-service arm's process is stood by
  admin's start step under an account `create-agent.sh` makes, not by the operator's
  hand.
- `weaver-gate-Spec` section 8: the dial, the peer's uid, the answers carried, the
  answer bound, the cut of an answer to `tool-answer-bytes` (section 3), and the
  loss of section 7 with its kill of shell-con's cgroup.
- `weaver-types-Spec` section 2: `tool-set` names `run_python` and `write_file`, and the
  bounds of section 4 are the declaration's keys.
- `weaver-admin-Spec` section 4: `-shellcon` joins the reserved suffixes, so an agent
  named `x-shellcon` refuses. Without it, an agent named `foo-shellcon` would own
  `weaver-foo-shellcon`: agent `foo`'s shell-con uid, the owner of `foo`'s store, and
  the uid `foo`'s gate admits as its shell-con. The ending has no hyphen within it: with
  one, the longest agent name would make an account name of 33 characters, and Linux
  takes 32.
- `weaver-admin-Spec` sections 6 and 6.1: shell-con stood at load (section 8.1), the
  declared bounds carried on its argument vector (section 4), its readiness (section
  8.4), `shell-con/` in the run directory, shell-con's cgroup and its
  grants, the worker's kill and wait reaching shell-con's cgroup at the gate's death,
  and the unload's kill of shell-con's cgroup.
- `weaver-admin-Spec` section 9: the store and its inventory.
- shell-con's own PRD and Spec, under `docs/crates/weaver-shell-con/`. With them (R3.1):
  `weaver-types-Spec` section 2's grant carries `tree_sha256`; `weaver-gate-Spec`
  section 8.2 names it among the grant's facts; `weaver-admin-Spec` section 6 mounts
  the two tmpfs mounts with `nr_inodes` and refuses each of shell-con's eleven start
  words by name; and `weaver-admin-Spec` section 9 fixes `python-interpreter`'s path
  and reads the tree's manifest.
- `create-agent.sh`: the account and the store with `--shell-con`, and `-shellcon` in
  its name rule.
- `decommission.sh`: the account and the store removed with the agent, where they stand.
- `HowToDeployANewAgent.md`, in the code act that lays the account and the folder.
