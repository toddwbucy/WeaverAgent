# weaver-shell-con - Spec

**Status:** MERGED. In `main` and the source of truth.

**Date filed:** 2026-12-19
**Document ID:** `weaver-shell-con-Spec`
**Parent:** `weaver-shell-con-PRD`
**Seam:** `weaver-gate-shell-con-contract`
**Editorial:** Per the Working Rules.
**Landing PR:** #858

---

## 0. What this document is

The representation and enforcement decisions for `weaver-shell-con`, read beside its
charter and `weaver-gate-shell-con-contract`. **The contract is the authority on every
fact of the seam**: the channel, the requests and answers, the bounds, the folder, the
failures, the account, the layers and the state table. This document cites it by
section, and says what the contract leaves to the crate: the crate's shape, the
argument vector's parse, the interpreter's tree and how shell-con finds it, the start
checks and their words, the serve loop, how each request is carried out, and the
instruments. Where the two seem to differ, the contract holds and this document is
wrong.

**Specified, not yet built:** `weaver-shell-con-amendment` changes this crate's
programs, part by part.

## 1. The crate

**One library and one binary, `weaver-shell-con`.** The library holds every module and
the binary's `main` only parses the vector and calls it, so the integration tests drive
the same code the binary runs. Tests live in `src/<module>/tests.rs` and under
`tests/`, never inline. **The instruments live in `src/<module>/tests.rs`**: the
`cfg(test)` `Layout` constructor of section 9 is reachable from the crate's own unit
tests alone, so `tests/` holds only what drives the built binary or reads the manifest.

**No `weaver-*` dependency** (`weaver-shell-con-PRD` section 3). The normal dependencies
are exactly three, each already in the workspace's lock:

- `serde_json`, for the request and answer lines.
- `nix` 0.31, with the features `socket`, `fs`, `dir`, `process`, `user`, `poll`,
  `signal` and `resource`, for the OS calls the standard library does not give
  (`dir` for the emptying's listing of a folder through its descriptor, section 6).
- `sha2` 0.10, for `write_file`'s `sha256` (contract section 3).

Base64 is the crate's own, standard alphabet with padding, encode and a strict decode,
copied from `weaver-types`' private pair (`src/wire.rs`) and taking no edge to it.
`tests/manifest.rs` pins the three, the absence of every `weaver-*` crate from the
resolved tree, and the two targets.

**The raw system calls, each a stated exception to "no raw `libc`"**, made by number
through `nix`'s re-exported `libc` because `nix` 0.31 has no wrapper:
`landlock_create_ruleset`, `landlock_add_rule` and `landlock_restrict_self`, as the
shell's are (`weaver-gate-Spec` section 1); `close_range` with
`CLOSE_RANGE_CLOEXEC`, for the request's descriptors (section 6); `lsm_set_self_attr`,
for the program's SELinux domain (section 6); and `fchmodat2` with `AT_EMPTY_PATH`, for
the mode of a folder or file the store opens up, reached through its descriptor, the
folder itself included (section 11). No other call is made by number. `openat2`, for
`write_file`'s resolution beneath the folder (section 7), the cgroup's beneath
`/sys/fs/cgroup` (section 4) and the store's beneath the folder (section 11), is `nix`'s
own wrapper.

**The confinement mechanism is a copy** of the gate's (`crates/weaver-gate/src/tools/
confine.rs`): the Landlock structures and the three calls, the ABI query, `allow`,
`open_judged` and `add_rule`, copied as written, as the loop launcher's copy is. The
filter and the rules are shell-con's own. The three copies are #865, accepted on
2026-12-19 until the repository's layout is rethought; a fix to the mechanism in one
copy is checked against the other two in the same act.

**The architecture is x86-64's alone.** The filter names x86-64's architecture word and
refuses every other (contract section 8.3), so a build for another architecture fails
at compile time rather than offering a shell-con whose every call its filter ends.

## 2. The argument vector

Admin's start step renders the vector from the validated declaration and the root's
installed values (`weaver-admin-Spec` section 6, item 3). shell-con parses it whole
before anything else, and any fault writes the word `vector` in place of `ready` and
exits 2 (section 4):

| Flag | Value | Range |
| --- | --- | --- |
| `--clock-max-seconds` | the clock's maximum | 1 to 3600 |
| `--answer-bytes` | the declaration's `tool-answer-bytes` | 1024 to 61440 |
| `--store-bytes` | the most the store may hold | 67108864 to 1099511627776 |
| `--tools` | the shell-con tools the declaration elects | one or more of `run_python`, `bash` and `write_file`, comma-separated, each once |
| `--python-address-space-bytes` | `RLIMIT_AS` of a `run_python` | 268435456 to 68719476736 |
| `--python-processes` | its `RLIMIT_NPROC` | 16 to 4096 |
| `--python-open-files` | its `RLIMIT_NOFILE` | 64 to 65536 |
| `--python-file-size-bytes` | its `RLIMIT_FSIZE` | 1048576 to 17179869184 |
| `--interpreter` | the pinned interpreter's file | exactly `<prefix>/lib/weaver-shell-con-python/bin/python3.10` (section 3) |
| `--bash-address-space-bytes` | `RLIMIT_AS` of a `bash` | 268435456 to 68719476736 |
| `--bash-processes` | its `RLIMIT_NPROC` | 16 to 4096 |
| `--bash-open-files` | its `RLIMIT_NOFILE` | 64 to 65536 |
| `--bash-file-size-bytes` | its `RLIMIT_FSIZE` | 1048576 to 17179869184 |
| `--bash` | the shell's file | exactly `<prefix>/lib/weaver-shell-con-bash/bash` |
| `--busybox` | the file of its commands | exactly `<prefix>/lib/weaver-shell-con-bash/busybox` |
| `--agent-uid` | the uid shell-con admits | a decimal uid other than 0 and shell-con's own |

Each flag is given as `--flag value` in two arguments, at most once. **The five flags of
`run_python`'s config, the four `--python-` limits and `--interpreter`, stand all or
none**: all where `--tools` holds `run_python`, none where it does not. **So do the six
of `bash`'s**, the four `--bash-` limits, `--bash` and `--busybox`, with `bash`. A path
other than the fixed one is a fault that names its flag. **Built in the crate, not yet
elected by anything**: admin renders no vector that holds `bash`. Every other flag is
given once. Every value but `--tools`' names and the three paths is decimal ASCII with
no sign, no leading zero and no space. A missing, repeated or unknown flag, a value out
of its range, or a stray argument is a fault, and the log line names the flag. The
ranges are `weaver-types-Spec` section 2's, so a vector admin rendered from a valid
declaration always parses. The request line's bound is the constant 66,560 and derives
from no flag (contract section 4).

## 3. The interpreter's tree

**The tree is `<prefix>/lib/weaver-shell-con-python/`**,
`/opt/weaver/lib/weaver-shell-con-python/` under the stack's default prefix, and the
interpreter is its `bin/python3.10`, the root's `python-interpreter`
(`weaver-admin-Spec` section 9). **The tree's path is fixed, never derived from the
key.** `<prefix>` is shell-con's own: its binary is `<prefix>/bin/weaver-shell-con`,
read from `/proc/self/exe` at step 1 of section 4. An `--interpreter` other than
`<prefix>/lib/weaver-shell-con-python/bin/python3.10` exactly refuses `vector`, so a
misset key such as `/usr/bin/python3.10` never makes a library root the tree. A binary
replaced after its exec reads as its path with ` (deleted)` appended, which fails the
`/bin/weaver-shell-con` suffix and refuses `vector` too. `/proc/self/exe` is the
kernel's canonical path, so admin compares the two keys' canonical paths, not their
spellings (`weaver-admin-Spec` section 9). The tree is root's, every directory `0755`,
every file `0755` or `0644`, nothing group- or other-writable.

**It is built once, off the run box, and carried** (the planning seat's answer of
2026-12-19): WeaverTrain builds CPython 3.10.22 with the baseline's lock and its five
source packages (contract section 9) for the tree's path, and hands it as a tar file
and a manifest. Nothing is downloaded or built on the run box. The shell-con act's R3.8
is the install that lays a carried tree and judges it against its manifest.

**The manifest** is `<prefix>/lib/weaver-shell-con-python.manifest`, beside the tree,
and its sha256 is the tree's identity, as a carry set's manifest is the set's
(`deploy/carry_set.py`). It is ASCII text, three header lines and then one row per
entry of the tree, tab-separated, sorted by path in C order:

```text
# weaver shell-con interpreter 1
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

The tar file holds the same entries relative to the tree. **The install (R3.8) judges
the tar file before it extracts a byte**, since a carried tar file could write outside
the tree, or change a file outside it through a hard link. **The tar file is read once,
from one copy, by one parser**, so a file changed between the check and the extraction,
or two tools reading a long name two ways, cannot split what is checked from what is
laid. The install is `deploy/shell_con_tree.py install PREFIX TAR TAR_SHA256 MANIFEST
MANIFEST_SHA256`, which refuses unless it runs as root. `TAR_SHA256` and
`MANIFEST_SHA256` are the two sha256s the carry names for the tar file and the
manifest, and the second is the tree's identity. Each refusal exits 1 with one
`REFUSED:` line. **It takes `<prefix>/lib/`'s lock first** (`flock`) and holds it to
its end, so a second install while one runs refuses. **A staging folder or temporary
an earlier run left refuses the install, named**, and the install removes none of
them: a run killed between steps 6 and 7 leaves the only copy of the tree that stood in
its staging folder, so the operator reads what is there before removing it. In this
order, as root:

1. **The carried tar file is copied into an empty staging folder** beside the tree's
   place, made root's and `0700` by the install, and the copy's sha256 must equal
   `TAR_SHA256`. Nothing reads the carried file again. The manifest is read once, and
   its sha256 must equal `MANIFEST_SHA256` before it is parsed.
2. **The copy is parsed once into one member list**, and every member of that list is
   checked against the manifest: its name is a row's path, in the path grammar above;
   its type is the row's (`dir`, `file` or `link`, with the row's target), and a
   directory's or a file's mode is the row's; it is no hard link, device, FIFO or other
   type; and no link member stands at a path that is a
   prefix of another member's, so nothing is extracted through a link. Every row has
   exactly one member. A member out of these refuses.
3. **The same member list is extracted from the same copy** into a `tree` folder in the
   staging folder, with no owner kept (every entry root's) and no set-user-id,
   set-group-id or sticky bit kept. Where the install uses Python's `tarfile`, the
   extraction also passes `filter='data'`, a second layer under the check of step 2.
   That filter leaves each directory its default mode, so the install then sets every
   `dir` row, `0755` by the grammar, and the tree's root to `0755`.
4. **The staged tree is read again and checked against the manifest**, no link
   followed: its rows equal the manifest's exactly, every file's sha256 included, so an
   extra, missing or changed entry refuses, and so does an entry that is not root's or
   a file that is a hard link.
5. **The new manifest is written first**, as a temporary beside the manifest's place,
   whole and synced, before anything standing moves, and so is the closure file below,
   computed from the staged tree.
6. **The staged tree reaches the drive, and is put in place.** `syncfs` on the
   staging folder's filesystem comes first, so a power cut after the renames never
   leaves a placed tree of lost or empty files, which shell-con, judging the tree's
   shape alone, would start. With no tree standing, `renameat` moves it to the tree's
   path. With one standing, `renameat2` with `RENAME_EXCHANGE` swaps the two in one
   step, since a rename onto a standing folder fails, and the old tree is then in the
   staging folder.
7. **The temporary manifest is renamed over the old one**, straight after the swap,
   and then the temporary closure over the old closure, and `<prefix>/lib/` is synced.
   Where anything ends the install between the swap and the last rename (a failed
   rename, an output closed early, an interrupt), `RENAME_EXCHANGE` swaps the old tree
   back, or, with none having stood, `renameat` moves the new tree back into the
   staging folder. Whether the swap happened is read off the folders, not a flag, so
   an interrupt between two steps cannot mislead it. A file this step already
   replaced is restored from a link to the old one, taken in the staging folder before
   step 6, or removed where none stood. So the tree, its manifest and its closure
   never disagree. Only then is the staging folder removed, with the old tree in it;
   an interrupt is raised again once all this is done. **SIGINT, SIGTERM and SIGHUP
   are held from the swap to the end of the install, past the line that says its
   outcome**, so a signal lands only once the tree and its files agree and the
   outcome is said: a held SIGTERM ends the process after the refusal or the success
   is printed, never in its place. A SIGKILL in that window, which no process can
   hold, leaves the staging folder with the old tree in it, and the next install
   refuses, naming it. **Until then a load runs the new tree under the old manifest**,
   and the record names the old manifest's digest, since a start judges the tree's
   shape alone.

The install runs in the stack's install window, with every agent unloaded, so no
shell-con starts between steps 6 and 7. No stack script calls it yet: the call lands
with the carry set that holds the tree, and until then the operator runs it from a
root shell in that window. A refusal at any step removes the staging folder, which is
made new under a name of its own, and the temporaries, and leaves any standing tree,
manifest and closure as they were. Where step 7's put-back fails too, the staging
folder may hold the only copy of what stood, so it is kept, nothing there is removed,
and the refusal says what stands where: which tree is at the tree's path, and which
manifest and closure, with the kept copy of each that was replaced. A staging folder
or temporary the clean-up cannot remove is named after the outcome, never in its
place.

**shell-con checks the tree's shape at each start, not its bytes** (section 4, step 7):
it reads the manifest whole and takes its sha256, checks the tree's root, which has no
row, as a directory, root's, `0755`, and checks `bin` and `bin/python3.10` against their
rows, each by type, owner root and mode. The sha256 of every file is the install's to
check, not each start's. The manifest's sha256 is written in `shell-con.log`'s start
line, and the grant carries it with the raise (`weaver-types-Spec` section 2), so the
record names the tree every call of the run ran on.

**The closure file** is `<prefix>/lib/weaver-shell-con-python.closure`, written by the
install on the run box, since it names the run box's own files. It lists every file
outside the tree that the interpreter and the tree's extension modules load, one row
each, tab-separated, sorted by path:

```text
# weaver shell-con closure 1
exec<TAB><absolute path>
read<TAB><absolute path>
```

- **The install computes it** by walking `DT_NEEDED` transitively, from the roots the
  next item names, each name resolved as the run box's loader resolves it, in glibc's
  order: an object already loaded under that name or soname; where the needing file has
  no `RUNPATH`, its `RPATH`, then each loading object's `RPATH` up to the interpreter;
  the needing file's `RUNPATH`; the loader's cache (`/etc/ld.so.cache`, glibc's format,
  the entries of the interpreter's machine); its default folders. A `RUNPATH`, an empty
  one too, shuts out the `RPATH` of the file that carries it. A name with a slash is a
  path, opened with no search. `$ORIGIN`, in such a name and in a search folder alike,
  is the folder of the file that carries it, as the placed tree will hold it. A search
  folder offers a name where it, or one of its `glibc-hwcaps` folders, holds a 64-bit
  little-endian ELF file of the interpreter's machine, and the loader passes over any
  other file. **The walk is made once for each level of CPU that has a `glibc-hwcaps`
  folder, and once for the rest, and the rows of all are joined**: the loader takes the
  highest variant that its CPU runs, and each variant finds its own needs its own way. A
  library found inside the tree is walked and named in no row.
  The interpreter and every file it reaches are of one machine, x86_64 or aarch64. A
  name it cannot resolve, and an ELF file it cannot read, refuse the install. **So does
  one ELF file of another machine, or a 32-bit one, anywhere in the tree**, a test
  fixture inside a package included, since every ELF file in the tree is read: the tree
  is built for one machine, and such a file is removed when the tree is built, not
  passed over here.
- **A path leads where the kernel would lead it once the tree is placed.** The walk
  follows a needed name with a slash, a search folder, a `glibc-hwcaps` folder, a cache
  entry and the interpreter's `PT_INTERP` one component at a time, each link where it
  stands, and reads every component inside the tree's place in the staged tree, by
  whichever way the path came there. So a `..` is the parent of the folder reached,
  never of the one the text spells: after a link to a folder the two differ, and the
  text alone could name a library the loader would not open. A path through a missing
  folder, through a file, or past forty links leads nowhere. A relative path leads
  nowhere too, a needed name with a slash and a search folder alike, and so does an
  empty search folder, since glibc reads each in the process's working folder, which is
  no part of the tree. A loader inside the tree refuses.
- **`$ORIGIN` and `${ORIGIN}` are the only tokens a tree may carry.** Any other `$` in a
  `DT_NEEDED` name, an `RPATH` or a `RUNPATH`, of a file of the tree or of a library
  the walk reaches, refuses the install, naming the file, the token and the text that
  holds it. That is `$LIB` and `$PLATFORM`, which glibc expands by the box, and a token
  glibc does not know, which it leaves as it stands. It refuses though the library is
  found in an earlier folder, or the path is an `RPATH` a `RUNPATH` shuts out: one
  rule, and the builder of the tree can meet it. A token ends as glibc ends it, so
  `$ORIGINAL` is no `$ORIGIN` and refuses.
- **A library is walked from the files that need it, with their chain**, as the loader
  reaches it: a package's extension module lends its `RPATH` to the libraries the
  package carries, which may name no path of their own. The walks run in this order:
  1. The interpreter's own load set.
  2. Each ELF file no other file of the tree needs, as a `dlopen` from the interpreter
     over that set, each such walk on its own. A library two of them reach must
     resolve in each.
  3. Each ELF file none of those walks reached, as a `dlopen` in the same way: two
     files that need only each other, or a file whose needers all found its name
     elsewhere. The files are listed before the first of them is walked, so none is
     excused by another's walk.

  A file is needed where another file's `DT_NEEDED` name, its last component where it
  holds a slash, is the file's name or its `DT_SONAME`. That match decides only which
  walk comes first. It resolves nothing: a name is never taken as found because a file
  of the tree bears it, and a file no walk of items 1 and 2 reached, though its name
  matched, is walked by item 3. So every need of every ELF file in the tree is resolved
  in one walk at least, or the install refuses. The rows and the refusal do not depend
  on the order the folders are read in.
- **The names that do not resolve refuse the install together**, in one line, once the
  last walk has ended: each file and the name it needs, each pair once, sorted by the
  file and then the name. A walk that meets such a name goes on over the file's other
  needs, so no miss hides another. The line is never cut, however many pairs it names,
  and no closure is written where it names one. A needed name or a file's path that is
  empty, or holds a space or a control character, is written quoted and escaped, so it
  neither breaks the line nor passes for a second pair. Every other refusal ends the
  install where it is met. **A pair may be another's consequence**: a library a walk
  missed was lent no path, so it is walked alone by item 3 and its own needs may be
  named though its module's path would serve them, and a name that library would have
  loaded may be named for a file after it. Such a pair goes when the first is mended.
- **Every line the installer prints quotes the paths in it the same way**, the closure's
  refusals and all others: the prefix, `lib/`, the carried files, the tree's entries,
  the staging folder and what an earlier run left. A folder's name can hold a line
  break, and a refusal is one line.
- **Where the walk differs from glibc**, each a named limit:
  - A search folder that is empty or relative is passed over, and the search goes on.
    Where the process's working folder holds the library, glibc opens that one.
  - A library the tree carries and a file of the tree needs is not also walked as a
    `dlopen` of its own. A program that opens such a library directly, before any
    module that lends it a path, may meet the loader's own refusal, or a library of the
    box no row names, which the request's domain refuses.
  - A file that needs a library some other module has loaded already, with no path to it
    and no `DT_NEEDED` joining the two, refuses the install, though the program's own
    order of imports would serve it.
  - `$ORIGIN` is the folder of the canonical path the walk reached a library by. glibc
    takes the folder of the path it opened, which differs where the library was
    reached through a link.
  - A `dlopen` an extension module makes is walked as if from the interpreter. Where
    the interpreter's `libpython` is a shared library and the call is its, glibc
    searches `libpython`'s `RPATH` too.
  - A name that only a `glibc-hwcaps` variant offers, in every folder and the cache, is
    taken as found. On a CPU below that variant's level the file does not load.
  - A file's `DF_1_NODEFLIB` flag is not read. glibc searches no default folder for a
    file that carries it.
  The acceptance test of contract section 9 is the proof of the closure over each.
- Exactly one `exec` row, the ELF loader the interpreter names (`PT_INTERP`).
- One `read` row per shared library outside the tree, each a regular file named by its
  canonical path, never a directory and never a library root (contract section 8.3).
- Root's, `0644`. shell-con reads it before its domain (section 4) and grants each row
  file by file, and the acceptance test of contract section 9 is the proof the closure
  is whole: a library left out fails its import.
- **A library loaded later by `dlopen`**, named by no `DT_NEEDED`, is not in the
  closure. Its load is refused by the request's domain at its first use, and the
  program meets that as the library's error. The acceptance test shows which, if any,
  the benchmarks need.

**`bash`'s two files are `<prefix>/lib/weaver-shell-con-bash/bash` and `busybox` beside
it**, each static, so that no loader is among the files a command may start. They have
no manifest and no closure. Start step 7 judges each as it judges the interpreter's file
(`src/tree.rs`): opened with no link followed at its last component, a regular file,
root's, not writable by group or others, and executable by every account. shell-con
reads each whole through the descriptor it judged, at most 64 MiB, and takes its SHA-256
for the start line. The same descriptor is what the domains grant.

## 4. The start

In this order, each before the next, and none after the first `ready`. A failure writes
its word in place of `ready` on standard output, one line, a line to `shell-con.log`
naming the step and the system's error, and exits 2. Admin reads the word and refuses
the load (`weaver-admin-Spec` section 6, item 4).

| Step | What is checked or done | Word on failure |
| --- | --- | --- |
| 1 | the vector parses (section 2), and `--interpreter`, where given, is the fixed path under `/proc/self/exe`'s prefix (section 3) | `vector` |
| 2 | the Landlock ABI, by `landlock_create_ruleset` with the version flag, is 9 or later | `landlock_abi` |
| 3 | `/proc/self/status`: `CapInh`, `CapPrm`, `CapEff`, `CapBnd` and `CapAmb` are each zero | `capabilities` |
| 4 | `PR_GET_SECUREBITS` reads `SECBIT_NOROOT`, `SECBIT_NO_CAP_AMBIENT_RAISE` and the three locks set, and `SECBIT_KEEP_CAPS` clear | `secure_bits` |
| 5 | `/proc/self/cgroup`'s unified line names a path ending `/shell-con/serve`; the parent `shell-con/` and its `request/` open `O_DIRECTORY` beneath `/sys/fs/cgroup`, each judged `cgroup2` by `fstatfs`; `request/cgroup.events` reads `populated 0`; `request/memory.events` opens and its `oom_kill` line reads | `cgroup` |
| 6 | `/proc/self/oom_score_adj` takes `1000` and then `500`, each read back, and is held open (contract section 8.2) | `oom_score` |
| 7 | for each config the vector holds, and no other. `run_python`'s: the manifest reads whole; the tree's root is a directory, root's, `0755`, and `bin` and `bin/python3.10` match their rows (section 3); the closure file and every row of it open with no link followed at the last component, each judged as section 3 says. `bash`'s: each of its two files judged and hashed (section 3) | `closure` |
| 8 | `/run/work`, `/tmp`, `/dev/shm`, `/run/serve`, `/dev/null` and `/dev/urandom` open, each the kind it must be; and where `bash` is elected, and not otherwise, `/run/bin`, the folder of command names, opens as a folder | `folder` |
| 9 | the store: descriptor 3 is a folder and `Store::open` takes it (section 11), and `/run/serve/keep` opens as a regular file and is read, at most 64 MiB | `store` |
| 10 | shell-con's own domain (contract section 8.2, and what section 5 adds), its rules built from the descriptors steps 5, 7, 8 and 9 opened, restricts shell-con | `domain` |
| 11 | a `shell-con.sock` that stands as a socket from an earlier load is removed, and one that stands as another kind of file refuses; `/run/serve/shell-con.sock` binds, is made `0660` by `fchmodat` beneath the folder's descriptor, and takes the agent's group by the directory's set-group-id bit; then `listen`. A connect before the `listen` is refused, so nothing meets the socket at the bind's mode, and the umask, which is the whole process's, is not changed | `bind` |
| 12 | `ready` and a newline on standard output, which then closes | - |

Steps 3 to 6 read and write beneath `/proc`, which the domain of step 10 then denies,
so nothing after reaches `/proc`. `keep` is read at step 9, since no domain grants a
read of it. The descriptors of steps 5, 7, 8 and 9 are held for the
shell-con's life, close-on-exec, and every later open is `openat` beneath one of them.

**Every word refuses the load `BoundaryUnverified`, naming the word**
(`weaver-admin-Spec` section 6, item 4). shell-con is part of the boundary the load
stands, so no word is a new refusal case. Admin knows the eleven words; any other line
is a line out of shape:

| Word | What it means | Admin's refusal | What `admin.log` names |
| --- | --- | --- | --- |
| `vector` | the vector admin rendered, or the interpreter's path, is not what this shell-con reads | `BoundaryUnverified` | shell-con's vector |
| `landlock_abi` | the kernel's Landlock is below ABI 9 | `BoundaryUnverified` | the Landlock check, with the ABI read |
| `capabilities` | a capability set is not empty | `BoundaryUnverified` | the capability check |
| `secure_bits` | the secure bits are not those of contract section 8.1 | `BoundaryUnverified` | the secure-bits check |
| `cgroup` | shell-con is not in `serve/`, `request/` is not empty, or its `memory.events` does not read | `BoundaryUnverified` | the cgroup check |
| `oom_score` | `oom_score_adj` would not take 1000 or 500 | `BoundaryUnverified` | the shortage standing |
| `closure` | the interpreter's tree, manifest or closure, or a file of `bash`'s, is out of shape | `BoundaryUnverified` | the interpreter's install |
| `folder` | a folder of the namespace is missing or of the wrong kind | `BoundaryUnverified` | shell-con's namespace |
| `store` | the store or `keep` does not open | `BoundaryUnverified` | shell-con's store |
| `domain` | shell-con's own Landlock domain could not be made | `BoundaryUnverified` | shell-con's domain |
| `bind` | the socket could not be bound or listened on | `BoundaryUnverified` | shell-con's socket |

**`shell-con.log`**, shell-con's standard error (`weaver-admin-Spec` section 8), takes
one line at the start, `weaver-shell-con: start abi=<n> pid=<pid> tree=<manifest
sha256>` after step 12, with no `tree=` where `run_python` is not elected, and with
`bash=<sha256> busybox=<sha256>` after it where `bash` is, or `weaver-shell-con: refused
<word>: <reason>` at a failure, and one at the end, `weaver-shell-con: end <reason>`,
where the reason is `stopping`, `containment` or a system error. Each line is ASCII and
at most 4096 bytes. A request that succeeds writes nothing. A tidying that removes
nothing and a facts file that cannot be written each write one line (section 5).

## 5. The serve loop

**One thread, one `poll`** over the listener, the connection it serves, the request's
two pipes, the request cgroup's `cgroup.events` (whose change raises `POLLPRI`) and a
`signalfd` holding `SIGTERM`, its timeout the nearest deadline. **While a request runs,
the timeout is at most 10 milliseconds**, and at each wake a `waitpid` with `WNOHANG`
reads whether the leader has ended, since no descriptor of the loop's marks a child's
end; `wall_ms` is therefore within 10 milliseconds of the leader's end. The status pipe
is read once, after a spawn that failed (section 6). `SIGTERM` is blocked from the
start's first step, so an unload that follows `ready` at once meets the `signalfd`.
The states are the contract's, R0 to R4 (contract section 11), and this section says
how each event is met.

- **A connection is judged by `SO_PEERCRED` before a byte is read or written.** A uid
  other than `--agent-uid` is closed with nothing sent (I6). An admitted connection
  arriving while one is served (R1 to R3) is answered `busy` and closed, the state
  unchanged, its answer carrying `id` `null`.
- **R1 reads at most one request line**, with 10 seconds from the accept. A line that
  passes the request bound before its newline answers `refused`
  `request_too_large`, the rest unread, and no complete line in the 10 seconds answers
  `request_late`. The line is parsed whole (section 8); a fault answers `refused` with
  its word.
- **R2 is a program's request**, a `run_python` or a `bash` (section 6); a `write_file`
  (section 7), a `lay` and a `save` are carried out in R1 and go to R4.
- **R4 sends the one answer line and closes**, then R0. Where a program or a write ran,
  the folder is compared first and the `files` line goes before the answer line
  (section 12).
- **Every descriptor the loop makes is close-on-exec from its creation** (`accept4`,
  `pipe2`, `openat` with `O_CLOEXEC`), so no request inherits one by accident; the
  child's own step 6 marks the rest (contract section 8.3).

**`SIGTERM`** (contract section 11, the unload): a program's request in R2 is ended as a
cancel `by` `unload` would end it and answered `killed` `unload`; a connection in R1
is answered `refused` `stopping`; shell-con writes its end line, closes its listener
and exits 0. A `write_file` under way finishes or meets its clock first, since a write
is not cut part way (contract section 5).

**The `files` line and the answer line are one write**, within 10 seconds. A
program's comparison follows the kill and the emptying, and `busy` is answered
while it reads. `SIGTERM` is met after it. A request whose gate has gone is not
compared, and its changes show in the next call's list.

**The lay and the save** (contract section 2.3, `src/files.rs`). The loop serves
nothing else while either runs, and reads no cancel for either.

- **One lay, and nothing before it.** A `call` or a `save` before a lay that succeeded
  answers `refused` `not_laid`, and a lay after one answers `refused` `already_laid`. A
  lay that failed leaves shell-con not laid, and the gate ends it.
- **The lay** lays the list into `/run/work` (section 11), or nothing for `null`, writes
  the facts file and answers `laid`. Between the lay and the facts file it tidies the
  store by `keep`, within the lay's own time. No call waits for it, since a call that
  did could pass the gate's wait, which ends the run. A tidying that did not finish
  fails no lay.
- **The save** saves `/run/work`, writes the facts file and answers `saved`. **No
  program runs meanwhile** (W-I3): this one thread starts every program, and no request
  ends before `request/` reads empty, or shell-con exits (section 6, step 5). A client
  that goes away does not stop it, and a `SIGTERM` is met after its answer.
- **A full store is answered only after the tidying** removed what it could and the save
  was tried once more, within the same deadline.
- **`keep`** holds one SHA-256 in lowercase hex on each line, each line closed, and may
  be empty. Where a line is anything else the tidying removes nothing, and the log says
  why. A list saved or laid in this run stays whatever `keep` says.
- **The facts file** is `/run/serve/files`, one line
  `{"list":"<64 hex>"|null,"folder":n,"store":n,"limit":n,"room":n}`, counted at the lay
  or at the save. It is written under another name and renamed, `0640`. One that cannot
  be written is a line in the log and no failure of the request.
- **shell-con's own domain grants**, beyond contract section 8.2's list: reading,
  making, writing, cutting and removing files, and reading and making folders, beneath
  the store; and making and writing a file beneath `/run/serve`. A request's domain
  grants nothing beneath either.
- **The store has no path in shell-con's namespace, and must not get one.** Admin hands
  it over as descriptor 3, a detached copy of the folder. Landlock judges no `chmod`,
  `utime` or `stat`, and a program runs as shell-con's account, so under a path a
  program could close the store for every later load. It has no name to call the store
  by: `/proc` would name the held descriptor, and the kernel refuses that to a process
  of a narrower Landlock domain. The socket's folder has a path, and a `chmod` there
  costs that run alone, since admin makes the folder anew at each load.

**The exit statuses**: 0 after `SIGTERM`, 1 where a request cannot be contained (R3: the
kill not written, or the cgroup and the two mounts not empty within 15 seconds), 2 at a
start check.
shell-con never exits with an answer owed that it could have given.

## 6. `run_python` and `bash`

**A config** (contract section 8) is a value of `src/config.rs`, one constructor to
each, read by the start's domain, the request's domain and the spawn. It says the files
a request may start, what it may read, how its text reaches the program, its variables,
its four limits and which sockets its filter lets through. Outside `src/config.rs` and
the start's judgment of the files (`src/tree.rs`) no code of the crate names Python or
bash, and a test reads the sources for that. **Each elected program has its own
domain**, built from its config alone, and shell-con's own grants their union. **Built
in the crate, not yet elected by anything**: `bash`'s config.

`bash` differs from `run_python` in these, and in nothing else: its member is `command`;
a command that holds a NUL is refused `arguments_refused` at the line's parse; step 1
below writes no file, and the command itself is the last argument; its `PATH` is
`/run/bin`; and its filter refuses every socket family.

**Before step 1** the count of kills for memory is read: `oom_kill` of
`request/memory.events`, through the descriptor the start opened. Where it does not
read, the answer is `errored` `cgroup_failed` and nothing is written or spawned.

1. For a `run_python`, the code is written to `/tmp/.weaver-request.py`, `openat`
   beneath `/tmp`'s descriptor with `O_CREAT|O_EXCL|O_NOFOLLOW`, mode `0600`. A name
   that stands, or a write that fails, answers `errored` `start_failed` (contract
   section 2.1).
2. Three pipes are made, `O_CLOEXEC`: standard output, standard error and the status
   pipe. The child is spawned with the standard library's `Command`: the interpreter,
   `-I` and the code's path, or `bash`, `--noprofile`, `--norc`, `-c`, `--` and the
   command; standard input `/dev/null`; its working folder `/run/work`; its environment
   cleared and set to the contract's four variables (contract section 8.3, environment).
3. **The child's `pre_exec` takes contract section 8.3's steps 1 to 9 in order.** Every
   step is `nix`'s or a raw call on a descriptor opened before the fork, and allocates
   nothing. The Landlock ruleset and the seccomp program are built in the parent before
   the fork, so the child only restricts and loads.
   - **Step 3 leaves no signal blocked**: the child empties its own mask, and the
     shell-con's thread keeps `SIGTERM` blocked (section 5).
   - **Step 6 closes nothing**: `close_range(3, ~0, CLOSE_RANGE_CLOEXEC)` marks every
     descriptor above standard error close-on-exec, so the exec closes them. The
     Landlock ruleset step 8 restricts with, the status pipe, and the standard
     library's own pipe that carries an exec's failure back to the parent stay open
     until the exec. Standard input, output and error are already `/dev/null` and the
     two pipes, set by the standard library before `pre_exec` runs.
   - **Step 1 enters `weaver_shell_t`** (`src/selinux.rs`). shell-con reads its own
     context from `/proc/self/attr/current` at the start, before its Landlock domain,
     which grants nothing beneath `/proc`, and builds the name the child takes: its own
     user, role and level with that type. In no domain of ours it builds none. The floor
     has this change for the gate's shell and writes it through `/proc`, which this
     child cannot open, so here `lsm_set_self_attr` takes it, with no allocation.
   - A step that fails writes one byte to the status pipe, `c` for the cgroup, `d` for
     the SELinux domain and `l` for steps 2 to 9, and the spawn fails; shell-con answers
     `errored` `cgroup_failed` or `layer_failed`, after killing `request/` as at every
     end. A spawn that fails with no byte written is the exec's, and answers `errored`
     `start_failed`.
   - **Step 2 writes no byte where the parent has gone.** `PR_SET_PDEATHSIG` cannot
     fail with a valid signal, and were it to, it writes `l`. A parent that is no longer
     shell-con (`getppid` against the pid shell-con took before the fork) has no
     reader of the status pipe, so the child exits 1 with nothing written.
4. **While it runs**, both pipes are read without blocking, standard output's first
   bytes and standard error's last kept, each up to `--answer-bytes`, and the rest
   counted as dropped (contract section 3). The tail's buffer is a ring that drops from
   its front as it takes, so it never holds more than its bound and moves no byte it
   keeps. The clock is the request's `timeout_ms` from the spawn.
5. **Every end kills `request/` whole before the answer** (contract section 3): the
   leader's exit, the clock, a cancel, the gate's close and `SIGTERM` alike. shell-con
   writes `request/cgroup.kill`, waits for `cgroup.events` to read `populated 0`, reaps
   the leader, reads both pipes to their end, and removes every entry beneath `/tmp` and
   `/dev/shm`, and only then answers.
   - **The 15 seconds run from the kill's write to the end of the emptying**, so the
     emptying is inside them. The two mounts' `nr_inodes` bound what there is to empty
     (contract sections 4 and 8.1), and a hard link takes an inode as a file does.
   - **The emptying is a depth-first walk that holds two descriptors at once**:
     `openat` with `O_NOFOLLOW|O_DIRECTORY` to go down, `openat` of `..` to come back,
     stopping at the mount's root by device and inode, and `unlinkat` beneath the
     descriptor in hand. No process of the request stands to move an entry during it.
   - **Each folder is made `0700` before it is read**, so a folder the request left
     `0555` or `0000` is emptied, not a cause of shell-con's exit. shell-con is the
     folder's owner, since the request ran as its uid. `fstatat` with
     `AT_SYMLINK_NOFOLLOW` judges the entry a folder, and `fchmodat` beneath the
     parent's descriptor sets the mode; with no process of the request standing, nothing
     can swap the entry between the two. A task that tests `PermissionError` leaves just
     such a folder.
   - A kill not written, or a cgroup or a mount not empty within the 15 seconds, exits
     1 with the request unanswered (I2, I7), and the gate's loss rule takes over
     (contract section 7).
6. **The answer**: the leader's own exit is `result` with `exit`, or with `signal` where
   a signal of its own ended it (`WIFSIGNALED` with no kill of shell-con's before it);
   the clock is `killed` `clock`; a cancel is `killed` with its `by`; the gate's close
   gets no answer. **In the first case alone the count is read again**, `request/` being
   empty by then, and a count that grew answers `killed` `memory` in place of the
   `result` (contract section 3); a count that does not read there exits 1 with the
   request unanswered, as step 5 does. `wall_ms` is the spawn to the leader's end, in
   whole milliseconds.

**A cancel line** (contract section 5) is read in R2 only. One naming the request's
`id` and a `by` of `cancel` or `unload` brings the clock forward; any other line, a
second line, or a cancel that crosses the answer is dropped.

## 7. `write_file`

1. The path is judged by its grammar (contract section 2.2) before any call, and
   `path_refused` answers a path out of it. The bytes are the content's UTF-8.
2. Each component but the last is resolved beneath `/run/work`'s descriptor by
   `openat2` with `RESOLVE_BENEATH|RESOLVE_NO_SYMLINKS|RESOLVE_NO_MAGICLINKS` and
   `O_DIRECTORY`; a missing one is made by `mkdirat`, mode `0755`, and resolved again.
   A component that stands as a file answers `path_refused`.
3. The bytes go to a temporary `.weaver-write-<id>` in the last folder,
   `O_CREAT|O_EXCL`, mode `0644` by `fchmod`, written in pieces of at most 1 MiB with
   the clock read before each, then `fsync`, then `renameat` over the last
   component. Where the last component stands as a folder, the rename refuses and
   `path_refused` answers.
4. `ENOSPC` or `EDQUOT` from any call answers `refused` `folder_full`; any other failure
   answers
   `errored` `write_failed`. Either way the temporary is removed and the path stands as
   it was. The clock reached before the rename removes the temporary and answers
   `killed` `clock`. A `result` follows the rename alone, carrying the path, the byte
   count and the sha256 of the bytes written.

## 8. The lines

**A request line** is one JSON object with exactly one member, `call`, `lay` or `save`
(contract section 2). A `lay`'s value is an object with exactly `id`, `list` and
`timeout_ms`, and a `save`'s one with exactly `id` and `timeout_ms`: the `id` as a
call's, `list` 64 lowercase hex or `null`, and `timeout_ms` an integer from 1 to 120000,
a copy of `FILES_BOUND_MS`. Each is refused as a `call` is. A `call`'s value is an
object with exactly `id`, `tool`, `arguments` and `timeout_ms`:
`id` 16 lowercase hex, `tool` and `arguments` strings, `timeout_ms` present. Anything
else answers `refused` `request_malformed`, with the `id` where it reads and `null`
where it does not. Duplicate keys are malformed: the parse reads the raw object and
refuses a key it meets twice, since `serde_json` keeps the last. Then, in this order,
each with the request's `id` (contract section 3):

- a `tool` that `--tools` does not hold answers `tool_unknown`;
- `timeout_ms` not an integer from 1 to the clock's maximum in milliseconds answers
  `timeout_refused`;
- `arguments` not one JSON object of the tool's members, each once and each a string,
  answers `arguments_refused`; a lone surrogate's escape is no text and answers so;
- a `bash`'s `command` that holds a NUL answers `arguments_refused`;
- a `write_file`'s path is judged by section 7, step 1.

A line past the request bound never reaches the parse: it is `request_too_large`
(section 5).

**An answer line** is the contract's (section 3), written compactly as UTF-8, ending in
one newline. **No character but those JSON requires is escaped**: `serde_json`'s
writer escapes the quote, the backslash and the control characters, and writes every
other character as its own UTF-8 bytes. A captured stream crosses as the plain member
where its kept bytes are valid UTF-8 with no control character but tab, line feed and
carriage return, and as the `_base64` member otherwise, never both. `detail` is at most
1024 bytes of ASCII, shell-con's own text and never a byte of the request's values; a
stray argument's name is quoted in its first 64 characters, what is not printable ASCII
written `?`.

**A lay is answered `laid` and a save `saved`**, or either `errored` with the store's
word (section 11). Their objects have the room a `result` has.

**Every answer is built to its room** (the operator's approvals of 2026-12-24 and
2026-12-25). `weaver-coordinator-gate-contract` section 2 states what
`tool-answer-bytes` counts. So the object's room is that number, `--answer-bytes`, less
the string's two quotes, and for every kind but a `result` less the coordinator loop's
100 bytes, measured as the message renders the object's text. The least number, 1,024,
and the 100 are copies, since this crate links no `weaver-*` crate, and
`deploy/test_plans.py` holds them to the floor's. **Every answer that leaves goes
through one judgment**, `busy` and `stopping` among them: the line is a type whose one
constructor judges the object against its kind's room, and the channel writes nothing
else.

For an answer with streams:

1. The object is costed with each stream empty and each stream's count as the drain left
   it. What is left of the room is the streams'.
2. Each stream is sure of half of it, and takes what the other does not use.
3. **A stream that is cut pays from its own share for what its cut adds to the
   object**: the digits its count gains (step 6). A stream keeps the most whole units
   (step 5) that fit its share so charged, so no room is held for a count beyond the
   digits it is written with, and where a stream is cut the room left unused is less
   than one more unit of a stream that was cut.
4. **Stdout keeps its start and stderr keeps its end.** At the least number, 1,024, with
   both streams full, stderr keeps at least its last 300 rendered bytes, which hold a
   traceback's last line.
5. A plain stream is cut on a whole character, each charged what it takes escaped
   inside the object and again inside the message: a quote or a backslash four bytes, a
   tab, a line feed or a carriage return three, any other character its UTF-8 length. A
   `_base64` stream is cut on a group of three of its own bytes, a start of them for
   stdout and an end of them for stderr, so the kept text decodes alone. A stream's
   kind is judged on the bytes the drain keeps (contract section 3), and the cut does
   not change it.
6. **The bytes cut are added to the stream's `_dropped`**, with what the drain dropped,
   counted in the program's own bytes, and the sum saturates. Kept and dropped together
   count what the program wrote.

**An object with no stream has its one long text shortened** (contract section 3): a
`write_file`'s `result` its `path`, which keeps its end; a `refused` or an `errored` its
`detail`, which keeps its start. The text is cut on a whole character, costed as step 5
costs a plain stream's, and the member after it, `path_dropped` or `detail_dropped`,
counts the bytes gone. A text that fits is not cut and gains no count.

No number of the range leaves an answer with no line. Were one to, the channel would
close with nothing sent, which the gate takes as a loss (contract section 7).

## 9. What is enforced, and by which instrument

Every behaviour below is a test, watched to fail when the property is removed (apex
section 11). **The cgroup suites are instruments**: they need a delegated cgroup, so
they are `#[ignore]`d and run as

```text
systemd-run --user --scope -p Delegate=yes \
    cargo test -p weaver-shell-con --locked -- --ignored
```

as the gate's shell suites are, each in a scratch `shell-con/` with `serve/` and
`request/` beneath the scope, and outside a delegated scope they fail naming why, never
passing by skip. The tests that need no cgroup are plain tests.

**The instruments of `bash` run a stand-in in its place and in busybox's**, a static C
program built from `src/scratch/stand_in.c` by the machine's `gcc` with its static C
library. It takes bash's arguments and answers what the kernel lets it do. The tests run
no bash and no busybox.

**No test mounts anything or holds a privilege.** The library takes every path it
serves from one `Layout` value: the folder, the socket's folder, the two temporary
folders, `/dev/null`, `/dev/urandom`, the interpreter's tree with its manifest and
closure, and the cgroup's three directories. The binary's
`Layout` is the fixed one of section 4, built from `/run/work`, `/run/serve`, `/tmp`,
`/dev/shm` and `/proc/self/cgroup`. A test builds its own through a `cfg(test)`
constructor, as the gate's `Shell::bare` is: five scratch folders it makes beneath its
own temporary folder stand for `/run/work`, the store, `/run/serve`, `/tmp` and
`/dev/shm`, a
scratch tree with its manifest and closure, made over the machine's own interpreter,
stands for the pinned one, and the scratch cgroup for the cgroup's. The checks that
need the real namespace or the dropped credentials (steps 3, 4 and 8 of section 4, the
`nr_inodes` bound) are measured in the live session (R3.9).

| Claim | Instrument | Perturbation |
| --- | --- | --- |
| The edges: three dependencies, no `weaver-*`, two targets | `tests/manifest.rs` | a `weaver-types` line, a fourth dependency, a second binary, each failing |
| The shell's six options stand together with `bash`, in Python's ranges, at the two fixed paths, and both, either and neither program tool parse | plain tests | an option taken or defaulted, a range check or a path check dropped, one config kept alone |
| `bash` takes `command`, and a NUL in it is refused | plain tests | the member renamed, the judgment dropped |
| Each of the shell's files is judged on each fact, and its SHA-256 is its own | plain tests against a scratch folder; an instrument for the start's word | each judgment dropped, a link followed, one file judged twice |
| The folder of names is opened where `bash` is elected, and only there | an instrument | not opened; opened at every start |
| Each program's domain grants its own config alone, and shell-con serves both by turns | a plain test over the rules; an instrument in which each tries the other's files | a request's rules built from every config, the folder of names left out |
| A `bash` command is one argument, with no file beneath `/tmp`, no socket, its own variables, and each file's SHA-256 on the start line | an instrument | a file written, `AF_UNIX` let through, an option or a sum dropped |
| Each program runs under its own limits | an instrument with different numbers for the two | one given the other's |
| The filter with no socket differs from the other in `AF_UNIX`'s verdict alone | a plain test walking both | either changed |
| The vector parses exactly (section 2) | plain tests over every flag's edges, a repeat, an unknown flag, a stray argument | a range check dropped |
| Each start check refuses with its word (section 4) | plain tests for steps 1 to 5 with each fact stood in, the ABI against the kernel's own answer; instruments for steps 5 to 10, since a start passes step 5 only in a delegated cgroup | each check dropped in turn |
| Admission by uid (I6) | an instrument: the vector names another uid as the agent's, so the suite's own connection is a stranger's and closes with nothing read | the check dropped |
| `busy`, `request_late`, every `refused` word | plain tests of each judgment (section 8), and instruments through the in-tree client, since the socket stands only after step 5 | each judgment dropped |
| The arguments are read from the string as it came, and no refusal quotes a value | plain tests: quotes, a NUL's escape, 65,000 bytes, a lone surrogate, a repeated member at each level, a long stray name | the string cut short, a repeat kept, the name quoted whole |
| Every answer fits its room, whole where it can be, and one unit more would not have fitted | plain tests of each kind at the least number and at both ends of the range, and a property test over many made-up streams with a fixed seed | a byte of room held back, a count not added to, a `killed` given a `result`'s room |
| Stderr keeps its end from the pipe on, and stdout its start | a plain test feeding 16 MiB through both drains | stderr's drain keeping the first bytes |
| A cancel of a `write_file` changes nothing | an instrument: the cancel sent with the request | the bytes after a write's line judged |
| No answer before the request's cgroup is empty (I2) | an instrument: a program that forks a sleeper and exits; the answer arrives after `populated 0` | the kill dropped |
| The clock, the cancel and `SIGTERM` end the request `killed` with the right `by` | instruments | each end's kill dropped |
| A program past its memory, or whose child was, answers `killed` `memory`, the clock's word standing where it ended the program, and the next call is served | instruments, with a small limit on the scratch `request/`; the suite enables memory in its scope | the count not compared; compared against nothing; read only after a signal; allowed to replace the clock's word |
| A request cannot leave `request/` or reach `/run/serve`, `/proc` or the cgroup filesystem | instruments: the request tries each | the Landlock step dropped |
| No network socket; `AF_UNIX` works; no namespace | instruments: `socket(AF_INET)`, `socketpair(AF_UNIX)`, `unshare`; and the filter's program walked call by call in a plain test | the filter dropped |
| A remount of `/run/work` with execute is refused, with the filter and without it (contract section 8.3) | the live session (R3.9), since only the real namespace has the mount | - |
| The rlimits hold, soft and hard | instruments: a request reads its own limits and raises one | a limit dropped |
| `/tmp` and `/dev/shm` are empty after every request | instruments | the emptying dropped |
| The emptying ends within the 15 seconds at the mounts' `nr_inodes` | the live session: a request fills each mount with files, hard links and a deep chain of folders, and the answer follows within the bound | - |
| A folder left `0000` or `0555` is emptied, and the next request is served | an instrument, and the live session: a request leaves a `0000` folder holding a file, and a `0555` one | the `fchmodat` dropped |
| A failed exec answers `start_failed`, not success | an instrument with an interpreter path that exists and cannot be executed | step 6 closing every descriptor in place of marking them |
| `write_file` is whole or not at all, follows no link, refuses its grammar | plain tests against a scratch folder | the rename replaced by a write in place; `RESOLVE_NO_SYMLINKS` dropped |
| `folder_full` where the folder in memory is full | an instrument on a tmpfs of its own | `ENOSPC` answered `write_failed` |
| A new shell-con over the same store lays every entry as it was | an instrument: lay, call, save, a new shell-con, lay, save, the same list | the lay not made |
| Nothing is served before the lay, and one lay alone | an instrument | either refusal dropped, a failed lay counted |
| `keep` says which lists outlive the tidying | instruments over shell-cons in turn | the tidying dropped, or made by an empty `keep` |
| A full store is tidied and the save tried again; a bad `keep` removes nothing | plain tests of `src/files.rs` | the second try dropped, a bad line passed over |
| No program runs while the folder is saved | an instrument: a call whose child writes for ever, then a save | the request's kill and wait dropped |
| A request's domain grants nothing beneath the store or the socket's folder | a plain test over the real domains, and the walled instrument | either granted in the request's rules |
| A program cannot name the held store | the walled instrument: a `chmod` of each descriptor of shell-con by `/proc` | - |
| The facts file | a plain test and instruments | the write dropped |
| A file changed through a memory map, its time set back, is listed; a mode alone, a rename, a new time and the same bytes written again read as the contract says | plain tests of `src/picture.rs` | the old SHA kept where the size stands; the mode left out |
| A file not reached keeps its old picture, is counted and is read first next time; a walk cut short removes nothing | plain tests of `src/picture.rs` | the old picture dropped; the owed files forgotten |
| 1,000 changes give `left_out` and the digest of all, within the line's bound; a path that is not text is spelled as in a list | plain tests of `src/report.rs` | the digest over the kept alone; a path read as text |
| Every `result` and `killed` has its `files` line, and a `refused` and an `errored` none | the serve loop's instruments | the line not sent after a write; no comparison after a program |
| What a lay laid is not listed as made | an instrument | no picture made at the lay |
| The interpreter's tree and closure are whole | the contract's section 9 acceptance test, in the live session | - |

## 10. Open elections

- **The pathname-socket grant** (`LANDLOCK_ACCESS_FS_RESOLVE_UNIX`) is measured in the
  live session, as contract section 8.3 says. The first measurement on this VM's kernel
  (2026-12-19) read Landlock ABI 11.
- **The contract's two open questions** (section 10) are open here too.
- **The files of a run that plays on from a point of a trace**
  (`weaver-admin-operator-contract` section 8.21.1). Such a run has its tools off, so no
  files are laid for it and none are saved, and its `load` line names the save point's
  `files` all the same. Two questions are open for the day such a run may use tools:
  whether it sees the files of the save point or the agent's files of now, and what its
  `load` line names as `files` until then. The operator settles both before any code.

## 11. The store

The serve loop calls this (section 5). Admin's part is in `weaver-admin-Spec` sections
4, 6 and 9.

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

**Its text, letter for letter** (`src/list.rs`):

- The first line is `# weaver files 1`. Each line ends in a newline, and the lines are
  sorted by the bytes of the written path, strictly rising, so a folder stands before
  what is in it. The folder itself has no line.
- `<mode>` is four octal digits of the permission bits alone. `<time>` is a decimal of
  nanoseconds, with `-` before 1970, never `-0`, and its seconds fit 64 bits.
- `%XX` has capital digits. `%` and every byte outside `!` to `~` are written so, and
  nothing else is.
- `parse` takes only what `write` writes, so one folder has one text. Each refusal
  names its line.

**The store** (`src/store.rs`) is a `Store` over the open store folder, with `files/`,
`lists/` and the limit. `open` makes the two folders (`0700`), removes every name in
them that is not 64 lower hex digits, and counts what is held: the sum of the sizes of
the files in both. Each file is `0600`.

**A save:**

- The walk holds no recursion and no descriptor for each level. Each folder and file is
  opened beneath the folder's descriptor by its whole path with `openat2` and
  `RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS | RESOLVE_NO_MAGICLINKS`. A path over 4,095
  bytes fails the save `store_failed`, with its first 80 bytes.
- A file its owner cannot read gets the read bit for the open and its own mode back at
  once. A folder its owner cannot read or search gets those bits until all beneath it
  has been read, since each open beneath passes through it.
- Each file is read whole and its SHA taken. A content held under that SHA with that
  size is not written again. A file of a size that no held content has is new, and is
  copied while it is read. A file of a held size is read first, and read again where it
  proves new.
- The copies are synced by one `syncfs`, on a descriptor opened before the first write,
  then renamed to their SHAs, and `files/` is synced. Then the list, where it is not
  there: its copy, `fsync`, rename. Then `lists/` is synced.
- Before each write it counts: what is held and new over `limit`, or the drive's free
  bytes less the new under 2 GiB (`DRIVE_LEFT`), is `store_full`. So is a list over
  256 MiB, and `ENOSPC` or `EDQUOT` from the store. A file's size counts, holes
  included.
- On any failure what the save made goes, the list first.

**A lay** reads the list, checks its bytes against its SHA and parses it, then makes
each entry beneath the folder, which is empty, with `O_EXCL`. Each content is checked
while it is copied. The folders get their modes and times last, the deepest first.

**A block of 4,096 bytes that is all zero is left as a hole**, in the store's copy and
in the folder.

**`tidy`** removes each list that is neither kept nor saved or laid since `open`, syncs
`lists/`, then removes each content that no list left names. Where a list that stays
does not read, parse or have its SHA, it removes nothing. Where no list goes it reads
nothing, so what a save cut short left stays until a list goes or the store is full.
Past its time it stops.

**What a save costs** (measured on 2026-12-30, 100,000 files of 4 KB, btrfs, warm): 11.8
s the first time, 1.5 s where 100 files changed and 1.4 s where none did. The floor is
the reading of every file.

**A failure** is one of `store_full`, `store_failed`, `list_missing`, `list_damaged`,
`folder_full` and `time_out`, with a detail in printable ASCII of at most 300 bytes. The
deadline is read between entries and between the blocks of a file.

| Claim | Instrument | Perturbation |
| --- | --- | --- |
| One folder has one text | plain tests of each spelling refused, and 100,000 damaged texts | a judgment of `parse` dropped |
| A folder saved and laid is the same folder | a made-up folder of odd names, modes, times and kinds | a shut folder not opened up, a time not set |
| A change that keeps size and time is saved | a plain test | a content taken by size and time |
| A save cut short leaves the earlier list whole | the test binary killed at each step of a save | the list written before the contents have their names |
| A failed save leaves what was held | plain tests of each `store_full` and `time_out` | the taking back dropped |
| A damaged list or content is not laid | a flipped byte in each | a SHA's check dropped |
| A tidying reads nothing where no list goes, and stops at its time | a plain test | the early return dropped, the clock dropped |
| Nothing is removed beside a damaged list | a plain test | the damaged list passed over |

No instrument shows what a loss of power would: the syncs are held by review.

## 12. The files and the state

State and files are saved together and come back together, or neither does (the
operator's approval of 2026-12-29). This section says it across the parts of the agent.
Each part's own document says its share.

### 12.1 The exchanges

On the gate's seam with shell-con, `lay` once, before any call, and `save`
(`weaver-gate-shell-con-contract` section 2.3).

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

### 12.2 A save point

The order, for `save-point` at rest and for the leave alike:

1. The coordinator loop asks the gate to save the files. At a leave this follows the
   lower. Where no call has run since the folder was laid or last saved, it does not
   ask: the list it holds still stands.
2. It asks the state member for its save point (`snapshot`), and the ask names the list,
   `files`.
3. The state member writes `files` into the save point's stamp, of the format's version
   3. The stamp is under the save point's own SHA, the list is under the SHA the
   stamp names, and each content is under the SHA the list names. So one SHA says all of
   it. A save point of version 2 is still read, and names no files.
4. The `save_point` event carries `files` too, and so does admin's line in the manifest.

**The `load` event names the list that the load lays**, `files`, copied from what the
state member answered at `restored`, and absent where there is none. It is written
before the raise, so a load whose lay fails has named what it could not lay.

**shell-con reads every file again at a save** (section 11). Time and size do not show
every change in memory: a file changed through a memory map keeps both (measured on
2026-12-29). A save cut short leaves contents that no list names, and never a list that
names a content that is not there. **It holds the agent for as long as it takes.**

**A run without a gate keeps the list it was loaded with.** An install and a series of
installs change no file, so their save point names the same `files` as the one they
began from.

### 12.3 The time

`FILES_BOUND_MS` is 120,000, the bound the state member's save point has. **The leave's
bound is 270 seconds for an agent that elects a tool of shell-con's, and 150 for every
other**, one function of the floor that admin and the coordinator loop both call. The
whole of a forced unload is then 352 seconds, and 232 for every other. The wait for the
raise's answer is longer by the same 120.

**So whoever waits for a verb waits longer.** For such an agent `save-point`, `load` and
`unload` may each take 120 seconds more than for another, and **`force-unload` at most
352 seconds**. admin-con's 1,080 seconds for a verb hold all of them. Weaver Web's server
waits for each of them too, with a bound of its own, and must raise it before the first
such agent is made.

### 12.4 When it fails

| What fails | What happens |
| --- | --- |
| The save, at `save-point` | the verb refuses `SavePointNotTaken` naming `files` and the word. The state member is not asked. The agent goes on |
| The save, at a graceful unload | the same refusal, and the unload stops there (`weaver-admin-Spec` section 3.0, S9). The operator tries again, or forces |
| The save, at a forced unload | the unload goes on and takes no save point of either, and the record says so, as for the state alone |
| The state member's save point, after the files' | as for an agent without files. The list stays in the store, and a later load that finds no save point naming it removes it |
| The lay, at a load | the load refuses, naming the list. The operator names another save point |
| shell-con dies during a run | the folder is gone. The gate ends what is left, answers the open call `shell_con_lost`, and exits. The run ends with no save point (below) |

**On the last row:** an agent whose files are gone must not go on and save a state that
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
| The next `load` | loads from the last save point, with its files, and says `no-clean-unload` |

`show` keeps no reason, since an agent that is down has none to tell. So Weaver Web
takes its words from the `fault`: the program that holds the agent's files ended, the
run ended with it, and the next load goes back to the last save point.

### 12.5 A store that fills

**It is seen before the save that fails.** `show`'s facts of a loaded agent have
`files`, as shell-con counted at the lay or at the last save, whichever came later:

```json
{"files":{"list":"<64 hex>","folder":7340032,"store":9663676416,"limit":17179869184,"room":7516192768}}
```

- `folder` is what the folder held then, `store` what the store holds, and `limit` is
  `store-bytes`.
- **`room` is what one more save may add**: the least of `limit` less `store`, and the
  drive's free bytes less the 2 GiB that stay free. Every count is in bytes.
- **Where `room` is less than `folder`, a save may fail**, since a program may have
  rewritten every file.
- `list` is `null` before the first save of an agent that began with none. An agent
  without these tools has no `files`.
- The person's way out is a larger `store-bytes`, fewer files in the folder, or fewer
  save points kept (`weaver-admin-Spec` section 4): what a removed save point alone named
  leaves the store at the next load (section 12.7).

### 12.6 After a crash

**State and files go back together to the last turn that both have safely on the
drive.** The files are on the drive at a save point alone. **So for an agent that elects
a tool of shell-con's, or whose save point names a list, admin does not have the changes
file landed** (`weaver-admin-Spec` section 4): both go back to the last save point. The
turns since then stay on the trace, and `load` says `no-clean-unload`. Every other agent
lands its changes. `weaver-shell-con-amendment` SHC-10 is to bring the files to the last
turn too.

**A save point that the operator names brings its files with it.** What lies in the
folder now is dropped, as state's changes are.

### 12.7 What leaves the store

**Admin hands shell-con the lists to keep**: a file `keep` in the socket's folder,
root's and read only, one SHA in each line. Admin writes it at each load from the
manifest, after it has published what the state member's room still held, so a save
point recovered there keeps its files. After the folder is laid, shell-con removes each
list that `keep` does not name and each content that no list left names (section 11). It
does so too before a save would answer `store_full`. **Every list saved in this run
stays**, whatever `keep` says, since `keep` is older than it. Admin itself opens none of
these files: they are what the agent's programs wrote. **Which save points stay** is
`weaver-admin-Spec` section 4's: the newest ones and the marked ones, the others removed
at a clean unload. A list that only removed save points named leaves the store at the
next load, with each content no other list names, and does not come back.

**A save point is then more than one file.** Whoever copies one to another machine
copies its list and its contents too. A copy without them is found at the lay.

### 12.8 The states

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

## 13. The picture and the `files` line

The contract's section 3 states what crosses. This is how it is made.

**The walk** (`src/walk.rs`) is the store's (section 11), shared: every name beneath the
folder's descriptor, with no link followed. The save makes a list of what it meets and
the picture compares it.

**The picture** (`src/picture.rs`) holds each entry's kind, its mode (0 for a link), a
file's size and the SHA-256 of a file's content or of a link's target. It holds no time.
The lay makes it from the list's entries, so nothing is read for it. A lay of nothing
leaves it empty.

**After a program** every file is read again, since neither a time nor a size shows
every change. The files the last comparison did not reach are read first: in one order
alone the same files would be left out each time. Files are read until four fifths of
the time are gone, 10 seconds or 3 at an unload, and the walk goes on for the rest, so
the names behind a file not reached are still seen. A file not reached keeps its old
picture, is counted in `unread` and is owed to the next comparison. A path over 4,095
bytes is not descended and counts in `unread`. Where the walk itself does not end, a
name not seen is not taken as removed, and the log says why.

**After a write** only the written path and the folders on the way to it are looked at.

**The line** (`src/report.rs`) is built to its own room of 60,000 bytes as the message
carries it, a copy of `weaver-types`' `FILES_LINE_BOUND` that `tests/manifest.rs` holds
it to. The entries go in the order of their written paths until the next one does not
fit, and `count` and `digest` cover all of them. The two counts in the answer are part
of the object that section 8 builds to its room, so a stream gives way to them.

**The time** of a comparison is the reading of every file. On 2026-12-30 a release build
compared 100,000 files of 4 KB, held in memory, in 0.95 to 0.98 s.
