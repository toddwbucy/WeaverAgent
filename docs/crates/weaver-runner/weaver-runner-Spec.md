# weaver-runner - Spec

**Status:** DRAFT, for review. It authorizes no code until it merges.

**Date filed:** 2026-12-19
**Document ID:** `weaver-runner-Spec`
**Parent:** `weaver-runner-PRD`
**Seam:** `weaver-gate-runner-contract`
**Editorial:** Per the Working Rules.

---

## 0. What this document is

The representation and enforcement decisions for `weaver-runner`, read beside its
charter and `weaver-gate-runner-contract`. **The contract is the authority on every
fact of the seam**: the channel, the requests and answers, the bounds, the folder, the
failures, the account, the layers and the state table. This document cites it by
section, and says what the contract leaves to the crate: the crate's shape, the
argument vector's parse, the interpreter's tree and how the runner finds it, the start
checks and their words, the serve loop, how each request is carried out, and the
instruments. Where the two seem to differ, the contract holds and this document is
wrong.

## 1. The crate

**One library and one binary, `weaver-runner`.** The library holds every module and
the binary's `main` only parses the vector and calls it, so the integration tests drive
the same code the binary runs. Tests live in `src/<module>/tests.rs` and under
`tests/`, never inline.

**No `weaver-*` dependency** (`weaver-runner-PRD` section 3). The normal dependencies
are exactly three, each already in the workspace's lock:

- `serde_json`, for the request and answer lines;
- `nix` 0.31, with the features `socket`, `fs`, `process`, `user`, `poll`, `signal`
  and `resource`, for the OS calls the standard library does not give;
- `sha2` 0.10, for `write_file`'s `sha256` (contract section 3).

Base64 is the crate's own, standard alphabet with padding, encode and a strict decode,
copied from `weaver-types`' private pair (`src/wire.rs`) and taking no edge to it.
`tests/manifest.rs` pins the three, the absence of every `weaver-*` crate from the
resolved tree, and the two targets.

**The raw system calls, each a stated exception to "no raw `libc`"**, made by number
through `nix`'s re-exported `libc` because `nix` 0.31 has no wrapper:
`landlock_create_ruleset`, `landlock_add_rule` and `landlock_restrict_self`, as the
shell's are (`weaver-gate-Spec` section 1), and `openat2`, for `write_file`'s resolution
beneath the folder (section 7). No other call is made by number.

**The confinement mechanism is a copy** of the gate's (`crates/weaver-gate/src/tools/
confine.rs`): the Landlock structures and the three calls, the ABI query, `allow`,
`open_judged` and `add_rule`, copied as written, as the loop launcher's copy is. The
filter and the rules are the runner's own. The three copies are #865, accepted on
2026-12-19 until the repository's layout is rethought; a fix to the mechanism in one
copy is checked against the other two in the same act.

**The architecture is x86-64's alone.** The filter names x86-64's architecture word and
refuses every other (contract section 8.3), so a build for another architecture fails
at compile time rather than offering a runner whose every call its filter ends.

## 2. The argument vector

Admin's start step renders the vector from the validated declaration and the root's
installed values (`weaver-admin-Spec` section 6, item 3). The runner parses it whole
before anything else, and any fault writes the word `vector` in place of `ready` and
exits 2 (section 4):

| Flag | Value | Range |
| --- | --- | --- |
| `--code-bytes` | the code bound | 1024 to 4194304 |
| `--file-bytes` | the file bound | 1024 to 12582912 |
| `--clock-max-seconds` | the clock's maximum | 1 to 3600 |
| `--address-space-bytes` | `RLIMIT_AS` | 268435456 to 68719476736 |
| `--processes` | `RLIMIT_NPROC` | 16 to 4096 |
| `--open-files` | `RLIMIT_NOFILE` | 64 to 65536 |
| `--file-size-bytes` | `RLIMIT_FSIZE` | 1048576 to 17179869184 |
| `--capture-bytes` | the capture bound | 65536 to 16777216 |
| `--interpreter` | the pinned interpreter's file | an absolute path, section 3 |
| `--agent-uid` | the uid the runner admits | a decimal uid other than 0 and the runner's own |

Each flag appears exactly once, as `--flag value` in two arguments, and its value is
decimal ASCII with no sign, no leading zero and no space. A missing, repeated or
unknown flag, a value out of its range, or a stray argument is a fault. The ranges are
`weaver-types-Spec` section 2's, so a vector admin rendered from a valid declaration
always parses. The derived bounds are computed here, never passed: the request line,
six times the code bound or four thirds of the file bound, whichever is larger, and 64
KiB (contract section 4).

## 3. The interpreter's tree

**The tree is `<prefix>/lib/weaver-runner-python/`**,
`/opt/weaver/lib/weaver-runner-python/` under the stack's default prefix, and the
interpreter is its `bin/python3.10`, the root's `runner-interpreter`
(`weaver-admin-Spec` section 9). The runner takes the
tree as the parent of the interpreter's directory, which must be named `bin`, and
refuses `vector` otherwise. The tree is root's, every directory `0755`, every file
`0755` or `0644`, nothing group- or other-writable.

**It is built once, off the run box, and carried** (the planning seat's answer of
2026-12-19): WeaverTrain builds CPython 3.10.22 with the baseline's lock and its five
source packages (contract section 9) for the tree's path, and hands it as a tar file
and a manifest. Nothing is downloaded or built on the run box. The runner act's R3.8
is the install that lays a carried tree and judges it against its manifest.

**The manifest** is `<prefix>/lib/weaver-runner-python.manifest`, beside the tree,
and its sha256 is the tree's identity, as a carry set's manifest is the set's
(`deploy/carry_set.py`). It is ASCII text, three header lines and then one row per
entry of the tree, tab-separated, sorted by path in C order:

```text
# weaver runner interpreter 1
# python 3.10.22
# lock <sha256 of the baseline's lock file, 64 lowercase hex>
dir<TAB>-<TAB>0755<TAB><path>
file<TAB><sha256><TAB><0755|0644><TAB><path>
link<TAB><target><TAB>-<TAB><path>
```

- A path is relative to the tree, its components joined by `/`, each neither empty
  nor `.` nor `..`, in printable ASCII (space allowed, tab not). The tree's root is
  not a row.
- A file's sha256 is 64 lowercase hex over its bytes.
- A link's target is relative and resolves inside the tree, through no link that
  leaves it, to an entry the manifest names. No target is absolute.
- Nothing else stands in the tree: no device, FIFO, socket, hard link or empty name.

The tar file holds the same entries relative to the tree, with no owner the install
keeps: the install lays every entry root's. An install refuses unless the laid tree's
rows, read again, equal the manifest's exactly, so an extra, missing or changed entry
refuses.

**The closure file** is `<prefix>/lib/weaver-runner-python.closure`, written by the
install on the run box, since it names the run box's own files. It lists every file
outside the tree that the interpreter and the tree's extension modules load, one row
each, tab-separated, sorted by path:

```text
# weaver runner closure 1
exec<TAB><absolute path>
read<TAB><absolute path>
```

- Exactly one `exec` row, the ELF loader the interpreter names (`PT_INTERP`).
- One `read` row per shared library outside the tree, each a regular file named by its
  canonical path, never a directory and never a library root (contract section 8.3).
- Root's, `0644`. The runner reads it before its domain (section 4) and grants each row
  file by file, and the acceptance test of contract section 9 is the proof the closure
  is whole: a library left out fails its import.

## 4. The start

In this order, each before the next, and none after the first `ready`. A failure writes
its word in place of `ready` on standard output, one line, a line to `runner.log`
naming the step and the system's error, and exits 2. Admin reads the word and refuses
the load (`weaver-admin-Spec` section 6, item 4).

| Step | What is checked or done | Word on failure |
| --- | --- | --- |
| 1 | the vector parses (section 2) | `vector` |
| 2 | the Landlock ABI, by `landlock_create_ruleset` with the version flag, is 9 or later | `landlock_abi` |
| 3 | `/proc/self/status`: `CapInh`, `CapPrm`, `CapEff`, `CapBnd` and `CapAmb` are each zero | `capabilities` |
| 4 | `PR_GET_SECUREBITS` reads `SECBIT_NOROOT`, `SECBIT_NO_CAP_AMBIENT_RAISE` and the three locks set, and `SECBIT_KEEP_CAPS` clear | `secure_bits` |
| 5 | `/proc/self/cgroup`'s unified line names a path ending `/runner/serve`; the parent `runner/` and its `request/` open `O_DIRECTORY` beneath `/sys/fs/cgroup`, each judged `cgroup2` by `fstatfs`; `request/cgroup.events` reads `populated 0` | `cgroup` |
| 6 | `/proc/self/oom_score_adj` takes `1000` | `oom_score` |
| 7 | the tree, the interpreter and every closure row open with no link followed at the last component, each judged as section 3 says | `closure` |
| 8 | `/run/work`, `/tmp`, `/dev/shm`, `/run/serve`, `/dev/null` and `/dev/urandom` open, each the kind it must be | `folder` |
| 9 | the runner's own domain (contract section 8.2), its rules built from the descriptors steps 5, 7 and 8 opened, restricts the runner | `domain` |
| 10 | `/run/serve/runner.sock` binds under a umask of `0117`, so mode `0660` and, by the directory's set-group-id bit, the agent's group; then `listen` | `bind` |
| 11 | `ready` and a newline on standard output, which then closes | - |

Steps 3 to 6 read and write beneath `/proc`, which the domain of step 9 then denies, so
nothing after reaches `/proc`. The descriptors of steps 5, 7 and 8 are held for the
runner's life, close-on-exec, and every later open is `openat` beneath one of them.

**`runner.log`**, the runner's standard error (`weaver-admin-Spec` section 8), takes
one line at the start, `weaver-runner: start abi=<n> pid=<pid>` after step 11 or
`weaver-runner: refused <word>: <reason>` at a failure, and one at the end,
`weaver-runner: end <reason>`, where the reason is `stopping`, `containment` or a
system error. Each line is ASCII and at most 4096 bytes. Nothing is written per
request, so no request grows it.

## 5. The serve loop

**One thread, one `poll`** over the listener, the connection it serves, the request's
two pipes and status pipe, the request cgroup's `cgroup.events` (whose change raises
`POLLPRI`) and a `signalfd` holding `SIGTERM`, its timeout the nearest deadline. The
states are the contract's, R0 to R4 (contract section 11), and this section says how
each event is met.

- **A connection is judged by `SO_PEERCRED` before a byte is read or written.** A uid
  other than `--agent-uid` is closed with nothing sent (I6). An admitted connection
  arriving while one is served (R1 to R3) is answered `busy` and closed, the state
  unchanged, its answer carrying `id` `null`.
- **R1 reads at most one request line**, bounded by the derived request bound, with 10
  seconds from the accept. The line is parsed whole (section 8); a fault answers
  `refused` with its word.
- **R2 is a `run_python`** (section 6); a `write_file` is carried out in R1 and goes to
  R4 (section 7).
- **R4 sends the one answer line and closes**, then R0.
- **Every descriptor the loop makes is close-on-exec from its creation** (`accept4`,
  `pipe2`, `openat` with `O_CLOEXEC`), so no request inherits one by accident; the
  child's own step 6 closes the rest (contract section 8.3).

**`SIGTERM`** (contract section 11, the unload): a `run_python` in R2 is ended as a
cancel `by` `unload` would end it and answered `killed` `unload`; a connection in R1
is answered `refused` `stopping`; the runner writes its end line, closes its listener
and exits 0. A `write_file` under way finishes or meets its clock first, since a write
is not cut part way (contract section 5).

**The exit statuses**: 0 after `SIGTERM`, 1 where a request cannot be contained (R3, the
kill not written or the cgroup not empty within 15 seconds), 2 at a start check. The
runner never exits with an answer owed that it could have given.

## 6. `run_python`

1. The code is written to `/tmp/.weaver-request.py`, `openat` beneath `/tmp`'s
   descriptor with `O_CREAT|O_EXCL|O_NOFOLLOW`, mode `0600`. A name that stands, or a
   write that fails, answers `errored` `start_failed` (contract section 2.1).
2. Three pipes are made, `O_CLOEXEC`: standard output, standard error and the status
   pipe. The child is spawned with the standard library's `Command`: the interpreter,
   `-I` and the code's path; standard input `/dev/null`; its working folder
   `/run/work`; its environment cleared and set to the contract's four variables
   (contract section 8.3, environment).
3. **The child's `pre_exec` takes contract section 8.3's steps 1 to 9 in order.** Every
   step is `nix`'s or a raw call on a descriptor opened before the fork, and allocates
   nothing. The Landlock ruleset and the seccomp program are built in the parent before
   the fork, so the child only restricts and loads. A step that fails writes one byte
   to the status pipe, `c` for step 2 (the cgroup) and `l` for steps 3 to 9, and the
   spawn fails; the runner answers `errored` `cgroup_failed` or `layer_failed`, after
   killing `request/` as at every end. A spawn that fails with no byte written is the
   exec's, and answers `errored` `start_failed`.
4. **While it runs**, both pipes are read without blocking, each kept up to the
   capture bound and the rest counted as dropped (contract section 3). The clock is the
   request's `timeout_ms` from the spawn.
5. **Every end kills `request/` whole before the answer** (contract section 3): the
   leader's exit, the clock, a cancel, the gate's close and `SIGTERM` alike. The runner
   writes `request/cgroup.kill`, waits within 15 seconds for `cgroup.events` to read
   `populated 0`, reaps the leader, reads both pipes to their end, removes every entry
   beneath `/tmp` and `/dev/shm` (`unlinkat` beneath their descriptors, no link
   followed), and only then answers. A kill not written, or a cgroup not empty within
   the 15 seconds, exits 1 with the request unanswered (I2, I7).
6. **The answer**: the leader's own exit is `result` with `exit`, or with `signal` where
   a signal of its own ended it (`WIFSIGNALED` with no kill of the runner's before it);
   the clock is `killed` `clock`; a cancel is `killed` with its `by`; the gate's close
   gets no answer. `wall_ms` is the spawn to the leader's end, in whole milliseconds.

**A cancel line** (contract section 5) is read in R2 only. One naming the request's
`id` and a `by` of `cancel` or `unload` brings the clock forward; any other line, a
second line, or a cancel that crosses the answer is dropped.

## 7. `write_file`

1. The path is judged by its grammar (contract section 2.2) before any call, and
   `path_refused` answers a path out of it. The bytes are decoded by the strict base64
   of section 1, and `file_too_large` answers past the file bound.
2. Each component but the last is resolved beneath `/run/work`'s descriptor by
   `openat2` with `RESOLVE_BENEATH|RESOLVE_NO_SYMLINKS|RESOLVE_NO_MAGICLINKS` and
   `O_DIRECTORY`; a missing one is made by `mkdirat`, mode `0755`, and resolved again.
   A component that stands as a file answers `path_refused`.
3. The bytes go to a temporary `.weaver-write-<id>` in the last folder,
   `O_CREAT|O_EXCL`, mode `0644` by `fchmod`, written in pieces of at most 1 MiB with
   the clock read before each, then `fsync`, then `renameat` over the last
   component. Where the last component stands as a folder, the rename refuses and
   `path_refused` answers.
4. `EDQUOT` from any call answers `refused` `folder_full`; any other failure answers
   `errored` `write_failed`. Either way the temporary is removed and the path stands as
   it was. The clock reached before the rename removes the temporary and answers
   `killed` `clock`. A `result` follows the rename alone, carrying the path, the byte
   count and the sha256 of the bytes written.

## 8. The lines

**A request line** is one JSON object with exactly one member, `run_python` or
`write_file`, whose value is an object with exactly the members contract section 2
names, no other, each of its type: `id` 16 lowercase hex; `timeout_ms` an integer from
1 to the clock's maximum in milliseconds; `code` a string; `path` a string;
`base64` a string. Anything else answers `refused` `request_malformed`, with the `id`
where it reads and `null` where it does not. Duplicate keys are malformed: the parse
reads the raw object and refuses a key it meets twice, since `serde_json` keeps the
last.

**An answer line** is the contract's (section 3), written compactly, ASCII, ending in
one newline. A captured stream crosses as the plain member where its kept bytes are
valid UTF-8 with no control character but tab, line feed and carriage return, and as
the `_base64` member otherwise, never both. `detail` is at most 1024 bytes of ASCII,
the runner's own text and never a byte of the request's.

## 9. What is enforced, and by which instrument

Every behaviour below is a test, watched to fail when the property is removed (apex
section 11). **The cgroup suites are instruments**: they need a delegated cgroup, so
they are `#[ignore]`d and run as

```text
systemd-run --user --scope -p Delegate=yes \
    cargo test -p weaver-runner --locked -- --ignored
```

as the gate's shell suites are, each in a scratch `runner/` with `serve/` and
`request/` beneath the scope, and outside a delegated scope they fail naming why, never
passing by skip. The tests that need no cgroup are plain tests.

| Claim | Instrument | Perturbation |
| --- | --- | --- |
| The edges: three dependencies, no `weaver-*`, two targets | `tests/manifest.rs` | a `weaver-types` line, a fourth dependency, a second binary, each failing |
| The vector parses exactly (section 2) | plain tests over every flag's edges, a repeat, an unknown flag, a stray argument | a range check dropped |
| Each start check refuses with its word (section 4) | plain tests with each fact stood in; the ABI against the kernel's own answer | each check dropped in turn |
| Admission by uid (I6) | a plain test, a peer of another uid in a user namespace closing with nothing read | the check dropped |
| `busy`, `request_late`, every `refused` word | plain tests through the in-tree client | each judgment dropped |
| No answer before the request's cgroup is empty (I2) | an instrument: a program that forks a sleeper and exits; the answer arrives after `populated 0` | the kill dropped |
| The clock, the cancel and `SIGTERM` end the request `killed` with the right `by` | instruments | each end's kill dropped |
| A request cannot leave `request/` or reach `/run/serve`, `/proc` or the cgroup filesystem | instruments: the request tries each | the Landlock step dropped |
| No network socket; `AF_UNIX` works; no namespace | instruments: `socket(AF_INET)`, `socketpair(AF_UNIX)`, `unshare`, a remount of `/run/work` with execute | the filter dropped; with it dropped the remount is still refused (contract section 8.3) |
| The rlimits hold, soft and hard | instruments: a request reads its own limits and raises one | a limit dropped |
| `/tmp` and `/dev/shm` are empty after every request | instruments | the emptying dropped |
| `write_file` is whole or not at all, follows no link, refuses its grammar | plain tests against a scratch folder | the rename replaced by a write in place; `RESOLVE_NO_SYMLINKS` dropped |
| `folder_full` on `EDQUOT` | the live session (R3.9), on the test machine's project quota | - |
| The interpreter's tree and closure are whole | the contract's section 9 acceptance test, in the live session | - |

## 10. Open elections

- **The pathname-socket grant** (`LANDLOCK_ACCESS_FS_RESOLVE_UNIX`) is measured in the
  live session, as contract section 8.3 says. The first measurement on this VM's kernel
  (2026-12-19) read Landlock ABI 11.
- **The contract's two open questions** (section 10) are open here too.
