# The runner becomes shell-con: amendment

**Status:** DRAFT. **Specified, not yet built:** every clause below.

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

| Clause | Part | What | Destination |
| --- | --- | --- | --- |
| SHC-1 | 2 | The names | the contract, `weaver-runner-PRD` and `-Spec`, each renamed; `weaver-admin-Spec` 4, 6, 6.1, 8, 9, 12; `weaver-types-Spec` 2; `weaver-trace-Spec` 3; the deploy scripts and runbooks |
| SHC-2 | 3 | The call goes through as it came, and the cut leaves the gate | the contract 1 to 4, 7; `weaver-gate-Spec` 8.2; `weaver-coordinator-gate-contract` 2; `weaver-types-Spec` 2, 2.2 |
| SHC-3 | 4 | Python is a config | the contract 8, 9; `weaver-shell-con-Spec` 2, 4, 6; `weaver-types-Spec` 2; `weaver-admin-Spec` 4, 6, 9 |
| SHC-4 | 5 | The folder in memory | the contract 6, 8.1, 10; `weaver-admin-Spec` 3.0, 4, 6, 9 |
| SHC-5 | 5 | The save and the return | `weaver-coordinator-gate-contract` 2; `weaver-coordinator-Spec` 6; `weaver-coordinator-state-contract` 2; `weaver-state-Spec` 3, 3.1; `weaver-trace-Spec` 3; `weaver-admin-Spec` 3, 4; `weaver-types-Spec` 4.2; `weaver-admin-operator-contract` 3, 8 |
| SHC-6 | 6 | The list of changed files, `tool.files` | `weaver-trace-Spec` 3; the contract 3, 5; `weaver-coordinator-gate-contract` 2; `weaver-link-Spec` |
| SHC-7 | 7 | The limit on all memory | `weaver-admin-Spec` 6.1; the contract 4, 10; `weaver-types-Spec` 2, 4.2 |
| SHC-8 | 8 | bash | the contract 2, 8; `weaver-types-Spec` 2, 2.2; `weaver-admin-Spec` 4, 9; the build scripts |
| SHC-9 | 9 | The shell leaves the gate | `weaver-gate-PRD` 2, 7, 10; `weaver-gate-Spec` 2, 8, 8.1; `weaver-coordinator-Spec` 2.2; `weaver-admin-Spec` 6.1, 12; `weaver-internal-Spec` 2 |
| SHC-10 | 10 | The files are written behind | `weaver-state-Spec` 3.1; `weaver-coordinator-state-contract` 2; the contract |
| SHC-11 | 11 | The folders the operator lists | `weaver-types-Spec` 2; `weaver-admin-Spec` 4, 6; the contract 6, 8 |

Parts 2 to 7 are one stack. Parts 8 and 9 are the second, with a live trial between
them. **Part 10 follows part 9 at once, before part 11, and no agent that a person
relies on elects these tools before part 10 is in** (the planning seat's word of
2026-12-30). Until then a crash takes such an agent back to its last save point (section
5.6).

## 1. The names

**SHC-1.** Part 2 changes names and no behaviour.

| What | Today | Then |
| --- | --- | --- |
| Crate and program | `weaver-runner` | `weaver-shell-con` |
| Account | `weaver-<agent>-runner` | `weaver-<agent>-shellcon` |
| Socket | `runner/runner.sock` | `shell-con/shell-con.sock` |
| Cgroup | `runner/`, with `serve/` and `request/` | `shell-con/`, with the same two |
| Folder in the territory | `runner/` | `shell-con/` |
| Log | `runner.log` | `shell-con.log` |
| Declaration | `[runner]` | `[shell-con]` |
| Keys of the agent's root | `runner-binary`, `runner-interpreter` | `shell-con-binary`, `python-interpreter` |
| Grant | `RunnerGrant`, `runner` | `ShellConGrant`, `shell_con` |
| The gate's words | `runner_unreachable`, `runner_untrusted`, `runner_lost` | `shell_con_unreachable`, `shell_con_untrusted`, `shell_con_lost` |
| The `load` event's member | `runner` | `shell_con` |
| SELinux | `weaver_runner_t`, `weaver_runner_exec_t` | `weaver_shellcon_t`, `weaver_shellcon_exec_t` |

- **The account has no second hyphen** in its last word. With one, the longest agent
  name would make a name of 33 characters, and Linux takes 32.
- **`-shellcon` joins the names no agent may end in**, in place of `-runner`, for the
  reason `weaver-admin-Spec` section 4 gives.
- **The loop's runner keeps its name.** `runner.py` and "the loop's runner" are another
  thing, so no replacement is made without reading the line.
- **Old records keep the old words.** No build writes `runner` on `load` any more, and
  the member stays readable, since a member is never retired (`weaver-trace-Spec`
  section 3).
- **`[runner]` in a declaration refuses by name**, and so does an agent whose territory
  holds the old folder. An agent with tools is made new, once, after part 9. No old
  folder's files are carried over. An agent without tools needs nothing: admin passes
  over the two old keys in its root.

## 2. The call goes through as it came

**SHC-2.** The gate stops knowing what a tool is.

### 2.1 What stays in the gate, and what moves

| The gate's work today | Then |
| --- | --- |
| It dials, judges the peer's uid, holds the call's time and sends the cancel | stays |
| It refuses a tool that the grant's `tools` leaves out | stays. The names are opaque to it |
| It ends a lost shell-con whole before it answers | stays. A dead shell-con cannot say that nothing of its own still runs |
| It turns the arguments into a request, and knows three names | moves to shell-con |
| It cuts an answer to its room | moves to shell-con |

### 2.2 The request

One request in place of two:

```json
{"call":{"id":"0123456789abcdef","tool":"run_python","arguments":"{\"code\":\"print(2)\"}","timeout_ms":30000}}
```

- **`arguments` is the string of the model's call**, byte for byte as the harness handed
  it to the gate. shell-con parses it.
- **The arguments do not change**: `code` for `run_python`, `path` and `content` for
  `write_file`, `command` for `bash` (SHC-8). Each is a string and is required, and no
  other member is taken. A member that stands twice refuses.
- **`refused` gains two words.** `tool_unknown`: shell-con has no config of that name.
  `arguments_refused`: the arguments are not one object of that tool's members.
- **The content of `write_file` is text**, so `base64` goes from the request.
- **`code-bytes` and `file-bytes` go, with `code_too_large` and `file_too_large`.** One
  call is one message of at most 65,536 bytes (`weaver-coordinator-gate-contract`
  section 2), so neither bound's default can be reached. The tools' text goes on saying
  60,000 bytes and what an escaped character costs.
- **The request line is at most 66,560 bytes**: the message's bound and 1,024 for this
  seam's own members. It is fixed and derives from no key.

### 2.3 The answer, and its cut

**shell-con is told the number**, the declaration's `tool-answer-bytes`, at its start,
and every answer it sends fits it as `weaver-coordinator-gate-contract` section 2
counts. The arithmetic is steps 1 to 6 of `weaver-gate-Spec` section 8.2, moved and not
changed, the 100 bytes of the harness's own words included.

- **stdout keeps its start and stderr keeps its end, from the pipe on.** The drain keeps
  the first bytes of stdout and the last bytes of stderr, each up to the number. Today
  it keeps the first 1 MiB of both, so the last line of a longer stderr is lost before
  the cut is made.
- **`capture-bytes` goes**, since nothing past the number was ever handed on.
- **`stderr_dropped_before` goes.** All that stderr loses then stood before the text
  that is kept, so `stderr_dropped` says it alone. `stdout_dropped` stays. Each counts
  the program's own bytes.
- **A stream is judged plain or `_base64` on the bytes that are kept**, after at most 3
  bytes of a character cut in two are dropped at the cut's edge.
- **`path_dropped` and `detail_dropped` stay**, and shell-con writes them.
- **The gate reads an answer line of at most the number and 1,024 bytes.** A longer
  line, or an object that does not fit the room as the gate counts it, is out of shape:
  a loss (the contract, section 7). The gate shortens nothing of another's.
- **The gate still reads the line's shape**: one member that names the kind, the call's
  `id`, no key twice, a `word` or a `by`. It hands the object on as it came.
- **Two numbers are in two crates that share no code**: the least answer, 1,024, and the
  100 bytes of the harness's words. A test in `deploy/test_plans.py` reads both sources
  and compares them.

### 2.4 The grant

```rust
pub struct ShellConGrant {
    pub tools: Vec<ToolName>,
    pub socket: PathBuf,
    pub uid: u32,
    pub clock_max_seconds: u64,
    pub answer_bytes: u64,
    pub python: Option<PythonIdentity>, // interpreter, tree_sha256: SHC-3
    pub bash: Option<BashIdentity>,     // bash_sha256, busybox_sha256: SHC-8
}
```

The gate uses the first three and `answer_bytes`. The last two are the record's, copied
to `load`, so that a score names the programs it ran on. A config added later adds
nothing to the gate.

## 3. A config

**SHC-3.** A config is what shell-con needs to know of one tool that runs a program. It
is code in the crate. The declaration elects it by the tool's name and sets its limits,
and no declaration names a program to run.

| A config says | `run_python` | `bash` (SHC-8) |
| --- | --- | --- |
| The files it may start | the interpreter and the ELF loader | bash and busybox |
| What it may read beside the work places | the interpreter's tree, and each library of its closure | the folder of command names |
| How the arguments become a command | the code in a file, `-I` | `--noprofile --norc -c <command>` |
| Its variables | the contract's four | the same four, with its own `PATH` |
| Its limits | `[shell-con.python]` | `[shell-con.bash]` |

`write_file` runs no program and has no config.

- **Only an elected config's files must stand.** An agent with bash alone needs no
  Python tree: the start's check of the tree and its closure (`weaver-shell-con-Spec`
  section 4, step 7) is made where `run_python` is elected, and `--interpreter` is on
  the argument vector only there. An agent with `write_file` alone needs neither.
- **shell-con's own domain grants what its elected configs need, and a request's domain
  what its one config needs.** So bash cannot start Python, and Python cannot start
  bash. They share the folder.
- **The declaration has one table for shell-con and one for each config:**

| Table | Keys |
| --- | --- |
| `[shell-con]` | `clock-max-seconds`, `tmp-bytes`, `shm-bytes`, `folder-bytes`, `folder-files`, `store-bytes` (SHC-4), `memory-bytes` (SHC-7) |
| `[shell-con.python]`, `[shell-con.bash]` | `address-space-bytes`, `processes`, `open-files`, `file-size-bytes`, with the ranges and defaults of today |

- A table whose tool `tool-set` does not elect refuses `BadValue` naming the table, as
  `[runner]` does today.
- **The program's child changes its own SELinux domain** to `weaver_shell_t`, before it
  arms the signal that ends it with its parent, since the kernel clears that signal at
  an exec that changes the domain. It is the function the gate's shell has. shell-con
  stays in `weaver_shellcon_t`. So the policy too, and not Landlock alone, can hold a
  program away from shell-con's socket and its store.

## 4. The folder in memory

**SHC-4.** While the agent runs, the folder lives in memory. It is `/run/work`, as
today, and it is the home of the shell-con account's programs.

- **Admin's start step mounts it**, in shell-con's own mount namespace: a tmpfs, `0700`
  the account's, `noexec,nosuid,nodev,noswap`, with `size=` `folder-bytes` and
  `nr_inodes=` `folder-files` and one. **A mount that is refused refuses the load**
  `BoundaryUnverified`, `noswap` included: without it the kernel may write the folder to
  a swap drive. The mount took `noswap` on kernel 7.3.4 as root (measured on
  2026-12-29).
- **The limit needs no quota of a drive.** `create-agent.sh` no longer asks for a drive
  with project quotas, and admin sets none. The range of `folder-bytes` comes down to 64
  MiB to 64 GiB, and that of `folder-files` to 1,000 to 1,000,000. The defaults stay 4
  GiB and 100,000. A folder that is full answers a write as today, `folder_full`.
- **The kernel drops the folder with the last process that can see it**: at the run's
  end, or where shell-con dies (section 5.4).
- **`/tmp` and `/dev/shm` do not change.** Each is emptied after every call.

**The store is where the folder is saved.** It is `shell-con/` in the agent's territory,
on the state drive, the account's, `0700`, and it stands in shell-con's namespace at
`/run/store`.

- **No program reaches it.** A request's domain grants nothing beneath `/run/store`, as
  it grants nothing beneath `/run/serve`. No other account of the agent reaches it.
- **It holds two folders.** `files/` holds each content once, under its own SHA-256.
  `lists/` holds the lists, each under the SHA-256 of its bytes.
- **`store-bytes` is the most it may hold**, 16 GiB by default, 64 MiB to 1 TiB, and at
  least `folder-bytes`, else the parse refuses. shell-con counts it, which holds, since
  no program writes there. shell-con also leaves 2 GiB of the drive free, so that the
  state member's own save point, at most 1 GiB, always finds room.
- **The card's cache is no part of the folder**, and nothing of it is ever saved.
  Neither is `/tmp`.

**A list is the whole folder in text**, its lines sorted by path, and one folder has one
text:

```text
# weaver files 1
folder<TAB>-<TAB><mode><TAB>-<TAB><time><TAB><path>
file<TAB><sha256><TAB><mode><TAB><bytes><TAB><time><TAB><path>
link<TAB><target><TAB>-<TAB>-<TAB><time><TAB><path>
```

- A path is relative to the folder. In a path and in a link's target, `%` and every byte
  that is not printable ASCII is written `%XX`. So a name that is not text has one
  spelling too.
- `<time>` is the last change in nanoseconds. It is kept because build tools compare
  times.
- **Not kept:** a FIFO, a socket and a device, which are counted as `skipped`, and
  extended attributes. Two names of one file come back as two files.

## 5. The save, and the return

**SHC-5.** State and files are saved together and come back together, or neither does.

### 5.1 The exchanges

On the gate's seam with shell-con, one request beside `call`:

```json
{"save":{"id":"0123456789abcdef","timeout_ms":120000}}
{"saved":{"id":"0123456789abcdef","list":"<64 hex>","files":812,"bytes":7340032,"skipped":0}}
```

and one that is sent once, before any call:

```json
{"lay":{"id":"0123456789abcdef","list":"<64 hex>","timeout_ms":120000}}
{"laid":{"id":"0123456789abcdef","files":812,"bytes":7340032}}
```

A failure of either answers `errored`. The words: `store_full`, `store_failed`,
`list_missing`, `list_damaged` (the list or a content it names is absent, or its bytes
do not have its SHA), `folder_full` (the list does not fit today's limits), and
`time_out`. **A `call` before the `lay` refuses `not_laid`.** A second `lay` refuses.

On the coordinator loop's seam with the gate:

- **The raise carries `files`**, the SHA of the list to lay, or `null` for an empty
  folder, beside the grant of shell-con. The gate has the folder laid before it binds
  its own socket, so nobody is admitted to an agent whose files are not there. A failure
  is the raise's refusal, `BoundaryUnverified` with shell-con's word, and the load rolls
  back.
- **A seventh exchange, save the files**, opened by the coordinator loop with no call
  open: from a raised gate, a draining one or a lowered one. A lowered gate's process
  stands until its channel closes, so an unload that stopped can try again. It answers
  `FilesSaved` with the list's SHA and its counts, or a refusal with the word.

### 5.2 A save point

The order, for `save-point` at rest and for the leave alike:

1. The coordinator loop asks the gate to save the files. At a leave this follows the
   lower. Where no call has run since the folder was laid or last saved, it does not
   ask: the list it holds still stands.
2. It asks the state member for its save point (`snapshot`), and the ask names the list,
   `files`.
3. The state member writes `files` into the save point's stamp, which takes the format's
   version 3. The stamp is under the save point's own SHA, the list is under the SHA the
   stamp names, and each content is under the SHA the list names. So one SHA says all of
   it. A save point of version 2 is still read, and names no files.
4. The `save_point` event carries `files` too, and so does admin's line in the manifest.

**The `load` event names the list that the load lays**, `files`, copied from what the
state member answered at `restored`, and `null` where there is none. It is written
before the raise, so a load whose lay fails has named what it could not lay.

**What shell-con does at a save**, with no program running:

1. It reads every file again and takes its SHA. Time and size do not show every change
   in memory: a file changed through a memory map keeps both (measured on 2026-12-29).
2. It writes each content that the store does not hold under a name of its own, and
   syncs them all.
3. It gives each its SHA as its name, and syncs the folder.
4. It writes the list the same way, and answers.

A save cut short therefore leaves contents that no list names, and never a list that
names a content that is not there. **It holds the agent for as long as it takes.** On
2026-12-29, with 100,000 files, a first save took 6.7 s for files of 4 KB and 13.1 s for
4 GiB in all. A later one with 100 changed files took 1.4 s and 3.5 s.

**A run without a gate keeps the list it was loaded with.** An install and a series of
installs change no file, so their save point names the same `files` as the one they
began from.

### 5.3 The time

`FILES_BOUND_MS` is 120,000, the bound the state member's save point has. **The leave's
bound is 270 seconds for an agent that elects a tool of shell-con's, and 150 for every
other**, one function of the floor that admin and the coordinator loop both call. The
whole of a forced unload is then 352 seconds and not 232. The wait for the raise's
answer grows by the same 120.

**So whoever waits for a verb waits longer.** For such an agent `save-point`, `load` and
`unload` may each take 120 seconds more than today, and **`force-unload` at most 352
seconds**. admin-con's 960 seconds for a verb hold all of them. Weaver Web's server
waits for each of them too, with a bound of its own, and must raise it before the first
such agent is made.

### 5.4 When it fails

| What fails | What happens |
| --- | --- |
| The save, at `save-point` | the verb refuses `SavePointNotTaken` naming `files` and the word. The state member is not asked. The agent goes on |
| The save, at a graceful unload | the same refusal, and the unload stops there (`weaver-admin-Spec` section 3.0, S9). The operator tries again, or forces |
| The save, at a forced unload | the unload goes on and takes no save point of either, and the record says so, as it does today for the state alone |
| The state member's save point, after the files' | as today. The list stays in the store, and a later load that finds no save point naming it removes it |
| The lay, at a load | the load refuses, naming the list. The operator names another save point |
| shell-con dies during a run | the folder is gone. The gate ends what is left, answers the open call `shell_con_lost`, and exits. The run ends with no save point (below) |

The last row replaces "every later call is answered `runner_unreachable`" (the contract,
section 7, step 4). An agent whose files are gone must not go on and save a state that
remembers them. The gate learns of the death at the next call or the next save. A save
that meets it fails, and the gate then exits in the same way.

**It also differs from another death of the gate.** After one of those the run stands
with no gate, and a later unload still takes a save point (`weaver-admin-Spec` section
3.0, the table of deaths). Here the worker ends service, as it does where `tools/` will
not empty, and the run unwinds to S8b. In a leave that is under way the leave turns
forced and takes no save point.

**The person sees why, by one word in each place: `shell_con_lost`.**

| Where | What stands there |
| --- | --- |
| The trace, where a call was open | `tool.call.completed`, `errored`, its `detail` opening with `shell_con_lost` |
| The trace, always | a `fault` of case `organ_death_observed`, whose account has `organ` `gate` and in `last_word` the gate's own last line, `{"fault":"shell_con_lost"}`. A turn in flight closes `Stopped` with the reason `fault`. No `unload` follows |
| `save-point`, where the save met it | `SavePointNotTaken` naming `files` and `shell_con_lost` |
| `unload`, where the save met it | the outcome of a forced leave, naming the same |
| `show` | `InTransition` while a process of the run still stands, then `Unloaded` |
| The next `load` | loads from the last save point, with its files, and says `no-clean-unload` as today |

`show` keeps no reason, since an agent that is down has none to tell. So Weaver Web
takes its words from the `fault`: the program that holds the agent's files ended, the
run ended with it, and the next load goes back to the last save point.

### 5.5 A store that fills

**It is seen before the save that fails.** `show`'s facts of a loaded agent gain
`files`, as shell-con counted at the lay or at the last save, whichever came later:

```json
{"files":{"list":"<64 hex>","folder":7340032,"store":9663676416,"limit":17179869184,"room":7516192768}}
```

- `folder` is what the folder held then, `store` what the store holds, and `limit` is
  `store-bytes`.
- **`room` is what one more save may add**: the least of `limit` less `store`, and the
  drive's free bytes less the 2 GiB that stay free. Every count is in bytes.
- **Where `room` is less than `folder`, a save may fail**, since a program may have
  rewritten every file. With SHC-6 shell-con knows after each call what the next save
  would add, and `files` gains it as `next`. A save fails where `next` is over `room`.
- `list` is `null` before the first save. An agent without these tools has no `files`.
- The person's way out is a larger `store-bytes`, or fewer files in the folder. Until
  the write-behind's rule stands no save point goes, and the store only grows.

### 5.6 After a crash

**State and files go back together to the last turn that both have safely on the
drive.** Until SHC-10 the files are on the drive at a save point alone. **So for an
agent that elects a tool of shell-con's, admin does not have the changes file landed**
(`weaver-state-Spec` section 3.1): `land` is false, and both go back to the last save
point. The turns since then stay on the trace, and `load` says `no-clean-unload` as it
does today. An agent without these tools loses nothing by this and goes on as today.

**A save point that the operator names brings its files with it.** What lies in the
folder now is dropped, as state's changes are.

### 5.7 What leaves the store

**Admin hands shell-con the lists to keep**: a file `keep` in the socket's folder,
root's and read only, one SHA in each line. Admin writes it at each load from the
manifest, after it has published what the state member's room still held, so a save
point recovered there keeps its files. After the folder is laid, shell-con removes each
list that `keep` does not name and each content that no list left names. It does so too
before a save would answer `store_full`. **Every list saved in this run stays**,
whatever `keep` says, since `keep` is older than it. Admin itself opens none of these
files: they are what the agent's programs wrote. The rule for which save points stay is
the write-behind's (`weaver-admin-Spec` section 4), and until it stands the manifest
only grows, and the store with it, up to its limit.

**A save point is then more than one file.** Whoever copies one to another machine
copies its list and its contents too. A copy without them is found at the lay.

### 5.8 The states

| State | The folder | The store |
| --- | --- | --- |
| W0, not laid | empty | holds the lists of the save points |
| W1, equal | as list L says | holds L whole |
| W2, ahead | changed since L | holds L whole |
| W3, saving | no program runs | L whole, and contents of the next list |
| W4, gone | dropped with shell-con | holds L whole |

| From | Event | Who causes it | To |
| --- | --- | --- | --- |
| W0 | `lay` of a list, or of none | the gate, at its raise | W1 |
| W0 | the lay fails | the store | W4, the load refused |
| W1, W2 | a call ends | the gate | W2, or W1 where no file changed |
| W1, W2 | `save` | the gate, on the coordinator loop's word | W3 |
| W3 | the list is synced and in place | shell-con | W1, on the new list |
| W3 | the save fails | the store | W2, the store holds L |
| any | shell-con, the agent or the machine dies | a crash | W4 |
| W4 | the next load | admin | W0 |

**The invariants:**

- **W-I1.** No published save point names a list the store does not hold whole.
- **W-I2.** No save point holds a state whose files are of another moment.
- **W-I3.** No program runs while the folder is saved or laid.
- **W-I4.** No dialer is admitted and no call runs before the folder is laid.
- **W-I5.** No account but shell-con's opens a content of the store.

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
  `null` elsewhere. A path is spelled as in section 4.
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
| SHC-1 | A declaration with `[runner]` refuses by name. An agent name that ends in `-shellcon` refuses. The longest agent name gives an account name Linux takes |
| SHC-2 | The arguments reach shell-con byte for byte. A name the grant lacks is not dialled. The cut's tests of today, moved. The last line of a stderr of 16 MiB is kept. The gate takes an answer one byte too long as a loss |
| SHC-3 | An agent with `bash` or `write_file` alone starts with no Python tree. Python cannot start bash, nor bash Python |
| SHC-4 | A program finds nothing at `/run/store`. A file past `folder-bytes` answers `folder_full`. The mount's options are read back in the live session |
| SHC-5 | Save, lay, and compare every entry of the list. Each row of section 5.4. After shell-con's death each place names `shell_con_lost`, and no save point is published. `show` gives a `room` that a save larger than it then fails on. A kill at each step of a save leaves the last list whole. A list saved in this run outlives a full store. A flipped byte in a content refuses the load. An install keeps `files` |
| SHC-6 | A file changed through a memory map, with its time set back, is listed. 1,000 changes give `left_out` and the digest of all. The line stands before the answer's, with its `exchange` |
| SHC-7 | A program that takes more than the limit is `killed` `by` `memory`, and shell-con serves the next call |
| SHC-8 | M1 to M14's questions put to bash. The commands compiled in are the list. No `ash` |
| SHC-9 | No process under the agent's account is a program that a call started |
| SHC-10 | A kill at each step of the writer, then a load: state and files are of one turn |
| SHC-11 | Each refusal. A write into a `read` folder fails |

**Live, on the test machine:** the mounts, the memory limit under root's scope, a save
on ext4 and XFS, bash's trial, and the same kill as in the trial of 2026-12-30.
