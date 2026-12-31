# weaver-admin - Spec

**Status:** MERGED. Cut 2026-08-02, fifth of the Spec pass and the first outside the
agent. Code is written against it under the gates of Working Process section 6.

**Date filed:** 2026-08-02
**Document ID:** `weaver-admin-Spec`
**Parent:** `weaver-admin-PRD`
**Editorial:** Per the Working Rules.
**Landing PR:** #533

---

## 0. What this document is

Build instructions for `weaver-admin`: the binary's layout, the invocation's
interface, the verb sequencing, the record's intake, the start step, the
coordination channel's dial, and the elections a builder would otherwise invent. It is
derived from `weaver-admin-PRD` and from the two contracts this crate is party to,
`weaver-admin-coordinator-contract` and `weaver-admin-operator-contract`,
`weaver-admin-systemd-contract` having retired with systemd on 2026-10-03 (#50),
together with `weaver-organ-channel`, the drawn material the first
of them draws in part.

Level discipline. The charter says what the crate needs and why. This document
says how it is represented, and per gate G2 it elects against grounds the charter
and the contracts state rather than developing grounds of its own. Where this
document and the charter disagree the charter yields nothing.

**This document declares its crate's assertion records and no other record,**
per Document Format sections 3 and 4 as of the notation of 2026-08-03. The
charter stays the source of this crate's node, its parent edge, its one floor
link, its one declared seam, and its artifact edges, and a Spec that restated
any of them would give the mapper two sources for one record, per that
format's section 1. What this document sources is the claims code must
conform to, declared at the clauses that argue them rather than gathered in
one place, per that format's section 6, and `asserts` runs from the crate
rather than from this document, which is why the document needs no node of
its own.

**A claim this Spec cites and another Spec argues carries no record here,**
and there are ten of them, named in section 10 with the crate that declares
each. The pattern behind them is this crate's own: admin authorizes and does
not execute, so a claim about what a run does once the enter directive lands
is argued where the run happens, and a floor definition admin consumes is
argued where it is defined. Copying either would be the duplication gate G5
makes someone adjudicate, with an authority owed against every copy.

**It is written from the merged corpus alone,** per the ruling of 2026-08-01
that keeps the old tree's Specs out of the Spec pass.

**This crate is fully chartered, so this Spec's bound is the charter's own.**
The lifecycle workflow is the whole of admin's job, and nothing here defers to
the token or tool workflows: what stays open is what the charter's section 10
holds open, the session-close cue and the enter question, each already carrying
its settler.

## 1. The crate

**Two binaries, and still no library surface.** The crate builds `weaver-admin` and the
service, `weaver-admin-service`. No library surface is published: nothing links admin,
per the charter's section 7, and a `lib.rs` would be an API for a consumer the topology
forbids. **The service**, on the operator's rulings of 2026-11-26, is built to
`weaver-admin-operator-contract` section 8: a standing process under the weaver-admin
account that answers the admin connector on one socket, runs the root program
`weaver-admin` only through sudo, and, on the operator's approval of 2026-12-17, holds
every agent's trace as its custodian (section 5). It belongs here because it is the root
program's one invoker beside the operator, and it links nothing of the root program's:
it compiles two of its files, `src/name_rule.rs`, so the two judge an agent's name
alike, and `src/random.rs`. The instrument reads Cargo's target inventory, which
includes both explicit declarations and targets found by convention.
`crates/weaver-admin/tests/manifest.rs` requires exactly the binaries `weaver-admin` and
`weaver-admin-service`, permits integration test targets, and refuses every other
target, including a library, build script, example or bench.

**What the service takes from its install, beyond the contract.** It takes its socket
from systemd at descriptor 3 (`LISTEN_FDS=1`, `LISTEN_PID` its own), judged a listening
Unix stream socket and kept close-on-exec, and one optional argument its unit passes,
`--trace-buffer <bytes>`, the ceiling on each agent's buffer of untaken trace lines:
Weaver Web sets each agent's size at or under it, and an agent whose size it has not set
has the ceiling (`weaver-admin-operator-contract` sections 8.5.2 and 8.5.4), 32 MiB to 1
GiB, 67108864 (64 MiB) where the unit passes none; a value outside the range refuses the
start. It starts on nothing else. It refuses to run as root, where every grant read
would answer granted. It resolves the connector account `weaver-admincon` by name at its
start, runs `/usr/bin/sudo`, and names the root program by the resolved path of the
`weaver-admin` beside its own binary, the path `create-agent.sh` writes into each rule.
It reads one key of an agent's root, `territory`, for `admin.log`, from a root and files
that are root's and that no other principal can write, under the base
`/etc/weaver/admin`. It runs sudo with an emptied environment but `PATH`, and
no-new-privs unset, since sudo gains root by its set-user-id bit. Its own log is one
JSON line per event on its standard error, which the unit hands the journal. After the
root program exits, it waits at most one second for a process the root program left
holding its output pipes, so such a process never holds the run's final line. A comment
or alternate TOML spacing cannot change the inventory. The reverse relation, that
nothing links admin, remains review's.

```graph
node: admin-no-library-surface
kind: assertion
tag: manifest

edge: asserts
from: weaver-admin
to: admin-no-library-surface

edge: grounds
from: admin-no-library-surface
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**Layout.** One module per obligation.

    src/main.rs       entry, argument parsing, and wiring, and nothing else
    src/surface.rs    the invocation's interface and the OS calls, section 2
    src/verbs.rs      load, unload, validate, stop, and rollback, section 3
    src/inventory.rs  config validation and boundary verification, section 4
    src/sink.rs       the record's intake, section 5
    src/start.rs      the start step and the run lock, section 6
    src/channel.rs    the coordination channel's dial, section 7
    src/log.rs        the operations log, section 8
    src/name_rule.rs  the agent name rule, section 4, compiled by the service too
    src/bin/weaver-admin-service.rs the service, section 2, its own binary

**Edition and toolchain.** Edition 2024 on the pinned nightly, no nightly
feature used.

**The dependency set is one internal crate and four external ones, and each is
argued.** `weaver-types` is the charter's one floor link, taken **with its `config`
feature on**, because admin is the crate that parses the operator's file, per that
Spec's section 1, and the parser's whole audience is this module's inventory.
`weaver-traits` is deliberately not a direct dependency, per charter section 3: it
arrives transitively through `weaver-types` and nothing here draws it by name, which the
manifest states by carrying no line for it. `serde_json` renders the invocation's
answers and encodes and decodes the coordination channel's envelopes. `nix` is the OS
surface, on the grounds `weaver-coordinator-Spec` section 2.4 argued and this crate inherits
rather than re-argues: descriptor custody is central, the io-safe owned types make it a
compile property, and the needed calls, `socket`, `bind`, `listen`, `accept`,
`getsockopt` for the peer credential and the peer's pidfd, `sendmsg` with control messages, `open`, `mkfifo`,
and `stat`, are all covered, as are the calls section 6.1's containment adds (`statfs`,
`mkdirat`, `openat`, `fchmod`, `fchown`, `unlinkat`, `renameat`, `fsync`, and `read`
and `write` on cgroup files), and the gate lines' (`killpg` for the bound's kill of
the command's group, `prctl`'s no-new-privileges and `geteuid` in the account's pre-exec,
through `nix`'s `signal` and `process` features), and the sealed memfds of the enter, a
state-form install's entries and the laid schema
(`memfd_create` and `fcntl`'s `F_ADD_SEALS`, through `nix`'s `fs` feature,
section 4). **The raw `libc` calls this crate makes
are listed here, all of them**, each made through `nix`'s re-exported `libc`, adding no
dependency, and each descriptor a raw call opens wrapped at once as an owned one:
- **Not wrapped by `nix` 0.31**: `fgetxattr`, for the delegate mark section 6.1 reads
  and the access lists the install and the gate lines judge, and `fsetxattr`, for
  weaver-admin's one access entry on the config `gate-adopt` lays (section 4), `nix`
  0.31 exposing no extended attributes; and, by system call number
  through `syscall`, `pidfd_open` and `pidfd_send_signal`, for the escalation's pinned
  signal (section 3), the run end's fallback and shell-con's signal (section 6.1),
  `close_range`, for the start step's descriptor sweep before exec (section 6), and
  `open_tree`, `move_mount` and `mount_setattr`, for shell-con's namespace and its
  store (section 6).
- **The start step's process set-up** (section 6), in the spawn's pre-exec hooks and
  around them: `chdir`, `umask`, `prctl` (no-new-privileges), `setsid`, `signal`,
  `sigemptyset`, `sigprocmask` and `dup2` in `start.rs` (`dup2` and `fcntl` again in
  `main.rs`'s member end), `chdir` and `umask` again in the
  seeding spawn (`seed/process.rs`), `prctl` again in the member's drop (`main.rs`),
  and `setgroups`, `setresgid` and `setresuid`, the
  drop to an account (`inventory.rs`); in the worker's child (`card_cache.rs`), `unshare`,
  `mount` and `write`, for the card's cache in memory; and in shell-con's child
  (`shell-con/spawn.rs`), `unshare`, `mount`, `mkdir`, `lstat`, `close` and `write` for
  its namespace and its failed step's name, `prctl`'s `PR_CAPBSET_DROP`,
  `PR_CAP_AMBIENT`, `PR_SET_SECUREBITS` and `PR_SET_NO_NEW_PRIVS`, `capget` and `capset`
  for the inheritable set, `dup2` and `fcntl` for the store's hand-over, and the drop's
  three calls again.
- **Descriptors opened and set at the call**: `open`, `openat`, `fchown` and `fchmod`,
  for the logs (section 8) and the start step's files, and
  `fcntl`, for a descriptor's status and close-on-exec flags, `F_DUPFD_CLOEXEC`, and the
  run lock's record and open-file-description locks (section 6).
- **Sockets and readiness**: `poll`, `ppoll`, `recv`, `send` and `accept4`, in the
  coordination channel, the service, the seeding transport and the intake.
- **One each**: `clock_gettime`, the monotonic clock of the serving capture window; and `kill`, the shell call's kill of its
  group (`shell.rs`) and the seeding spawn's `SIGTERM` to its child (`seed/process.rs`).

Of these, `nix` 0.31 wraps all but the first group's; their move to its wrappers is
open, and this list is its register. `weaver-coordinator-Spec` asserts the `nix` election
where it argues it, so this one cites it and adds no second record for one decision. `sha2` joins on 2026-09-04 for
the declaration file's digest and is the crate's one digest since, sha256 throughout.
The enter supplies the digests of the declaration and the organ binaries, per
`weaver-admin-coordinator-contract` section 5, so the run and the record name what
they were built from without a second reader of any of them. Every other digest this
crate computes, the save points' among them, uses the same dependency. `toml` joins on
2026-12-01 for `gate-adopt`'s parse of the config it lays (section 4, the adopt's step
4): the parser `weaver-types` already links for the declaration, taken directly with its
`parse` feature, so the adopt reads a config as gate-con's reader does, both on TOML 1.1,
before it commits it, and its `display` feature, whose writer encodes the `gate_socket`
string the adopt appends (section 4, the adopt's step 5) as TOML wants it.

```graph
node: admin-one-floor-link-types-config
kind: assertion
tag: manifest

edge: asserts
from: weaver-admin
to: admin-one-floor-link-types-config

edge: grounds
from: admin-one-floor-link-types-config
to: axiom-floor-is-vocabulary-behavior-is-socket

node: admin-no-direct-traits-line
kind: assertion
tag: manifest

edge: asserts
from: weaver-admin
to: admin-no-direct-traits-line
```

**What the compiler holds of that custody is the ownership and no more.** A
descriptor is an owned type end to end, so a leak is a move the borrow
checker sees, and that half is a type property. That every creating call sets
the close-on-exec flag atomically is a behaviour rather than a type property,
argued at section 6 and tested by the third walk of section 10, so the two
halves take separate records and neither claims the other's instrument.

```graph
node: admin-descriptors-owned-types
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-admin
to: admin-descriptors-owned-types
```

**No async runtime, no D-Bus crate, no logging crate.** The surface's traffic
is operator-paced and the coordination traffic is per-load, so nothing here
needs an executor, and threads from the standard library carry the concurrency
section 2 needs. The init system is asked for one thing only, the agent's transient
scope for each operation that stands the start step's containment (section 6.1, since
#166), and how that request is carried is section 11's open election: the recommended
exec of systemd's own `busctl` at a fixed path adds no bus library to the tree. The
operations log of section 8
is this crate's own file with this crate's own writer, and a logging framework
would be a second account with its own schema, which is the arrangement charter
section 2 rules out for the trace and this Spec declines for the log. The
absences are checked by the build-time `cargo tree` assertion the floor Specs
share.

```graph
node: admin-no-runtime-no-bus-no-logging
kind: assertion
tag: manifest

edge: asserts
from: weaver-admin
to: admin-no-runtime-no-bus-no-logging
```

## 2. The invocation's interface

The interface of charter section 8: the operator runs the binary with root, one
verb per run. The socket this section carried until 2026-08-05 retired with the
service account, and what replaces it is the process boundary the operating
system already draws around an executed program.

**The verb and its agent arrive as arguments.** One verb per invocation, `load`,
`unload`, `validate`, `stop`, `show`, and, since A3.2 on the operator's rulings of 2026-10-06 on #1 (the A3.0 items), `save-point`,
`restore` and `force-unload`, and, since the Python loop's act on the operator's words of
2026-11-29, `install-loop` and `read-loop`, which carry the agent's loop wire file in and
out (section 4, the loop folder), and, since the gate-con act on the operator's rulings of
2026-11-25, `gate-request` and `gate-adopt`, which enroll the box's gate-con for the agent
(section 4, gate-con's enrollment), and, since the administrative path's act on the
operator's ruling of 2026-12-02, `seed`, `read-prompt` and `list-save-points`, which
carry the system prompt in and out and list the save points (section 4, the prompt and
the save points), and, since the precision act on the operator's ruling of 2026-12-09,
`check-model`, which confirms the declared base against its file at pairing (section 4,
the model's check at pairing), and, since the declared schema's act on the operator's
rulings of 2026-12-11, `lay-schema`, which lays the agent's schema file once and writes
the declaration's `[state-schema]` beside it (section 4, the schema, laid), and, since
`state-management-spec-15` on the operator's rulings of 2026-12-16, `release-turn` and
`refuse-turn`, which answer a held turn, and `install-tables`, which installs the nine
tables alone (section 4, the held turn and the nine tables), and `set-conversation`,
which sets a channel's current conversation (section 4, a channel's conversation), and,
on the operator's approval of 2026-12-17, `remove-loop`, which removes one laid loop
(section 4, `remove-loop`), and, on the operator's word of 2026-12-30, `replay`, which
generates a finished run again from a stream it reads (section 4.2), and, on the
operator's approval of 2026-12-29, `keep-save-points`, which sets how many save points
the agent keeps and which are marked to stay (section 4, the save points kept), and, on
the operator's approval of 2026-12-31, `fork` and `end-fork`, which let an earlier turn
be talked on from beside the run that stands (section 4.3), with
the agent name as the one further argument, which every verb takes. `seed` is renamed
`install-state` on the operator's ruling of 2026-12-11, the old word kept as its alias
while the service speaks version 8 to 12 (section 4, the prompt
and the save points).
**The verbs are the application layer's primitives,
and their orchestration is interior**, on the operator's ruling of 2026-10-03 on #72:
each verb keeps one promise and does inside the agent only what that promise needs, and
a choice between outcomes that its caller should make is left to the caller, admin-con,
which reads `show` and asks the next verb through the service. **Three verbs joined with A3.2**, on the operator's rulings of 2026-10-06 on #1 (the A3.0 items): `save-point`, asking the running
worker for a save point on demand over section 7's channel and publishing it at once,
per section 6; `restore`, naming the save point the next load restores, which is the one
its standard input names since the operator's answer of 2026-12-02 retired the
declaration's `[restore]`, judged loadable now and, where no line names it, entered in
the manifest as named at a restore, per section 4, so a file that arrived by no
publication becomes loadable only by this verb and `RestoreNamed` means named and judged
loadable now; and `force-unload`, the unload that stops the work and keeps the state, its save
point taken as at any unload, per section 3. Each is one fixed command line with no argument: the save point `restore`
names arrives on its standard input as one line, exactly `{"save_point":"<value>"}`, a
published name or a 64-hex digest of at most 255 bytes, read within 30 seconds, and an
input that is empty or out of that shape refuses `RestoreUnnamed`, so the line stays
fixed and the name is judged as data. The operator's rule grants all three, the
observer's none. **The live restore of a
running agent waits on the decode seam's `Reopen`**, the loop act's (A5): a restore is a
reload of the agent's state at a turn boundary, the decode cache flushed and the prefix
re-presented from the restored holdings, on the operator's ruling of 2026-10-06 on #1,
and until A5 lands a restore is `restore` while the agent is down, then `load`, which restores what was named. Arguments rather than a parsed request line, because the kernel
already delivered them as a vector and re-encoding them into a wire format would be
inventing a wire where no seam crosses. The base the agent's root stands under is the
one environment variable read, per section 9.

**A new interior verb has one recipe, so the state-management acts can add them
cheaply**, on the operator's direction of 2026-10-03 on #50. Start and stop need no
socket, and interior control exists only while the agent runs, over the coordination
channel. An interior verb is one fixed `weaver-admin <verb> <agent>` command line with
no argument, which a role's sudo rule grants. It is one directive and one answer on
section 7's coordination channel, valid only while the worker holds the run lock. Its
case is added to `LifecycleAnswer` and to the operator contract's case list, so it
breaks a consumer loudly under `weaver-types-Spec`'s exhaustive-enum rule. Its outcome
is written to `admin.log`, and any change it makes to the agent is recorded on the trace
with its cause. Any value it needs is taken from the declaration, recorded or pinned
under #71, and never from the caller. `save-point`, `restore` and `force-unload` followed it in A3.2.

**Authorization is the kernel's, and what this crate checks is the name.** The
invocation runs as root or performs nothing, so no predicate, no allow set, and
no deny set exist here: the earlier form's `authorized` call, its group allow
set, and its agent-uid deny set retired with the socket, the operator being the
party the kernel already admitted. What survives is the name check of section 4
and the agent's root of section 9, which are about which agent may be named rather
than about who may name it. The refusal is enacted before any verb touches anything, and the
instrument is a test running the binary as a non-root uid and finding it
refuses, watched to fail when the check is removed.

**A caller that is not the operator at a root shell reaches the verbs through a sudo
rule, and the rule is strict**, on the operator's rulings of 2026-10-03 on #50, which
revise the ruling of 2026-10-02 that WeaverWeb carries no sudo. The operator is assumed
to hold sudo and starts the agent as root so that its permissions can be established:
its user, its runtime directory, its sink. Where admin-con asks the
lifecycle for the operator, the service runs it through a rule the operator installs as
the box's own boundary, which names the weaver-admin account, names the exact
`weaver-admin <verb> <agent>` command lines for this agent, and allows no caller-chosen
argument.
**The role split of #50 is which command lines a role's rule grants**: an observer's
grants `show`, `read-loop`, `read-prompt` and `list-save-points`, and an operator's adds
`validate`, `load`, `unload`, `stop`, `save-point`, `restore`, `force-unload`,
`install-loop`, `gate-request`, `gate-adopt`, `install-state`, its alias `seed`,
`check-model`, `lay-schema`, `release-turn`, `refuse-turn`, `install-tables`,
`set-conversation`, `remove-loop`, `replay`, `keep-save-points`, `fork` and `end-fork`,
the operator's sudo rule granting the two answers of a held turn apart where it chooses
(`weaver-admin-operator-contract` section 8.17).
`deploy/create-agent.sh --connector-role` names the role, `operator` where it is not
given. The script refuses a second one before it makes anything, as it refuses any
option with a value that is given twice: the last of two would widen a rule with no
word.
**Nothing is read from the caller**: no argument the caller chose, which the rule
forbids, and nothing on standard input but `install-loop`'s, `gate-adopt`'s,
`install-state`'s and `lay-schema`'s, which are the loop's text, the console's answer,
the prompt's text or the agent's state, and the schema file's bytes in the frames
section 4 states, `install-state`'s state also in the series section 4.1 states,
`install-tables`' (the nine tables' rows), `release-turn`'s and
`refuse-turn`'s (the held turn's run and turn), `set-conversation`'s (the channel and
its conversation), `read-loop`'s (the loop's name, or the list asked, one line of at
most 128 bytes, `{"name":"<name>"}` or `{"list":{}}`), `remove-loop`'s (the loop's name,
the same line, `{"name":"<name>"}` alone), `restore`'s, the save point's name,
`keep-save-points`' (the number, or one mark, section 4), and `replay`'s and `fork`'s,
the first line and the frames section 4.2 states, each
judged before a byte is laid or handed on, and never an argument or a path. **The cause
is the uid sudo reports and nothing else**: where the invocation runs as root under
sudo, this crate reads sudo's own `SUDO_UID`, parsed strictly as a decimal uid, a
malformed value refusing `Malformed` and never falling back, and at a root shell where
sudo set no `SUDO_UID` it takes uid 0, and it hands that uid to the coordinator loop as
the `Cause` of a verb that changes the agent, per `weaver-types-Spec` section 3.1. Which
person asked is WeaverWeb's record and never the agent's. **The rule carries no `SETENV`
and no `env_keep`**, so sudo's environment reset leaves the invocation only what sudo
itself sets, and the worker's environment is the start step's own, per section 6, never
a caller's. **The command never crosses a wire**: WeaverWeb sends admin-con an abstract
verb, admin-con asks the service for it on the service's socket, and the service runs
the one fixed command line it names, so the wire between WeaverWeb and admin-con is
WeaverWeb's, and the interface of the root program is the granted command lines and the
one answer object each prints. **The ceiling is the rule's lines**: the `grants` verb
#50 once drafted does not return to the root program, admin holding no view of what a
sudo rule grants, so the service reads the ceiling from the rule itself on the box, with
`sudo -n -l` on each exact command line, and answers it to admin-con as the grants
(`weaver-admin-operator-contract` section 8.3). This supersedes toddwbucy/WeaverTools#6
point 5, on WeaverWeb's own proposal on toddwbucy/WeaverWeb#14. **What a compromised
admin-con or weaver-admin account can do is start and stop every agent on its box, read
each one's record, lay and read each one's loop, which the agent's next load runs under
the loop runner's walls, and enroll each one's gate-con under an answer of its
choosing**, which `gate-con adopt` accepts only where the answer's certificate is over
the key the agent's root program made, and after which gate-con trusts the authority
that answer names and relays the turns of the console it names to that agent's gate, the
reach stated below, and the threat that matters, a model, binary, configuration, loop or
state swapped and then loaded, is #71's to answer, independently of this mechanism, the
declaration pin being required wherever the lifecycle is delegated. **Every verb is a
command line, `show` included, and the running-agent verbs A3.2 granted**, so neither
the service nor a connector speaks on the coordination channel: that channel sits in a
directory only root enters and checks its peer at accept, per section 7, so only a
root-run `weaver-admin` dials it. The service's one direct contact with the agent is the
record's intake, which root opens for it and hands the worker (section 5), and the
connector's is the service's socket. **The only lines granted without a password are the
agent's fixed command lines**: the service runs `sudo -n`, so it can run those and
nothing else, any wider sudo the operator holds still asks for a password, and no cached
credential is within the service's reach.

**The rule names the weaver-admin account, never the operator's account**, on the
operator's ruling of 2026-10-03 on #50, the toddwbucy/WeaverTools#6 addendum standing,
on the operator's rulings of 2026-11-10, which make it one system account per box, and
on his rulings of 2026-11-26, which move it from the box's admin-con account,
`weaver-admincon`, to the weaver-admin account, `weaver-admin`, under which the service
runs. The rule grants that account exactly the agent's fixed command lines, as root,
without a password, used with `sudo -n`. The operator's human account is never used by
the machine, and the operator's own sudo keeps asking for a password. The reasoning is
three rules at once. **Human and machine accounts stay separate**, so nothing the
machine does runs as the person. **Least privilege**: the weaver-admin account holds the
fixed lines and nothing else, and since root owns the declaration, the laid schema, the
kept prompts and the published save points and the access group only reads them, a
compromised service can write none of them. What it can lay is an agent's loop, only
through `install-loop`, which judges the text and the folder and records the digest, and
remove one only through `remove-loop`, which judges the folder and records the removed
file's digest, gate-con's config, only through `gate-adopt`, which runs gate-con's own
check of the answer and records the config's digest, a new prompt and the agent's state,
only through `install-state`, which judges the text, records its digest and publishes a
save point holding it, and the agent's schema, only through `lay-schema`, which judges
the bytes against the frame's digest and the schema grammar, writes the declaration's
`[state-schema]` itself, and never replaces a schema laid (section 4). The admin-con
account holds no line, no group of an agent's and no reader role. **Two audit records
each answer their own question**: WeaverWeb's audit names the operator as the person who
asked, and the box's record carries the service uid sudo reports as the account that ran
it. The same account is the custodian of the agent's trace, per section 5, so the
service's one other contact with the agent is that same account. The box's gate-con
account, `weaver-gatecon`, is the one caller every gate rule names, per
`weaver-gate-world-contract` section 1, holds each agent's gate group
`weaver-<agent>-gate` and never an agent's own group (the gate's door, section 6), and
holds no line here, and neither `weaver-admin` nor `weaver-admincon` is in any gate
rule, so no account reaches another's door. An agent whose rule names its own per-agent
account `weaver-<agent>-admincon` of #50, or the admin-con account, is not refused for
that rule, and as laid before the gate's door it has no gate group, so its load refuses
naming the group (section 6).

**The weaver-admin account reaches every agent whose rule names it, and the reach is the
design**, on the operator's ruling of 2026-11-10, which made it of the admin-con
account, and his rulings of 2026-11-26, which moved it. It is the custodian of each such
agent's trace, holding each one's record in RAM until Weaver Web has taken it (section
5), it passes each one's territory by its state group, and through its access group it
reads its declaration, kept prompts, `admin.log`, `worker.log` and published save
points, which are the agent's held state as bytes. It holds the fixed lines of each such
agent. A per-agent account was proposed and overruled, for the operator's reason:
WeaverWeb is the operator's console, at the level of abstraction of a hypervisor's
management console, a Proxmox console being the operator's comparison, and it never
faces the public. Full administrative reach over every agent on the box is the console's
job, and per-agent accounts bound nothing, since the console holds every key.
**Attribution survives the shared uid**, because each boundary record is the agent's
own. `admin.log` stands in the agent's own territory and names the agent and the uid
sudo reported on every line, per section 8. The gate belongs to one agent, so every
connection its door admits is a connection to that agent, and each line of the service's
feeds names its agent's feed by the agent (`weaver-admin-operator-contract` section
8.5.1). What WeaverWeb's own logs carry per connection is WeaverWeb's to state, and this
repository claims nothing for a log it does not write.

**The rule moves to the weaver-admin account, behind the service's socket**, on the
operator's rulings of 2026-11-26. The weaver-admin account is a system account,
`weaver-admin`. The service, `weaver-admin-service`, is the second binary of this crate,
which systemd keeps standing from boot under that account. The root program is this
crate's `weaver-admin`, which this Spec calls admin and which keeps the name until act
two splits it. In act one the sudo rule names the weaver-admin account, one fixed line
per verb as it stands, and the connector holds no rule and asks the service on one
local socket, whose contract is `weaver-admin-operator-contract` section 8: the grants,
a verb whose grant the service reads itself in that request, the trace, and
`admin.log`'s lines. **The service runs without no-new-privs**, because every verb it
runs is the root program through sudo, which gains root by its set-user-id bit, and
under no-new-privs that exec gains nothing and every verb fails. It is the root
program's invoker, so the execution context the operator contract's section 2 asks of
an invoker is the service's to keep.

```graph
node: admin-runs-as-root-or-performs-nothing
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-runs-as-root-or-performs-nothing

edge: grounds
from: admin-runs-as-root-or-performs-nothing
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**The answer is one JSON object on standard output and the exit status agrees
with it.** One `lifecycle-answer` or one `lifecycle-refusal` in the floor's
internally tagged rendering, the discriminant being the tag itself because the
case sets are disjoint at the floor. Zero exits an answer and a non-zero status
exits a refusal, so a shell reads the status and a tool reads the object and the
two never disagree. No organ envelope appears here, because this is not an organ
channel and no contract draws one across it. What the earlier form asserted of
the wire, one answer per request in request order, is structural now: one
invocation carries one verb and emits one object.

**The answer's bounds are named, so anything outside them is a fault.** The object on
standard output is at most 64 KiB, the largest being `show`'s with its load facts, well
inside it. Exit status 0 is an answer and 1 is a refusal, as `surface.rs` already pins.
Any other status, or a status with no object, is a fault of this crate's, and a caller
reads the agent's state with the next `show`. Standard error carries human-readable
diagnostics and nothing a caller parses, its contents being no part of this interface.
**A load answers once the agent is up**: the worker has answered ready, or the load has
refused, and the worker stays running, detached. Admitting a large model can take
minutes, so this crate's own bound on the enter's answer is 900 seconds, the agent's
root naming another as `load-bound-seconds` where a model needs it, a positive count of
seconds that must form a deadline on the box's clock or the read fails. **Where the
enter grants shell-con the wait is `FILES_BOUND_MS`, 120 seconds, longer**, the gate
laying the agent's files before it answers (`weaver-shell-con-Spec` section 12.3). A
caller's bound must exceed it, a caller giving up first reading the outcome from the
next `show`.

**An invocation finishes even when its caller disappears**, on the operator's ruling of
2026-10-03 on #50, which folds in #60. **This crate ignores every catchable signal
whose default ends a process and which carries no fault** from its first instruction:
`SIGHUP`, `SIGINT`, `SIGQUIT`, `SIGPIPE`, `SIGTERM`, `SIGUSR1`, `SIGUSR2`, `SIGALRM`,
`SIGVTALRM`, `SIGPROF`, `SIGIO`, `SIGPWR`, `SIGSTKFLT`, `SIGXCPU`, `SIGXFSZ` and
`SIGABRT`, on #73's third item. Sudo relays a caller's interrupt and termination to the
command it runs, and a terminal sends `SIGQUIT`, so a caller cancelling, timing out or
quitting cannot end the verb part way. The synchronous faults, `SIGSEGV`, `SIGBUS`,
`SIGFPE`, `SIGILL`, `SIGTRAP` and `SIGSYS`, stay at their defaults, an ignored fault
being a loop, and `SIGKILL` and `SIGSTOP` cannot be caught. Only `SIGKILL` can end a
verb, and `unload` ends what it leaves,
per section 3, so a caller that hangs up, closes the pipe or is killed
does not end the verb. A write of the answer to a closed standard output fails and is
ignored, and the verb runs to completion all the same. Its outcome is recorded in
`admin.log` whatever became of the caller, and the next `show` reads the agent's state.
A caller that times out therefore leaves the process running, answers that the outcome
is unknown, and reads it with the next `show`.

```graph
node: admin-answer-and-exit-status-agree
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-answer-and-exit-status-agree

edge: grounds
from: admin-answer-and-exit-status-agree
to: axiom-contract-is-a-complete-interface
```

**Concurrency left this crate with the surface that held it.** One invocation
runs one verb and exits, so no threads, no accept loop, and no cross-connection
synchronization remain. What kept two transitions for one agent from
overlapping was the in-flight flag of the map this crate once held across agents, and
section 3 states where that obligation lands now.

## 3. The verbs, the agent's state, and rollback

### 3.0 The lifecycle state table

**This table specifies the envelope of `weaver-agent-PRD` section 6.1 and no wider.** It
is the authority for the agent's lifecycle: the lifecycle state table approved by the
operator on 2026-10-09, recorded on #1. A scenario outside the envelope gets the
conservative answer stated below (outside the envelope) and no mechanism of its own, and
a finding that needs one is filed on #110. Every other section of this Spec,
`weaver-coordinator-Spec` section 6, `weaver-gate-Spec`, and the admin-coordinator,
coordinator-gate, gate-world and admin-operator contracts implement it and cite the row
or invariant they implement. They do not restate it. The prose of this section after 3.0
applies the table to this crate's verbs. Where any text disagrees with the table, the
table holds and the text is wrong.

**Why a table.** A step list describes one ordering. The table states every state the agent can be in, what each actor may do there, and what must hold in all of them, so an ordering of two actors is checked against the table rather than found one review round at a time.

**Actors.**

| Actor | Acts through | May cause |
|---|---|---|
| Operator, graceful | `weaver-admin unload` (root, or the connector's sudo rule) | the graceful unload |
| Operator, force | `weaver-admin force-unload` | the forced unload |
| Operator, other verbs | `load`, `save-point`, `restore`, `show`, `validate`, `stop`, `install-state` (and its alias `seed`), `lay-schema`, `install-tables`, `release-turn`, `refuse-turn`, `set-conversation`, `replay` | as named |
| Dialer | a connection to the gate, admitted by uid | a request; a `system` line from any dialer is a refused request |
| Tool | a return through the gate | a tool result |
| Coordinator loop (the worker) | the coordination socket, the gate channel, the state seam, the decode seam | turns, the record, answers |
| Member (`weaver-state`) | the state seam | answers, and save-point files in its room |
| Gate | the gate channel and its listener | admission, relays, quiesce, stop |
| SPU | the decode seam | generation |
| Failure | the kernel | any process dying, at any point |

**Shared resources.**

| Resource | Owner | What it says |
|---|---|---|
| Invocation lock (`admin.lock` in the run directory) | the admin invocation holding it | one invocation mutates the agent; `show` takes it shared, briefly |
| Run lock (`run.lock`, held by the run's processes) | the run | a run stands, and nothing about its lifecycle state |
| Marker (`run.marker` in the config root) | this crate | `Open{run}`: a run started and has not closed; `Closed{run}`: it closed with its state kept; `Forced{run}`: it ended without its leave save point |
| Manifest and published save points (`save-points/` in the territory) | this crate, under the invocation lock | what is loadable, and the latest |
| Conversations (`conversations` in the territory) | this crate, under the invocation lock | each channel's current conversation, the operator's setting |
| Install record (`seeding.pending` in the territory) | this crate, under the invocation lock | an install's `Seeding` run emptied the settings and has not been seen to conclude (section 4, a channel's conversation) |
| Room (`state/` in the territory) | the member | parts and finished save points not yet published |
| Trace | the coordinator loop authors it; this crate never reads it | what happened |
| Coordinator loop channel state | the coordinator loop | `BeforeEnter`; `Entered` (at rest, turn in flight, or leave pending); `Left` |
| Gate state | the gate | `BeforeRaise`, `Raised`, `Draining`, `Lowered` |

**States.** The agent's state is the tuple of the resources above; these are its named, reachable combinations.

| # | State | Locks | Coordinator loop | Gate | Marker |
|---|---|---|---|---|---|
| S0 | Down, clean | none | no worker | none | `Closed` or none |
| S0d | Down, dirty (a run ended without closing) | none | no worker | none | `Open` or `Forced` |
| S1 | Loading | invocation (load), run | starting, then `BeforeEnter` | `BeforeRaise`, then `Raised` | as found, until the enter answers |
| S2 | Serving, at rest | run | `Entered`, no turn | `Raised` | `Open{run}` |
| S3 | Serving, turn in flight (a tool call out through the gate included) | run | `Entered`, turn | `Raised` | `Open{run}` |
| S4 | Graceful: draining | invocation (unload), run | leave pending; a turn may still run | `Raised` while the turn in flight runs (`ToolInterrupt` sent to an execution open in it), then `Draining` once `Quiesce` is read | `Open{run}` |
| S5 | Graceful: winding down | invocation (unload), run | the wind-down turn | `Draining` | `Open{run}` |
| S6 | Lowering and saving | invocation (unload), run | lower, then the save point's four legs | `Draining`, then `Lowered` | `Open{run}` |
| S7 | Leaving (after the save point, taken or missed; the leave's outcome fixed) | invocation (unload), run | the SPU and the member released, an SPU fault met there and any recorder pressure authored, then `unload` authored, the terminal event | `Lowered` | `Open{run}` |
| S8a | Concluding (the worker gone after answering `Left`) | invocation (the concluding caller); the run lock freed, or held by a constituent still standing (the member) | gone | gone | being written by the concluding caller |
| S8b | Ending unconcluded (the worker gone with no `Left`: it died in S2 to S7, S9 or S10) | none, an invocation answered no `Left` having concluded nothing and released it; the run lock held by a constituent still standing (the member), or freed | gone | gone | as it stands, `Open`; S0d once the run lock frees |
| S9 | Unload stopped (a leave that stayed graceful, its save point not taken; the member alive, or dead with `force-unload` the recourse) | run (the invocation lock released at the refusal) | `Entered` at rest, gate lowered | `Lowered` | `Open{run}` |
| S10 | Forcing | as the force finds it (the forced unload, below) | a tool call out interrupted (`ToolInterrupt`), the turn cancelled, the lower, the save point attempted, then S7 | `Lowered` at once, an open execution interrupted, the lower's bound running from the interrupt (section 6.1) | `Open{run}` |
| S11 | Escalating (a worker that will not answer, so no `Left` is held; an escalation holding a `Left` concludes by its outcome row instead, section 3, the after-left wait), in two phases | (a) the ends: the invocation lock held throughout, by the `unload` a joining escalator joined or by the escalator itself where it was the holder (a sole force, a bounded `unload`), the run lock being ended; (b) after the ends: the escalator's invocation lock, taken behind the concluding holder, the run lock freed | (a) being ended; (b) gone | (a) being ended; (b) gone | (a) as it stands; (b) `Forced{run}`, by section 4's marker-write rule (under the invocation lock, a marker another run's or closed for this run left alone) |

**A diagnostic binding has no gate** (the operator's ruling of 2026-10-09 on #1;
`weaver-agent-PRD` section 6.1): its Gate column reads absent in every state, every gate
step (the raise, `ToolInterrupt`, the quiesce, the drain's refusals through the gate,
the lower) is skipped, and each state's other columns hold as written, but for three
states its coordinator loop column does not follow: **it runs no wind-down, so it goes
from S4 straight to S6, skipping S5** (`weaver-coordinator-Spec` section 6, item 3);
**it takes no save point, so S6 is the lower alone and S9 is unreachable**; and S3 has
no tool call out through a gate. It keeps no state, so its `Left` carries `no_state`
true and concludes by the no-state row (`Closed`), graceful or forced.

**A `Seeding` binding has no gate, no SPU and no loop** (the operator's ruling of
2026-12-02; section 4, the prompt and the save points): its Gate column reads absent in
every state and every gate step is skipped, as for a diagnostic binding. It serves no
turn, so S3 is unreachable, and `install-state` or `install-tables` drives it through
one path alone: S1, S2, then the leave `install-state` directs at once, from S4 straight
to S6 with no wind-down (S5 skipped), S6 being the save point alone with no lower, then
S7, S8a and S0, the save point published the latest. It keeps state, so its `Left`
carries the save point and `no_state` false. **A state-form install's entries, and a
series' (section 4.1), are
written inside S2**: the coordinator loop writes and reads back each entry before it
answers the enter, so S4 is reached only with every entry landed, and an entry that does
not read back is the enter's refusal, rolled back as any enter's
(`weaver-coordinator-Spec` section 6.1). A run that does not reach S8a by that path
publishes nothing new at its `install-state`, though a save point it took stays in the
room and the next recovery publishes it as any run's (section 4).

**Transitions: the operator's verbs.** Each cell is the next state, what is recorded and what is answered. "Refuse X" leaves the state unchanged. The lock rule precedes the state (`weaver-agent-PRD` section 6.1, commands one at a time): a verb that needs the invocation lock while another invocation holds it refuses `InvocationInFlight`, whatever the state, `show` alone reading beside a holder (and `read-loop`, `read-prompt` and `list-save-points`, which take no lock and are no column of this table) and `force-unload` alone joining one, and only a holder that is an `unload` (the forced unload, joining, below). The cells of S1 and S4 to S11 are for that holder living; a verb that finds the invocation lock free there, its holder killed, is outside the envelope and gets the conservative answer below (outside the envelope).

| State | `load` | `unload` (graceful) | `force-unload` | `save-point` | `restore` | `show` | `install-state` |
|---|---|---|---|---|---|---|---|
| S0 | S1 | nothing to do: `Unloaded` | nothing to do: `Unloaded` | refuse `OutOfOrder` | names the save point for the next load | `Unloaded` | S1, under the `Seeding` binding (section 4) |
| S0d | S1: the load publishes the room's finished save points as recovered, and records the reset from the marker. Where the agent's cgroup still holds a run's leftovers (section 6.1, A3), it refuses `AgentRunning` naming them, killing nothing (I8) | kills the agent's cgroup whole where it holds leftovers (section 6.1, the run end), then publishes the room's finished save points as recovered first (section 6), refusing `SavePointNotTaken` naming `published` where a publication refuses or leaves a file. Then `Unloaded`, the marker left as it stands, so the next load records the cause it carries (`Open` records `NoCleanUnload`, `Forced` records `ForcedUnload`) | kills the leftovers and publishes the room first as `unload` does, refusing the same way. Then `Unloaded`, the marker left as it stands: a force on an agent already down ended no run, so the next load records the cause the marker holds | refuse `OutOfOrder` | first publishes the room's finished save points as recovered, as `load` does here, refusing `AgentRunning` where leftovers stand and `SavePointNotTaken` naming `published` where a publication refuses, then names the save point for the next load, so no recovered line outranks it; the marker left as it stands | `Unloaded`, or `InTransition` with the leftovers named where the agent's cgroup holds any (section 6.1, A3, and the ladder's (iv)) | S1 under the `Seeding` binding, after the recovery `load` makes here, refusing `AgentRunning` as `load` does where leftovers stand |
| S1 | refuse `InvocationInFlight` | refuse `InvocationInFlight` | refuse `InvocationInFlight`, the holder's verb being `load` (the forced unload, joining) | refuse `InvocationInFlight` | refuse `InvocationInFlight` | the ladder of section 3: (0), `InTransition` | refuse `InvocationInFlight` |
| S2 | refuse `AgentRunning` | S4, and with no turn, straight to S5 | S10, sole | a save point at rest, published at once; the `save_point` event | refuse `AgentRunning`: nothing changes on a live agent, and the run's own leave would publish over the name (the live restore is A5's) | `Idle` | refuse `AgentRunning` |
| S3 | refuse `AgentRunning` | S4; the turn continues | S10, sole | refuse `ActivityNotAtRest` | as S2 | `Active` | refuse `AgentRunning` |
| S4, S5, S6, S7 | refuse `InvocationInFlight` | refuse `InvocationInFlight` | joins lock-free (`JoinLeave`): the leave turns forced from where it stands (S4 to S6), or, from S7 on, the join is answered the `Left` as it stands where the coordinator loop holds it at the seal and, once the coordinator loop no longer listens, waiting for the unload's conclusion, at most the leave's bound while the run lock is held and then the escalation (the forced unload, joining); answered, it concludes (the conclusion) | refuse `InvocationInFlight` | refuse `InvocationInFlight` | the ladder of section 3: (0), `InTransition` | refuse `InvocationInFlight` |
| S8a | refuse `InvocationInFlight` | refuse `InvocationInFlight` | refuse `InvocationInFlight` where the concluding holder's verb is `force-unload` (a sole force concluding) or `load` (a rollback concluding), by the lock rule. Where it is `unload`, split by the run lock (the forced unload, joining): held, the worker gone but a member still standing, at most the leave's bound, then the escalation (S11). Free, the holder publishing, it waits for the invocation lock with no deadline and no escalation, a publication bounded by its size (section 6), then answers by the ladder, rung (iv): `Unloaded` where the agent's cgroup holds nothing, `InTransition` naming what it holds otherwise | refuse `InvocationInFlight` | refuse `InvocationInFlight` | the ladder of section 3: (0), `InTransition` | refuse `InvocationInFlight` |
| S8b | refuse `AgentRunning` while the run lock is held; freed, as S0d | ends what holds the run lock by the escalation, no worker listening (section 3, `unload` ends it, as for a run that never entered), the marker as it stands; then the S0d path, the room published as recovered | the same as `unload`, the marker as it stands, the worker's death being no operator's force | refuse `OutOfOrder`, no worker | refuse `AgentRunning` while the run lock is held, as S2; freed, as S0d | the ladder of section 3: (iii), `InTransition` with the constituents named, then (iv) | refuse `AgentRunning` while the run lock is held; freed, as S0d |
| S9 | refuse `AgentRunning` | retry: S6, the lower being done, straight to the save point | S10, sole, the gate already lowered and no turn running: no `ToolInterrupt` and no `Lower`, straight to the save point | a save point at rest (stays S9); an `unload` may follow | as S2 | `Idle`, the gate lowered | refuse `AgentRunning` |
| S10 | refuse `InvocationInFlight` | refuse `InvocationInFlight` | refuse `InvocationInFlight`, the holder's verb being `force-unload` | refuse `InvocationInFlight` | refuse `InvocationInFlight` | the ladder of section 3: (0), `InTransition` | refuse `InvocationInFlight` |
| S11 | (a) and (b) refuse `InvocationInFlight`, the joined `unload` or the escalator holding the lock | refuse `InvocationInFlight` | refuse `InvocationInFlight` where the holder's verb is `force-unload`; where it is an `unload` escalating (a bounded `unload` in phase (a)), it joins as in S4 to S7, the force reading the holder's verb and never its phase (the forced unload, joining), its join unanswered, and escalates (I3). Two escalators beside each other are safe: ending a process that is already ended changes nothing, and every marker write is under the invocation lock by section 4's marker-write rule, so the second to write finds the marker closed for this run and leaves it alone | refuse `InvocationInFlight` | refuse `InvocationInFlight` | the ladder of section 3: (0), `InTransition` | refuse `InvocationInFlight` |

The live restore, a reload of state without a process restart, is A5's, with the decode seam's `Reopen`; A5 adds its row. Until then `restore` names the save point the next load restores only while the agent is down (S0, S0d, and S8b once the run lock is freed, from the last two after publishing the room's finished save points as recovered, section 4), and refuses `AgentRunning` while a run holds the run lock (S2, S3, S9, and S8b while it is held): the run's own leave, or the recovery that follows it, publishes under a later ordinal and would outrank the name, and nothing changes on a live agent (the Planner's ruling of 2026-12-02 on #715).

**`install-loop` and `read-loop` change no state of this table.** `install-loop` takes the invocation lock, so by the lock rule it refuses `InvocationInFlight` wherever an invocation holds it. In every other state it lays the wire file (section 4) and the state stands: a running agent goes on with the loop its load read. `read-loop` takes no lock at all, so it reads beside any holder without waiting, and answers alike in every state. **`remove-loop` changes no state of this table either**: it takes the invocation lock, as `install-loop` does, so it refuses `InvocationInFlight` wherever an invocation holds it, and in every other state it removes the loop named (section 4) and the state stands: a running agent goes on with the loops its load read. **`gate-request` and `gate-adopt` change no state of this table either**: each takes the invocation lock, so it refuses `InvocationInFlight` wherever an invocation holds it, and in every other state it makes gate-con's key or lays gate-con's config (section 4), neither of which the agent reads. **`read-prompt` and `list-save-points` change no
state and take no lock**, answering alike in every state. **`check-model` is answered only in S0 and S0d, as `install-state` is, and changes no state of this table**: it takes the invocation lock, so it refuses `InvocationInFlight` wherever an invocation holds it, and refuses `AgentRunning` wherever `install-state` refuses it, since its read of the whole base would otherwise hold the lock against an `unload` or a `force-unload` of a serving agent for minutes. In S0 and S0d it reads the declared base and answers, starting nothing and publishing nothing (section 4). **`lay-schema` is answered only in
S0 and S0d, as `install-state` is, and changes no state of this table**: it takes the
invocation lock and the run lock as `install-state` takes them, so it refuses
`InvocationInFlight` and `AgentRunning` wherever `install-state` refuses them, and in S0
and S0d it lays the schema file and writes the declaration's `[state-schema]`, or finds
both written, standing no run,
recovering nothing and publishing nothing (section 4, the schema, laid).
**Three verbs join with `state-management-spec-15`.** **`install-tables` is answered
as `install-state` is**: only in S0 and S0d, under the invocation lock and the run lock
as `install-state` takes them, refusing `InvocationInFlight` and `AgentRunning` where it
refuses them, and in S0 and S0d it stands one `Seeding` run of the tables form through
S1, S2, S4, S6, S7, S8a and S0, as `install-state`'s run goes (section 4, the nine
tables). It is the second verb that stands a `Seeding` run. **`release-turn` and
`refuse-turn` change no state of this table and take no lock**, as `read-loop` takes
none: each dials the coordination socket with the held turn's exchange
(`weaver-admin-coordinator-contract` section 3), so in S3 with a turn held it ends that
hold, and everywhere else it answers `NotHeld` or `Unanswered`
(`weaver-admin-operator-contract` section 8.17). **`set-conversation` changes no state
of this table**: it takes the invocation lock, as `install-loop` does, keeps the setting
in every state the lock is free, and in S2 and S3 tells the worker
(`weaver-admin-operator-contract` section 8.19). **S3's fault cells write a held turn's
`Refused` first**: where a fault closes a turn that a hold holds, the coordinator loop
authors `turn.path` `refused`, cause `fault`, before the turn's close, as the stop and
the unload write theirs (`weaver-admin-coordinator-contract` section 3), so no hold ends
off the record.

**`install-state` is answered only in S0 and S0d**, and its alias `seed` is answered as
it is: it takes the invocation lock and the run lock as `load` does, so it
refuses `InvocationInFlight` where an invocation holds the one and `AgentRunning` where a
run holds the other, and in S0 and S0d it stands its own run under the `Seeding`
binding, S1, S2, S4, S6, S7, S8a and S0 with no gate raised and no turn served (the
`Seeding` paragraph above, and section 4), the state left at S0 with the new save point
the latest.

**`replay` is answered only in S0 and S0d**, and refuses `InvocationInFlight` and
`AgentRunning` where `install-state` does (section 4.2). It stands one diagnostic run
that is fed from the stream it was handed, S1, S2 and S3 as a diagnostic load's go, with
no gate and no state member, until an `unload` or a `force-unload`. **It opens no marker
and closes none**, so every cell of this table that says what the marker reads says it of
the run before it (section 4, the marker-write rule).

**`keep-save-points` is answered wherever the invocation lock is free**, a run standing
or not, and changes no state of the table. An unload that ends in S0 with its save point
published removes the save points past the newest ones before it lets that lock go
(section 4, the save points kept).

**A worker that accepts and does not answer** (section 10, wedged) is S2, S3 or S9 to the verbs, which cannot tell which: `load` refuses `Unanswered`; `unload` and `force-unload` direct their leave and escalate past its bound (I3); `save-point` directs its directive and refuses `Unanswered` past its bound; `restore` refuses `AgentRunning`, the run lock being held (S2, S3 and S9 in the `restore` column above); `show` answers `Unanswered` (the ladder's (ii)).

**Transitions: events inside a run.**

| State | Dialer request | Tool return | Turn closes | A declared bound passes | Member misses a save-point leg | The worker dies | The member dies, the worker alive |
|---|---|---|---|---|---|---|---|
| S2 | admitted: S3 | - | - | - | - | S8b (the worker gone, no `Left`, the marker `Open`; S0d once the run lock frees); the trace ends unclosed | the run serves on with the state seam retired: the tee stops distilling and turns are served as before (`weaver-coordinator-state-contract` section 5, a dead peer costs the distillate and never the turn), the next turn's close followed by one `fault` `state_lost`; every save point after it refuses `SavePointNotTaken` naming `MemberDead`, no save point being taken after the tee was lost (`weaver-coordinator-Spec` section 6); stays S2 |
| S3 | queued behind the turn, and served after it | delivered to the turn | S2; `turn.closed` | - | - | S8b, as in S2: the turn in flight's `turn.started` is left with no `turn.closed`, the record that its request was not completed, and its caller and any queued behind it are dropped unanswered (I5, while the worker lives) | as in S2; stays S3 |
| S4 | refused through the gate, its connection standing ("the agent is unloading"), and recorded as a refusal of the leave, `Unloading`. While the gate is still `Raised` behind the turn in flight, a request it admits reaches the coordinator loop and is refused the same way at the drain, once the turn has finished. A dial still in the listener's backlog at the quiesce is closed, never admitted | blocked by the gate (`ToolInterrupt`, answered `Killed{by: unload}`): the call is recorded interrupted by the unload, re-runnable at the reload, and the turn closes without it. A call the gate cannot contain is not answered: the gate exits, and the call is the gate's death of the organ-death table, `Killed { by: fault }` (section 6.1). The first outcome wins, a result already sent when the interrupt reached the gate standing, delivered to the turn as in S3 and never re-runnable | the leave staying graceful: S5, with `turn.closed` `Clean` where the turn finished. A leave a join, a declared bound or a dead gate or SPU turned forced cancels the turn instead, `Stopped{reason: unload}` with the leave's cause, and goes to S6 with no wind-down | the leave turns forced from where it stands, no `forced_by`, the cause the graceful caller's: the turn cancelled, `Stopped{reason: unload}`, no wind-down, S6 | - | S8b, as in S3 | the leave goes on, the seam retired. Its save point at S6 misses `MemberDead`, as S6's missed-leg cell |
| S5 | refused as in S4 | the wind-down's own calls are never sent, and are recorded interrupted | S6 (the wind-down's request and summary on the record and in state): `turn.closed` `Clean` where it finished, `Stopped{reason: unload}` with the leave's cause where its declared bound cut it | the leave turns forced as in S4: the wind-down's generation cancelled, S6 | - | S8b, as in S2 | as in S4 |
| S6 | the gate already refuses; at the lower, a frame met is recorded refused and its connection closes | - | - | - (the legs from the lower on are bounded in the leave's bound) | a leave that stayed graceful: S9, `SavePointNotTaken` naming the leg, nothing more authored, the run entered at rest with the gate lowered; a leave a join, a declared bound or a dead gate or SPU turned forced: the miss recorded as a refusal of the leave naming the leg, S7, `Left{forced: true}` with no save point, the outcome table's forced row, marker `Forced` | S8b, as in S2 | the leg missed is `MemberDead`, as this row's missed-leg cell: a leave that stayed graceful to S9, `force-unload` the recourse; a forced one to the outcome table's forced row, marker `Forced` |
| S7 | - | - | - | - | - | S8b as far as this crate can tell, as in S2, the trace possibly ending before `unload` | the seam found dead at the release: `release.member` reads `Unconfirmed`, no `fault` authored at the release, and the leave goes on; a member that dies after its seam closed is unseen, `Closed` saying only that the close was made |
| S9 | the gate is lowered: the connection is refused | - | - | - | - | S8b, as in S2 | stays S9: a retried `unload` refuses `SavePointNotTaken` naming `MemberDead` again, and `force-unload` is the recourse, coming down `Forced` |
| S10 | the gate lowered at once, the lower's bound running from the interrupt and never waiting on an open execution's end (section 6.1): a frame met at the lower is recorded refused and its connection closes | `ToolInterrupt`, answered `Killed{by: unload}`, the first outcome winning as in S4, or, where the gate cannot contain the call, the gate's death of the organ-death table (section 6.1). Where the interrupted call's `tools/` does not empty within the lower's bound, the coordinator loop reaps the gate (S10 x the gate dies) and the call is `Killed{by: fault}`, indeterminate and never re-run automatically (section 6.1) | the turn cancelled: `turn.closed` `Stopped{reason: unload}` | - (no drain or wind-down runs) | the miss recorded as a refusal of the leave naming the leg, S7, `Left{forced: true}` with no save point, marker `Forced` | S8b, as in S2 | the save point not taken, `MemberDead`: as this row's missed-leg cell, marker `Forced` |

A declared bound that passes after the leave already turned forced (a join, the other bound, or a dead gate or SPU having turned it first) changes nothing: the leave is forced once, by whichever came first, and a bound's timer that fires late is ignored.

**Transitions: a gate, an SPU or the weaver-admin service dying inside a run**, transcribed from the contracts (`weaver-coordinator-gate-contract` section 5, a gate that dies; `weaver-coordinator-spu-contract` section 5, an SPU that dies; section 5 here and `weaver-coordinator-Spec` section 4, the service that holds the record stopping or dying). Six cells the contracts left undefined are filled by the operator's rulings of 2026-10-09 (recorded on #1), named (A) and (B) below the table.

| State | The gate dies | The SPU dies | The service stops or dies (the record's intake ends) |
|---|---|---|---|
| S2 | the run serves on with no gate, the agent unreachable: a `fault` authored (the loss of reachability); a later forced unload's lower meets no answer and the coordinator loop closes its end and reaps the gate (S10); a later graceful unload turns forced by (A) | the run serves on: a `fault` authored, the worker surviving; a later request is refused `NoResidency`, and the run stands (B); a later graceful unload turns forced by (A), and its release reads `release.spu` `Unconfirmed` | the worker's next record fails and is latched, and service ends as an organ death (`weaver-coordinator-Spec` section 4), the run unwinding to S8b; the lines the service held untaken are lost (`weaver-admin-operator-contract` section 8.5.5) |
| S3 | a `fault` authored. A tool call out at the gate is closed by the coordinator loop `Killed { by: fault }`, the gate never answering it, its outcome indeterminate and never re-run automatically, the command possibly done before the worker's kill of `tools/` ended whatever of it still ran (section 6.1, and `weaver-coordinator-gate-contract` section 5). Where `tools/` will not empty within the containment bound, the worker ends service (section 6.1): the turn in flight closes `Stopped { reason: fault }`, its one close authored, and the run unwinds to S8b. The turn's answer to a connection the gate's death closed is a lost delivery, never a lost turn (`weaver-gate-PRD` section 13.4) | the turn in flight closes `Stopped { reason: fault }`, the SPU's `fault` recorded and the caller answered an error (B). Later requests are refused `NoResidency`, and the run stands | as in S2 |
| S4, S5 | the leave turns forced at that moment (A): no `forced_by`, the graceful caller's cause kept. It skips the quiesce and the drain's refusals through the gate, still takes the save point, and the lower meets no answer and reaps the gate, and a tool call out still open at the gate is closed `Killed { by: fault }`, as in S3 except that inside the leave the worker kills `tools/` and does not wait (section 6.1), its outcome indeterminate and never re-run automatically (`weaver-coordinator-gate-contract` section 5), a gate's death never yielding `Killed { by: unload }` | S4: a turn in flight closes `Stopped { reason: fault }` and its caller is answered an error (B). S5: the wind-down, which has no dialer, closes `Stopped { reason: fault }` with no answer. Either way the leave goes on turned forced (A), the wind-down being unable to run, and still takes the save point | as in S2 |
| S6 | the lower meets no answer: the coordinator loop closes its end and reaps the gate, inside the lower bound, 10 s (`LOWER_BOUND_MS`), and the save point's legs go on | a `fault` authored; the save point's legs go on, needing no SPU; the release reads `release.spu` `Unconfirmed` | as in S2 |
| S7 | - (the gate already lowered) | a `fault` authored before `unload`, `release.spu` `Unconfirmed` (I9) | as in S2 |
| S9 | - (the gate lowered) | a `fault` authored; the retried leave's release reads `release.spu` `Unconfirmed` | as in S2 |
| S10 | the lower meets no answer: closed and reaped inside the lower bound, 10 s (`LOWER_BOUND_MS`), the force going on, and a tool call out still open at the gate is closed `Killed { by: fault }`, as in S3 except that inside the leave the worker kills `tools/` and does not wait (section 6.1), its outcome indeterminate and never re-run automatically (`weaver-coordinator-gate-contract` section 5), a gate's death never yielding `Killed { by: unload }` | a `fault` authored. The turn is cancelled as the force does. `release.spu` `Unconfirmed` | as in S2 |

**Transitions: the loop breaking inside a run**, on the operator's approval of 2026-12-28 (`weaver-coordinator-loop-contract` section 3.3, invariant 10). No state is added.

| State | The loop breaks, or does not end its pass after the operator's stop |
|---|---|
| S2 | nothing at that moment: the next request finds it, a turnless `fault` `loop_broken` is authored, a fresh copy is started, and the request is served by it. Where the copy does not start, a turnless `fault` `loop_not_started` follows and the request is refused, naming no turn: S2 without a loop, as below |
| S3 | a `fault` `loop_broken`, the turn closed `Stopped`, for the loop's break or, where the pass had halted before it, for what halted it, its caller answered, a fresh copy started: S2. A copy that does not start is a `fault` `loop_not_started`, and the run stands in S2 without a loop: each later request tries one start and is refused where it fails, and an unload runs as from any S2 |
| S4 | as in S3 without a fresh copy, the wind-down running without the loop: S5 |
| S5 and after | no loop runs |

**A gate that ends for a lost shell-con is not the gate's death of the table above**
(`weaver-shell-con-Spec` section 12.4). Its last word is `{"fault":"shell_con_lost"}`
and the folder is gone, so in every position the coordinator loop authors the `fault`
with that line, closes a turn in flight `Stopped { reason: fault }`, takes no save point
and ends service, the run unwinding to S8b. A leave under way turns forced. So does a
save point whose files save meets the loss: `save-point` refuses `SavePointNotTaken`
naming `files` and `shell_con_lost`, and `unload` answers as a forced leave. Where a
forced leave of an agent with a shell-con took no save point, the verb says on standard
error and in `admin.log` that the next load goes back to the last one, state and files
together, since `Unloaded` does not say it.

**(A) A graceful unload with the gate or the SPU dead turns forced from where it stands** (the operator's ruling of 2026-10-09, on #1): it skips what it cannot do, the quiesce and the drain's refusals without a gate, the wind-down without an SPU, still takes the save point, and records its outcome forced with no `forced_by`, the cause being the dead organ's as a bound's is the clock's, the graceful caller's cause kept (I2). **(B) The SPU dying with a turn in flight closes that turn failed** (same ruling): `Stopped { reason: fault }`, the SPU's `fault` recorded, the caller answered an error; later requests are refused `NoResidency`, the standing case for no model resident, through the gate's refused close "no model is resident" (`weaver-gate-world-contract` section 5), until the unload, and the run stands. An SPU already dead does not die again: a run with no model resident meets no second SPU death.

**A load's rollback (S1 x `Leave`).** A load that fails after its enter directs a forced
leave to undo a run that never served. **The coordinator loop tells it by the directive,
not by its position**: the rollback's `Leave` carries `rollback: true` (Codex on #109,
round 28), because a `Ready` landing just after this crate's enter deadline leaves the
coordinator loop `Entered` while this crate rolls back, and a forced `Leave` alone would
read there as a sole force and take a save point. For a `Leave` with `rollback` true, in
any position, `Entered` included, the coordinator loop takes no save point and runs no
wind-down, lowers the gate at once, releases what it admitted, and, on a serving
binding, authors `unload` with `forced` true and the load's cause. Diagnostic keeps its
own bracket rule (the coordinator loop's Spec 6.1.1). `unload` carries the load's cause,
and, `load` being on the trace, the marker stands `Open` on that run (the operator's
ruling of 2026-10-08 on #99, K1), so the next load records `NoCleanUnload`. A rollback
before `load` is on the trace leaves the marker as the load found it, and the next load
records whatever reset that marker carries (section 4, the marker-write rule). It is
exempt from I2 by name: a run that never served is not an unload. **The rollback ends
the cgroup its own load made** (section 6.1, ownership is the record's), whatever the
marker says: a rollback before `load` is on the trace leaves the previous run's marker
standing, and the cgroup and its record are still this load's. It writes the marker
first and then, once the run lock is free, runs that cgroup's end (section 6.1). **The
rollback's bound is stated here once**, and every other document cites it: past the
enter's bound, a rollback holds the load at most the leave's bound, the
escalation's forty-five and the run end's containment bound for the agent's cgroup to
empty (section 6.1), 225 seconds in all and 345 where the declaration elects a shell-con
tool, before the load answers.

**Why there are two unloads**, on the operator's word of 2026-10-09. The graceful unload
lets the agent finish its thought before it goes down: the turn in flight completes, then
the wind-down summarizes for resumption, then the save point is taken. That may take a
while, and it is meant to, which is why the drain and the wind-down carry no bound by
default. Where it is too long, the operator chooses the force, giving up the thought in
flight and its output to bring the agent down now, the state up to that point still
saved. The choice is the operator's, and a declared drain or wind-down bound is the same
choice made in advance, for an operator who will not stand watch.

**The graceful unload (`unload`): drain, finish, wind down, save, down.**

1. This crate takes the invocation lock and **holds it until it concludes**, and directs `Leave{cause}` (S4).
2. Where a tool call is out at the gate, the coordinator loop first sends
   `ToolInterrupt` on the open execution, the one frame the gate accepts during an
   execution besides its continuation and the cancel (the first outcome wins; S4 x tool
   return). Then, once the turn in flight has finished (step 3), or at once where none
   runs, it sends `Quiesce` (`weaver-coordinator-Spec` section 6, item 1): the gate
   closes its listener, closes connections owed nothing, stops reading, flushes every
   frame it admitted, then answers `GateQuiesced`. The coordinator loop refuses each
   flushed frame through the gate, recording it.
3. A turn in flight finishes what it can without further input, a call interrupted at step 2 recorded interrupted and the turn going on without its return, and the turn's answer goes to its caller (S4 to S5).
4. The wind-down turn: the coordinator loop asks the model to summarize for resumption,
   one generation, its calls not sent; the request and the summary are on the record and
   in state (S5 to S6).
5. `Lower`: the gate answers `GateStopped` after every owed response is written, then drops the relay.
6. The leave save point's four legs (write, answer, acknowledge, finished); the
   coordinator loop authors `save_point` on the finished answer.
7. The coordinator loop releases the SPU and the member (S7), authoring a `fault` for an
   SPU that dies in its release, and reads the recorder's depth, reporting any pressure,
   then authors `unload`, the run's terminal event, carrying the release outcome, drains
   the writer's queue to the stream, and answers `Left{save_point, forced}`. **The
   definition of `forced`**, the one every other document cites: `forced` on `unload`
   and on `Left` is the leave's state at its end, never the directive it began as, true
   where the leave was directed forced, joined, a declared bound passing, or a dead gate
   or SPU (a `force-unload` directing it, one joining it, the bounds below, or ruling
   (A) of the organ-death table), and false for a leave that stayed graceful; where a
   bound or a dead organ turned it, the cause stays the graceful caller's and no
   `forced_by` is named.
8. This crate concludes (the conclusion, below), as its outcome table gives for the `Left` answered: S0 where the marker closes `Closed`, S0d where it stays `Open`.

**Diagnostic setup can still be pending when the load rolls back.** The
coordinator loop's Spec 6.1.1 DIAGNOSTIC-SETUP-ROLLBACK requires the worker to hear that
forced rollback during identity, Admit, Open and elected classifier readiness. Its
original Enter may close NoResidency because rollback withdrew the aggregate;
that answer is not a cleanup receipt. Admin still waits for the rollback's Left
or escalates under the existing S1 bounds above. The worker's shared Leave
interval starts at rollback acceptance and is not renewed by setup settlement.
The invocation lock, marker rules, escalation and owned cgroup end are unchanged.

**The conclusion: any caller answered `Left` concludes**, on the operator's ruling of
2026-10-09 recorded on #1. Every admin invocation the coordinator loop answers with the
leave's `Left` concludes the same way, whichever way it came to be answered: the
graceful holder, a sole force, or a force that joined. **It takes the invocation lock
first**, the holder already holding it and a joined force waiting behind the holder,
and, holding it, reads the run's marker by section 4's marker-write rule: where the rule
leaves the marker alone, it writes and publishes nothing, runs the end of the agent's
cgroup only where the record names it made for this run (section 6.1, ownership is the
record's), and, once the run lock is free, prints by `show`'s ladder: `Unloaded` where
the agent's cgroup holds nothing, `InTransition` naming what it holds otherwise (rung
(iv), section 6.1). Otherwise, still holding the invocation lock, it waits for the run
lock to free (S8a), so no `load` can start a new run in the gap, then kills and removes
the agent's cgroup (section 6.1, the run end), then publishes the room, the reported
save point as reported where its `event_run` is the run the marker stands open on and as
recovered otherwise (S17, the operator's ruling of 2026-10-14 on #140), and acts as the
row below for the `Left` it was answered. **A marker closed for a run is never
rewritten**, so the conclusion is idempotent per run, and the join is only a second way
a caller comes to be answered `Left`.

**The conclusion's outcomes, exhaustive.** Every `Left` the coordinator loop can answer
(`weaver-admin-coordinator-contract` section 3, the leave) has one row. A `Left` the
table lacks is a defect (section 10). **The printed column holds for the leave's own
caller and a force that joined it**: each waits for the run lock before it prints, so
`Unloaded` is true, and a failed publication refuses whichever met it. **Every row that
publishes or prints `Unloaded` passes the run end first** (section 6.1): where its kill
does not empty the agent's cgroup within the containment bound, or its removal fails,
the conclusion refuses `WorkerWouldNotExit` or `BoundaryUnverified` in place of the
row's printed answer, publishing nothing and writing no marker, and the next `unload`
concludes the run. The rollback's `Left` reaches the load invocation alone, which prints
its own refusal.

**The keys, tested in this order, so every `Left` matches exactly one row** (Codex on #109, rounds 35 and 36): (1) the leave is the load's own rollback, which only the load invocation that directed it is answered; (2) the territory judges; (3) `Left.no_state`; (4) a save point reported; (5) its `event_run` the run the marker stands open on; (6) its publication landed, a manifest line appended for it after its published copy read back to its digest (section 6, #157); and `Left.forced` where a row splits on it. A key a row leaves blank is not tested there.

| Rollback | Territory judges | `no_state` | Save point | `event_run` this run | Published | `forced` | Publication | Marker | The next load's reset | Printed |
|---|---|---|---|---|---|---|---|---|---|---|
| yes (S1 x `Leave`, a `Leave` with `rollback` true) | | | none | | | true | none | before `load` is on the trace, as the load found it; after, `Open` on the run (K1, below; section 4, the marker-write rule; exempt from the conclusion and from I2) | the cause the marker found carries, or `NoCleanUnload` after `load` | the load's own refusal |
| no | no (K5, the operator's ruling of 2026-10-08 on #99; section 3, a force does not depend on the territory) | | reported or none | | | true | none: nothing is written into an unjudged territory, the room's files waiting for a load, which judges it first | `Forced` | `ForcedUnload` | `Unloaded`, the run ended |
| no | yes | true: no state to keep (every diagnostic binding, and a serving run with no member seam) | none | | | either | none: the run has nothing to keep | `Closed` (I4: nothing was lost) | none | `Unloaded` |
| no | yes | false | none: not taken (a leg missed, or the member dead) | | | true (sole, joined, past a declared bound, or a dead gate or SPU) | none | `Forced` | `ForcedUnload`, the latest published save point restored | `Unloaded` |
| no | yes | false | reported | no | | either | the room's files, the reported one as recovered: no position, ordered by the member's own count, never as the reported save point (S17) | left `Open` (the marker closes clean only for this run's own save point, section 6) | `NoCleanUnload` | `Unloaded` |
| no | yes | false | reported | yes | yes | either | the reported save point | `Closed` | none | `Unloaded` |
| no | yes | false | reported | yes | no | either | none lands; the file stays in the room | left `Open` | `NoCleanUnload`, the room's file recovered or named unpublishable | refuses `SavePointNotTaken` naming `published` |

**The `save-point` verb's publication** (S17, the operator's ruling of 2026-10-14 on #140) has rows of its own, keyed by whether the reported `event_run` is the run the marker stands open on, read by section 4's marker reading under the verb's invocation lock (a marker that reads other than `Open` is no match; one that does not read refuses `BoundaryUnverified` before anything is published, the file left in the room for the next verb), then by whether the report's file published, its line appended after its published copy read back to its digest (section 6, #157). The verb writes no marker.

| `event_run` the marker's run | Published | Publication | Answer |
|---|---|---|---|
| yes | yes | the room, the reported save point as on demand, with the event's position | `SavePointTaken` with the report |
| yes | no | what lands; the reported file stays in the room for the next verb | refuses `SavePointNotTaken` naming `published` |
| no | | the room, the reported file as recovered: no position, never as the reported save point | refuses `SavePointNotTaken` naming `published`: no save point of this run was published, the file standing as recovered and said so in `admin.log` |

**Combinations the coordinator loop never answers, each unreachable and why:** a
rollback that is not forced, or that reports a save point (a rollback's `Leave` carries
`forced` and takes none); an unjudged territory with `forced` false (an unforced verb
judges the territory before it directs a leave and refuses `BoundaryUnverified`, so no
graceful `Left` arrives there); `no_state` true with a save point reported (a run with
no state to keep takes none); and `no_state` false with no save point and `forced` false
(a leave that stayed graceful and missed its save point answers `SavePointNotTaken`, not
`Left`, below).

**The agent's files are the save point's first leg** where a call of a shell-con tool
ran since they were laid or saved (`weaver-coordinator-Spec` section 6): a save that
fails is a missed leg, named `files` with its word, the state member not asked, and
every row below that speaks of a missed leg speaks of it.

A leave that stayed graceful whose save point is not taken answers no `Left` (a leave a join, a declared bound or a dead gate or SPU turned forced comes down as the forced rows above): it refuses `SavePointNotTaken` naming the leg and stops in S9, the marker `Open` and the run standing (S6 x member misses a save-point leg). **A leave refused in S7** (`DescriptorsUnusable`: the record's writer failed, or its drain did not write `unload` to the stream by the shared deadline; or any first refusal of the unwind, which runs whole and is answered at the seal, the lower's or a release's, `weaver-coordinator-Spec` section 6) answers no `Left` either; this crate tells it from a refusal met with the run standing (`OutOfOrder`, `SavePointNotTaken`, `ActivityNotAtRest`, `Unauthorized`) by its case, the worker leaving with its record unclosed: this crate concludes conservatively, as for no answer, publishing nothing, the marker left `Open` (the next load's reset `NoCleanUnload`, the room recovered then), and the run's processes ended by the escalation where they still stand (S8b, S11). A caller answered no `Left` concludes nothing (S8, S11).

**The forced unload (`force-unload`): stop the work, keep the state.**

- **Sole**, it taking the invocation lock: it directs `Leave{forced}` (S10). The gate is lowered at once, with no drain; the turn is cancelled and recorded as a stop with `reason: unload`; there is no wind-down; the leave save point is taken as at any unload; the SPU and the member are released, then `unload` is authored with `forced: true`, last; the answer is `Left{forced: true}`, and the force concludes (the conclusion).
- **Joining**, the one overlap the envelope admits (`weaver-agent-PRD` section 6.1), the
  invocation lock held by a graceful unload in S4 to S7: `JoinLeave{cause}`, lock-free.
  The coordinator loop turns the pending leave forced from where it stands, skipping
  what remains of the drain and the wind-down, records the joining cause as `forced_by`
  on `unload` where this join is the first force to turn the still-graceful leave forced
  (a later join, or one into a leave a declared bound already turned forced, gets the
  same `Left` and is not named), and answers both dialers with the same `Left{forced:
  true}`. Both conclude (the conclusion): the lock holder first, holding the lock, and
  the force after it, finding the marker closed and changing nothing. Each prints only
  once the run lock has freed and the run end has passed (section 6.1), so `Unloaded`
  always means the processes are gone. From S7 on, the leave's outcome being fixed, a
  join the coordinator loop holds at the seal is answered the `Left` as it stands,
  adding nothing to the record, and concludes all the same. **Behind the lock, a force
  that finds the marker open on another run escalates nothing of it** (section 4's
  marker-write rule (c). The Planner's ruling of 2026-10-12 on #126): a `load` that took
  the lock between the holder and the force, outside the envelope, opened a run the
  force did not join, so the force, reading the marker first under the lock, writes
  nothing and ends nothing, the agent's cgroup and its record being that load's (section
  6.1, ownership is the record's), and answers by `show`'s ladder where the run lock
  frees within the after-left wait, `Unloaded` only where the agent's cgroup holds
  nothing too (rung (iv)), and `AgentRunning` where it is still held, never `Unloaded`
  over a run that stands or what one left. **The force reads the holder's verb, never
  infers it** (the operator's ruling of 2026-10-09, on #1, after rounds 33, 41 and 44
  each met an inference that failed): the exclusive holder of the invocation lock
  records its verb beside the lock (the lock's verb, above), and a force that finds the
  lock held reads it, holding nothing. Where the verb is `unload`, the force joins: over
  the socket where one answers, a `JoinLeave` refused `OutOfOrder` meaning only that the
  unload has not yet directed its leave, retried every second while the verb stays
  `unload`. And past the seal, no socket answering, it waits in two waits split by the
  run lock. **While the run lock is held**, the worker still in S7's legs or, in S8a, a
  member still standing after it, it waits at most the leave's bound from finding no
  socket, and past that bound escalates (S11), ending the processes lock-free and then
  concluding under the lock by the marker-write rule. **Once the run lock is free** and
  the holder is concluding (S8a, publishing), it waits for the invocation lock with no
  deadline and no escalation, a publication being bounded by its size and not by time
  (section 6). **Its answer, once its wait ends with the run lock free, is the ladder of
  section 3, rung (iv): `Unloaded` where the agent's cgroup holds nothing too, nothing
  being resident, and `InTransition` naming what it holds otherwise (section 6.1).** It
  does not read the marker: its job, ending the run, is done, and the unload's
  publication outcome belongs to the unload's own caller, refused `SavePointNotTaken`
  where publication failed, and to the marker, which tells the next load. **Where the
  verb is anything else** (`load`, its rollback included, `save-point`, `restore`,
  `stop`, `force-unload`), or the record cannot be read at all while the lock is held
  (an I/O error, as distinct from a record that does not yet name the holder, which is
  read again, the lock's verb, above), the force refuses `InvocationInFlight`, one
  command at a time being the caller's to keep (`weaver-agent-PRD` section 6.1). So no
  caller but the load is ever answered a rollback's `Left`, and `Left` needs no rollback
  flag.
- **A silent coordinator loop**, the one escalation that holds no `Left` and so the one
  that writes `Forced`: a join unanswered within the join bound ends the run's processes
  without the lock (S11, phase a), so I3 holds, **then** takes the invocation lock
  behind the concluding holder (phase b) and writes `Forced{run}` by section 4's
  marker-write rule. The lock holder reads end-of-file and, answered no `Left`,
  concludes nothing, and the marker stands `Forced`, the escalator's. An escalation that
  holds a `Left` concludes by that `Left`'s outcome row (the after-left wait, below).

**Outside the envelope: the conservative answer** (`weaver-agent-PRD` section 6.1, on the operator's ruling of 2026-10-09). An admin invocation killed mid-command (S1, S4 to S8, S10, S11) releases the invocation lock with the kernel, and no later command takes over its work: the run finishes or dies on its own, and the next load recovers, publishing any finished save point as recovered and recording the reset the marker carries. A verb that finds the lock free there answers as follows, and nothing else:
- `load` meets the run lock, held by the run's constituents: refuse `AgentRunning` (I8).
- `unload` observes first (section 3, `unload` ends it): where the coordinator loop
  answers `InTransition`, a leave already pending, it refuses `OutOfOrder` and directs
  nothing, the leave finishing on its own and `force-unload` the recourse; where no
  worker listens, it ends what holds the run lock by the escalation, as for a run that
  never entered.
- `force-unload` directs `Leave{forced}`: where the coordinator loop refuses it
  `OutOfOrder`, a leave pending or a run never entered, it ends the run's processes by
  the escalation (S11) and writes `Forced` by section 4's marker-write rule; where no
  worker listens (S8b, the worker already gone), it ends what holds the run lock by the
  escalation and leaves the marker as it stands, the worker's death being no operator's
  force. Either way force still ends whatever stands within its bound (I3).
- `save-point` refuses `OutOfOrder`; `restore` refuses `AgentRunning` while the run lock is held, as `load` does, and once it is freed recovers the room first and names the save point for the next load, as from S0d; `show` answers by the ladder of section 3.

The label this gives may be conservative, `NoCleanUnload` or `Forced` where the state was in fact kept, and never `Closed` where it was not; a finished save point left in the room is always recovered. A scenario that needs more is filed on #110, not specified here.

**The seal: S7's own steps.** S7 runs these steps in order:
1. the outcome fixed, the save point taken or missed;
2. the coordination socket's pathname unlinked, so no new dial reaches the coordinator
   loop;
3. the accept backlog drained with non-blocking accepts: a `JoinLeave` held to step 7, any other directive answered `OutOfOrder`, and, where the pending leave is a rollback's (`rollback` true), every held `JoinLeave` and forced `Leave` answered `OutOfOrder` too, so the force refuses `InvocationInFlight`;
4. the SPU and the member released, an SPU fault authored;
5. `unload` authored, the recorder's depth read before it;
6. the writer drained;
7. `Left` answered to the leave's own dialer and to every held `JoinLeave`, a rollback's `Left` to the load's own dialer alone;
8. the listening descriptor closed, a close discarding any backlog not yet accepted, which is why the drain at step 3 comes first;
9. the worker exits, the run lock freeing (S8a).

A join after step 2 finds no socket and waits for the unload's conclusion (the forced unload, joining). A held caller is answered at step 7, after the drain, the normal answer point, so a `Left` always means everything admitted reached the stream (`weaver-admin-coordinator-contract` section 4); a worker that dies at steps 3 to 6 leaves its callers unanswered, which is S8b: no `Left`, no conclusion, and the recovery above.

**Invariants.** Every transition above keeps all of these, and an ordering is checked against them.

| # | Invariant | Held by |
|---|---|---|
| I1 | **One owner.** One admin invocation mutates the agent at a time, by the invocation lock: a graceful unload holds it from its first step to its conclusion, and a force beside a holder acts lock-free only through the coordinator loop (`JoinLeave`) or through process ends. **The lock carries its holder's verb**, which a force reads before it joins (the forced unload, joining). **The conclusion is serialized by the lock and idempotent per run**: every caller answered `Left` takes the invocation lock first and holds it while it reads the marker, waits for the run lock and writes, so no `load` starts a run in between, and section 4's marker-write rule governs every marker write. | the lock; the conclusion |
| I2 | **Agreement.** For any run that ends with `Left`, the `unload` event's `forced` and the `Left` answer's `forced` agree, each the leave's state at its end and not the directive it began as, the marker is the conclusion's outcome row for that `Left`, `forced_by` names the first force that turned a still-graceful leave forced (a join into a leave a declared bound already turned forced, or from S7 on, adds none). A run with no `unload` event never answered `Left`, and its marker is `Open` or `Forced`; a worker that dies in S7, before `Left`, `unload` authored or not, is S8b as far as this crate can tell, and its marker stays `Open`. A load's rollback (S1 x `Leave`, below) is exempt by name. | both unloads; `Left.forced`; `forced_by` |
| I3 | **Force always ends the run within a bound, measured from the moment the force can act**: the leave bound for a coordinator loop that answers, plus the escalation for one that does not, plus the run end's containment bound (section 6.1), past which it refuses `WorkerWouldNotExit`, a join turning the leave forced at once. A force meeting a holder that is no `unload` refuses `InvocationInFlight` (commands one at a time, `weaver-agent-PRD` section 6.1), and one finding the lock free mid-transition ends the run by the escalation (outside the envelope, above). The escalation applies to an unanswered join, and **the kill never waits on the invocation lock**: an escalator that joined, holding no lock, ends the run's processes lock-free (S11, phase a) and only then takes the lock to write the marker (phase b), while an escalator that already holds the lock, a sole force or a bounded `unload` timing out, kills holding it (section 3, the wait has a bound and an escalation), so phase (a) never leaves the lock free. Every leg from the lower on is bounded, and those bounds sum inside the leave's bound. The drain and the wind-down are bounded only where the declaration sets them (the bounds, below). | the forced unload. The bounds below |
| I4 | **Nothing lost silently.** Any run whose state since its last published save point is not kept leaves its marker `Open` or `Forced`, and the next load records the reset with its reason (`NoCleanUnload` or `ForcedUnload`) on the trace. A `Closed` marker means a save point of this run's state published, or the run had no state to keep (`Left.no_state`, the conclusion's outcomes). | the graceful unload, step 8; the forced unload |
| I5 | **No request untraced.** Every request the gate admitted reaches the coordinator loop and is answered, recorded refused, or recorded as a turn the unload stopped (`turn.closed` `Stopped{reason: unload}`, its connection closed), or as a turn a fault stopped (`Stopped{reason: fault}`, an SPU's death, or a tool execution the run could not contain, which ends service, section 6.1). After `Quiesce` a request not started is answered through the gate. At a `Lower` with no drain, a force's, one not started is recorded refused and its connection closes, and the turn in flight is cancelled and recorded stopped. **I5 holds while the worker lives** (Codex on #109, round 48): the worker is the trace's author and cannot record its own death, so a worker that dies (S8b) ends the trace unclosed, the open turn's `turn.started` with no `turn.closed` being the record that its request was not completed, a request admitted and not yet started going unrecorded, every such caller's connection dropping unanswered, and the next load recording the reset (`NoCleanUnload`, I4). | the graceful unload, step 2, and the lower's record |
| I6 | **Only what this crate published loads.** A save point is loadable only with a manifest line, judged by its bytes; a finished name exists only for an acknowledged save point; the latest is the manifest's highest ordinal that judges sound. | section 6 |
| I7 | **Cache and state agree.** A load or a restore seats only the state member's identity answer and replays nothing; the KV cache is built from it. | the rulings of 2026-10-06 |
| I8 | **A load never ends a run.** A held run lock refuses it and changes nothing. | this section |
| I9 | **Record order.** Within a run: `load` first; then the `admin.act` records the enter handed, in the queue's order; under the `Seeding` binding, the prompt's turnless system message next, then a state-form install's turnless `state.write` events, one per entry in the entries' order, and no turn; `save_point` before `unload`; the release's faults and any recorder pressure before `unload`; `unload` last, the terminal event, nothing authored after it, the depth check after it skipped: the SPU and the member are released first and `unload` carries the release outcome. | `weaver-coordinator-Spec` section 6 |

**The bounds (I3)**, on the operator's ruling of 2026-10-09 recorded on #1. The drain
(S4) and the wind-down (S5) are unbounded by default, and `force-unload` is the
recourse. An agent may declare a drain bound and a wind-down bound, in seconds, in its
declaration's `[lifecycle]` table (`drain-bound`, `wind-down-bound`, per
`weaver-types-Spec` section 2), which this crate parses and passes to the coordinator
loop on the enter (`EnterPayload.drain_bound`, `wind_down_bound`, each absent where the
declaration is silent), the coordinator loop's only source; **the coordinator loop
answers them back on `Observe`, on `LoadFacts`** (`weaver-types-Spec` section 4.2), and
this crate's unload reads its graceful deadline from that observation before it directs
the leave and never parses the declaration again, so its deadline and the coordinator
loop's timing agree by construction (the Planner's ruling of 2026-10-12, B3), a missing
word reading as undeclared; where it does, a leg past its bound turns the leave forced
from where it stands, with no `forced_by`, the cause staying the graceful caller's. This
crate's wait follows: with no bounds declared, a graceful unload waits for `Left`
without a deadline, a force joining lock-free so I3 holds; with one declared alone, it
waits without a deadline too, the other phase being unbounded; with both declared, its
bound is the drain's plus the wind-down's plus the leave's bound. **Where the
observation taught no bounds**, the coordinator loop silent (`Unanswered`), the leave is
directed as above under the forced bound, the leave's bound from its dial, so a graceful
unload against a silent coordinator loop is bounded (I3). Each declared bound is a whole
number of seconds above zero. The drain is the wait for `GateQuiesced` and the turn's
finish together, so a declared drain bound covers both. The legs from the lower on (the
lower, the save point's four legs, `unload`, the release) are bounded each, as
`weaver-coordinator-Spec` section 6 names them, and sum inside the leave's bound. A
join's escalation bound is the leave's bound: a joined forced leave still takes its save
point, whose answer leg is 120 seconds.

**The leave's bound** is 150 seconds, and 270 for an agent whose declaration elects a
tool of shell-con's, whose files the save point saves first under `FILES_BOUND_MS`, 120
seconds (`weaver-shell-con-Spec` section 12.3): one function of the floor,
`leave_bound_ms`, that this crate and the coordinator loop both call. This crate reads
the declaration as it stands at the verb, and one that does not read is taken to elect
one, the longer wait abandoning no save. A run whose `shell-con/` stands has the longer
bound whatever the declaration says by then. `save-point` waits the same bound for its
answer. These bounds run from the moment the force can act.

**Two locks the kernel holds answer the two questions a per-invocation crate cannot keep
across verbs**, per the operator's ruling of 2026-10-03 on #50. Both stand in the
agent's **run directory**, `<coordination-root>/weaver.run/<agent>/`, which every verb
makes, before it takes a lock, owned by root, mode `0755` and writable by no one else,
under a parent `weaver.run/` that is root's too. **The run directory has its own
namespace**, which no agent name can produce: an agent's runtime directory is
`weaver-<agent>/` and a name carries no `.`, so `weaver.run/` is never any agent's,
where `weaver-run/` would be the runtime directory of an agent named `run`, and
`weaver-<agent>-run/` that of an agent named `<agent>-run`, each owned by that agent.
Each is a record lock the kernel holds and releases when its last holder is gone, so
neither can go stale the way a pidfile does, and they are of two kinds because they
answer for two kinds of holder: the invocation lock is a classic POSIX record lock,
owned by one process, never inherited by a fork, and named by `F_GETLK` with its
holder's pid, and the run lock is an open file description lock (`F_OFD_SETLK`), owned
by one open file description that every process of the run shares. **They stand in a
root-owned directory and not the agent's runtime directory** because the agent owns that
one: a process of the agent's could unlink a lock file there and leave the next `load`
finding a free lock on a new file while the worker still held the old, starting a second
worker of one agent.

- **The invocation lock**, on `admin.lock`, says whether an invocation is changing this
  agent now, and **carries its holder's verb** (the operator's ruling of 2026-10-09, on
  #1): **every invocation that takes it exclusively writes its verb**, as `<verb> <pid>`, the
  file's whole content, under the lock (`load`, `unload`, `force-unload`, `save-point`,
  `restore`, `stop` and `validate` among them), truncating whatever the last holder left, and a reader holding nothing
  takes the verb only where the content's pid is the holder `F_GETLK` reports, the classic
  record lock naming its holder's pid, so a stale or half-written record reads as no
  verb. **A reader retries a record that does not name the holder** (Codex on #109,
  round 45): while `F_GETLK` reports the same holder pid and the record is empty,
  partial or still the last holder's, the window between the holder's lock and its
  write, it reads again every 100 ms (round 46). The wait ends when the
  record names that holder, and the reader acts on its verb, or when the holder changes
  or releases, and the reader starts again. **A record that does not write never stops
  the take, and one holder unnamed for five seconds is refused** (the Planner's ruling of
  2026-10-12 on #126; I3): a taker whose `<verb> <pid>` does not write, the run directory
  full or failing, holds the lock and goes on, naming the failure on standard error, so
  a force is never blocked by its own record; a reader that finds one holder still
  unnamed past five seconds, a write following its lock by microseconds, reads it as a
  verb that is no `unload` and refuses `InvocationInFlight`, the conservative outcome,
  the operator's recourse being to end that holder; a record naming the holder with a
  verb this admin does not know, one of another version, is refused at once the same
  way. **The run directory is made before either lock is taken**: every verb's
  first act after the name check and the root's admission, `show` and `validate`
  included, makes `<coordination-root>/weaver.run/` and `weaver.run/<agent>/` beneath it
  where they are absent, which they are at an agent's first invocation and after every
  reboot clears `/run`, and judges them where they stand, opened without following a
  link and set to root's ownership and `0755` as the start step sets the runtime
  directory. **`coordination-root` and every directory above it are held closed first**,
  by section 9's ancestor rule, or the verb refuses `BoundaryUnverified` naming the
  directory, since a principal that could write the coordination root could rename
  `weaver.run/` away and leave the next `load` a fresh `run.lock` while a run still
  holds the old one. Every verb but `show` then takes the invocation lock exclusively
  and holds it until it exits, and an invocation that finds it held exclusively refuses
  `InvocationInFlight` before touching anything, but for `force-unload`, which joins,
  waits or escalates as 3.0's forced unload states. **`show` holds it shared for the length
  of its observation**, taking a shared lock without waiting: where an exclusive holder
  stands, the shared lock is refused and `show` answers `InTransition` at once, without
  dialing, because before the worker exists there is no socket and once it exists the
  coordinator loop serves one connection at a time and the load's enter holds it. Where
  the shared lock is granted, no load or unload can begin until `show` has read the run
  lock and observed the worker, so its answer cannot straddle a transition. **A verb
  that wants the lock exclusively tries it without waiting and, refused, reads the
  holder's kind from `F_GETLK`'s `l_type`**: an exclusive holder is another transition
  and the verb refuses `InvocationInFlight` at once (a `force-unload` instead joining or
  waiting, per 3.0), and a shared holder is a `show` and the
  verb retries, re-reading `l_type` before every attempt, for at most `show`'s own
  bound, the dial's, a read being no transition. A holder that changes between the read
  and the next attempt is judged afresh on that attempt, so a shared hold that gives way
  to an exclusive one turns the wait into the refusal. **So does a force's read of the
  holder** (#125): a `force-unload` refused at once by an exclusive holder that then
  reads a shared one has met a `show` that took the lock in the gap, and takes again,
  its wait for readers still the one bound; only a take that waited the bound out
  refuses with readers named. **A poller can starve the
  exclusive taker, and the behaviour is stated**: Linux record locks give a waiting
  writer no priority, so back-to-back `show` calls can keep a shared hold standing past
  the bound, and the verb then refuses `InvocationInFlight` with the cause named as
  readers holding the lock, the caller retrying after its poller pauses. A caller
  polling `show` during a long load is therefore answered that a transition is in
  flight, and never refused or left to time out. **No child of the invocation holds
  it**: its descriptor is opened close-on-exec and a classic lock is not inherited by a
  fork, so it is released the instant the invocation exits, whatever its children do.
- **The run lock**, on `run.lock`, says whether the run stands, and **the agent is
  running while any of its constituent processes, the worker or the state member, holds
  the run lock's open file description.** The start step opens `run.lock`, root-owned
  and mode `0600`, for writing and takes an exclusive open file description lock on it,
  without waiting, before it forks anything. Each of the two children inherits that
  description at its fork and carries it across its exec at a fixed descriptor number, 9
  for both, so the lock is held from before the first fork until the last of the two
  exits, and the kernel releases it then, however each one ended. **Nothing waits for a
  child to take it**: a child exists only after the lock is taken and holds it from its
  first instruction, so no interval leaves a constituent alive with the lock free, and a
  `SIGKILL` of the invocation at any point leaves whatever it has already started
  holding the lock, for a later `unload` to end, per below. The invocation's own copy
  closes when it exits, which releases nothing while a child holds the description.
  **Each constituent marks its descriptor close-on-exec as its first act** and never
  passes it on, so no organ the worker forks inherits it, the organs being bound to the
  worker by their death signal instead, per `weaver-coordinator-Spec` section 2.2, and no
  process outside the run holds a writable descriptor to root's file. An organ outliving
  the worker by the instant its `SIGKILL` takes is not a run. **A description lock is
  dropped only when the last descriptor referring to that description closes**, so a
  constituent that opens `run.lock` again, or closes a duplicate, releases nothing,
  where a classic lock is dropped by its holder's close of any descriptor of the file.

**The order within a load is stated, because the setup happens before the worker
exists.** The invocation lock is taken first. The run lock is then taken by the
invocation itself, without waiting, and where it is held the load refuses
`AgentRunning`, or `Unanswered` where the worker is silent, and touches nothing: a load
never ends an existing run. Everything the start step does next, repairing the runtime
directory, clearing a dead worker's names (after a sealed leave there is none, the
coordinator loop having unlinked its own, which the step meets as a clean directory),
opening the record's intake (section 5), asking PID1 for the agent's scope and moving
into it, making the agent's cgroup beneath it (section 6.1), standing the member, and
forking the worker, happens holding both locks, which is what makes clearing safe: no
other invocation can start a constituent while this one holds the invocation lock, and
no constituent of an earlier run holds the run lock this one took. Taking the run lock,
rather than reading it free, leaves no interval between the read and the first fork.

**A held lock says the run stands and nothing about its lifecycle state.** A held lock
may be a worker that has not yet answered enter, one serving a turn, or one unwinding
after leave, and apex section 6's states distinguish exactly those, so reading it as
loaded-and-idle would be this crate inventing a fact, and would contradict the charter's
rule that the state publishes only on a ready aggregate.

**So `show` answers through the observation exchange, as of 2026-09-04, and residency is
read only where no worker answers.** `show` dials the agent's coordination socket and
opens `Observe`, per `weaver-admin-coordinator-contract` section 3, and what returns is the
coordinator loop's own word: `Unloaded` before any enter or after a leave, `Idle` or
`Active` with the load's facts beside it where a run stands, read from the run and never
from the record, and `InTransition` while a leave is pending (3.0, `show` in S4 to S7
and S10). **Those facts are `LoadFacts`, which overlaps the `load` event and is not its
shape**, per `weaver-types-Spec` section 4.2: it carries the session, run and artifact
the event carries in its envelope or not at all, and lacks the event's stack, lineage
and reset, so a consumer that stores both stores two shapes. Where the run lock is free
there is no worker and no exchange to open, and this crate answers from that absence
without dialing, by the ladder's rung (iv): `Unloaded` where the agent's cgroup holds
nothing, `InTransition` naming what it holds otherwise (section 6.1). That is the one
place the lock is read, and it is read as the absence of a worker and not as a state.
**Where the lock is held, `show` names the run's constituents beside the coordinator
loop's word**, on toddwbucy/WeaverWeb#15: the pid of every process holding the run
lock's description, the worker and the member, from the holder scan the escalation runs,
sorted and each named once, so a caller can check that every one sits in its own
containment. A **`Unloaded` is answered only once the run lock is free and the agent's
cgroup holds nothing** (section 6.1, C2), `AgentState::Unloaded` meaning nothing
resident, which `weaver-admin-PRD` section 4.2 publishes only after the run exits: while
the lock is held, no worker answering (a run that never entered, a worker dead while the
member still holds the lock, a worker past its seal) and a worker answering `Unloaded`
(a run never entered) each print `InTransition` with the standing constituents named,
which is truthful, and the caller ends it with `unload` or `force-unload`. **`show`'s
answer is one ladder**, and every `show` cell of section 3 cites it rather than
restating it:
- **(0)** another invocation holds the invocation lock exclusively: `InTransition` at
  once, without dialing.
- **(i)** a worker answers `Observe`: its word, `Idle` or `Active` with the load's facts,
  `InTransition` while a leave is pending, and, while the run lock is held,
  `InTransition` with the constituents named in place of an `Unloaded`.
- **(ii)** a worker accepts the dial and does not answer inside the observation's bound:
  `Unanswered`, the wedged observation of section 10.
- **(iii)** no socket at connect, the run lock held: `InTransition` with the
  constituents named.
- **(iv)** the run lock free: `Unloaded`, from that absence, without dialing, where the
  agent's cgroup is absent or empty. Where it still holds processes (section 6.1, A3, a
  run's leftovers after a crash), `InTransition` with them named, for `unload` to end.
  **Empty is `cgroup.events` reading `populated 0`, never an empty listing**: the
  kernel's `cgroup.procs` skips a process mid-exit while `populated` stays 1 through
  its exit's release of its files and memory, an SPU's device context among them
  (measured on 2026-10-15: 646 ms after the kill of a process holding 32 GiB), and a
  listing that fails names nothing too. A cgroup that reads populated and lists
  nothing answers `InTransition` naming none, a `show` a moment later reading what
  the exit left.

**`show` also says how far behind the drive is**, on the operator's approval of
2026-12-29 (`weaver-state-Spec` section 3.1). The worker's answer to the observation
carries the figure in `changes`, between turns alone
(`weaver-admin-coordinator-contract` section 3), and `show` prints it as it came. Admin
reads no file for it.

A name with no root
refuses `NoSuchAgent` as every verb does, and whether a declaration validates stays
`validate`'s own answer, since no verb chains another. No verb answers for more than the
one agent named, admin being one agent's organ on the operator's ruling of 2026-10-01,
and managing several WeaverWeb's or a separate application's.

**A load never ends an existing run, and recovery from a killed invocation is the
caller's, through `show` and `unload`**, the second half of #60, on the operator's
ruling of 2026-10-03 on #72. A load's promise is a run started by this load or a refusal
with nothing changed, so a held run lock refuses it `AgentRunning`, or `Unanswered`
where the worker accepts the observation and answers nothing inside its bound, and it
touches nothing either way. An invocation that ended between taking the run lock and the
enter, by `SIGKILL` now that this crate ignores the catchable signals, leaves whatever
it had started holding the run lock, the member alone, or the member and a worker whose
observation answers `Unloaded`, no enter having reached it. **`unload` ends it, because
ending whatever holds the run lock is `unload`'s own promise**: it acts on the lock and
not on a classification, and a held invocation lock refuses it `InvocationInFlight`, so
it never meets a load still admitting its weights. Where the observation answers `Idle`
it directs leave per below. Where it answers `Unloaded`, or no worker listens at all,
the dial finding no name bound or its connection refused through the dial's whole bound,
no run was entered and there is nothing to leave, so it goes straight to the escalation
below. Where the worker is silent it directs leave all the same: a worker that is truly
wedged is ended by the escalation where the leave has a bound (3.0, the bounds), and
otherwise a `force-unload` joining the leave is the recourse (I3); a leave is never
refused for activity, the coordinator loop draining instead (I5). **The recovery path is
admin-con's**: it reads `show`'s facts and issues `unload`, then `load`, the choice
between leaving a run standing and ending it being the caller's and never a load's.

**The record's instrument stays a test.** `show` on an admitted agent whose run lock is
held by a worker that has not yet answered enter answers through the exchange and
constructs no state from the lock, watched to fail when the verb is made to read a held
lock as `Idle`, which is the invention this clause forbids. Review could confirm the
absence of a mapping and could not confirm that the verb answers the coordinator loop's
word rather than something plausible.

```graph
node: admin-residency-is-not-lifecycle-state
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-residency-is-not-lifecycle-state

edge: grounds
from: admin-residency-is-not-lifecycle-state
to: axiom-harness-integrates-by-the-loop
```

**Two invocations for one agent are ordered by the invocation lock, and a worker's
presence by the run lock.** The in-flight flag that held one transition per agent went
with the map, and the unit-name uniqueness that replaced it went with the init system.
What holds now is the invocation lock: a second `load`, `unload` or `stop` arriving
while one runs refuses `InvocationInFlight` before it touches anything, across the
pre-enter window included, so two loads cannot both start a worker and an unload cannot
end a load that is still admitting its model. The run lock then answers what a later
invocation finds: a worker present or not.

```graph
node: admin-publishes-only-on-ready
kind: assertion
tag: review

edge: asserts
from: weaver-admin
to: admin-publishes-only-on-ready
```

**`load` runs the charter's seven steps in order and the sequence is code
rather than convention.** Authorize the name, validate through section 4's one
inventory, verify the boundary in the same inventory, resolve the session and
open the sink per section 5, run the start step per section 6, dial the worker's
socket and direct enter per section 7, publish. Seven actions, the charter's
own, the bind-and-listen act the earlier form interleaved here having moved to
the worker with the inversion. **The run lock is taken before `validate`, and the save-point publication of section
6 runs under it, after the inventory and before the selection** of the save point to
restore, on the operator's rulings of 2026-10-06 on #1 (the A3.0 items) (item 7): a save point an unclean stop left in the member's
room is published and selectable by the load that follows it, and a concurrent `load`
against an active or a stopped-unload agent refuses at the run lock with `AgentRunning`,
or `Unanswered` where the worker is silent, and touches nothing. The publication adds no step to the seven,
being the inventory's first read of what the load restores. Each step's failure returns a typed
`lifecycle-refusal` and enters the rollback below carrying the step's name.

**`validate` stays the load's front half, and it is left room to grow.** WeaverWeb's
registration is where proper setup is confirmed, and `validate` is the natural command
line for it to call. What it judges is section 4's inventory and nothing more, and its
answer is a `lifecycle-answer` case a later act may widen with the setup facts
registration needs.

**Its answer carries the elected tools' text**, on the operator's ruling of 2026-12-25:
the seated system prompt carries the descriptions of the agent's tools, and admin prints
their exact text so that Weaver Web, or the operator at a root shell, seats it.
`Validated` carries `tool_text`, the floor's text of the tools the inventory's binding
grants (`weaver-types-Spec` section 2.2), and the member is absent where it grants none:
an agent that elects no tool, and a diagnostic declaration.

- **It is made from the inventory's own grants**, the ones a load's enter carries, so
  each number in it is the number the agent's calls are held to. This crate writes no
  word of it.
- **It is a member of this answer and not a verb of its own.** The text needs the whole
  inventory, which this verb takes, and it is read with the agent loaded or unloaded,
  as this verb is asked. The fixed sudo line and the service's `verb` ask already reach
  the verb at every version, so an agent made before the member stands as it is. An
  observer's rule grants neither this line nor the one that installs a prompt.
- **An agent that does not validate prints no text.** So a new agent's loop and schema
  are laid first (section 4), and its prompt is installed after.
- **Nothing compares the printed text with the seated one.** The prompt is state, and
  this verb reads no state. A declaration whose bounds change, or a stack that changes
  the floor's words, leaves the seated prompt saying the old ones: the operator prints
  the text again and installs the prompt again, which replaces all of state (section 4,
  the prompt and the save points).

**`validate` is the load's front half, and the pin is one function.** The
inventory of section 4 is a single function that both the verb and the load
call, so the two cannot drift, which is the charter's one-code-path-entered-
two-ways rule made structural and the call graph the compiler checks.

```graph
node: admin-inventory-one-function
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-admin
to: admin-inventory-one-function
```

**What the call graph does not hold is where the verb stops.** Invoked as a
verb the inventory run ends at the report and answers `Validated`, having asked
the store where the declaration elects one and touched no other seam, and
starting no process, which is a behaviour no signature states and no count of
callers reaches. It is review's and takes its own record, because
a single record tagged for the mechanical half would claim the compiler for
the whole.

```graph
node: admin-validate-starts-no-process
kind: assertion
tag: review

edge: asserts
from: weaver-admin
to: admin-validate-starts-no-process
```

**`unload` runs the charter's three steps, and the third waits on the second.** Direct
leave and await the aggregate, then await the run's exit, the worker's after it answers
left and the member's with it, read as the run lock's release, publishing the member's
finished save points per section 6 once the member has stopped, the leave's own among
them, which the coordinator loop's `Left` answer names, and answer
provisioned-and-unloaded **only once the lock is free and the run end has passed**
(section 6.1). The publication adds no step to the three, being the second step's tail.
The leave is the graceful unload of 3.0: a turn in flight, or a frame the gate admitted,
no longer refuses it, the leave draining both (S3 x `unload`; I5), and the invocation
lock is held from the first step to the conclusion (I1).

**An unload whose leave save point is not finished does not complete**, on the
operator's rulings of 2026-10-06 on #1 (the A3.0 items) (item 6). The coordinator loop
takes the leave's save point before it authors `unload`, per `weaver-coordinator-Spec`
section 6, and where that save point is not finished, the write having failed, the
answer or the acknowledgement having missed its bound, or the member being dead, a leave
that stayed graceful answers `SavePointNotTaken` naming which, authors no `unload`, and
stays entered at rest (a leave a join, a declared bound or a dead gate or SPU turned
forced does not stop there: it goes on to `Left{forced: true}` with no save point and
the marker `Forced`, the outcome table's forced row): the run stays open with its gate
lowered (S9), the constituents keep the run lock, this verb prints the refusal and exits
non-zero, and nothing silent happens. If the member is alive the operator retries
`unload`, which goes straight to the save point, the lower being done, or takes a
`save-point` first (S9 x `unload`, S9 x `save-point`); if it is dead the operator issues
`force-unload`, which attempts the leave save point as at any unload and, where it
cannot be taken, authors `unload` with `forced: true` and closes the marker `Forced`, so
the next load restores the latest published save point with `ForcedUnload` recorded (the
forced unload, sole; I4). The loss is the operator's recorded choice, never this
crate's. **Nor does an unload complete whose leave save point did not publish** (Codex
on #94, round 9), publication being part of taking it: the leave's reported digest must
be among the lines section 6's publication appended at the unload, and where it is not,
a room file past the bound or any publication that does not land, this verb refuses
`SavePointNotTaken` naming the publication, the fifth leg and this crate's own, and
leaves the marker open, so the next load records `NoCleanUnload` and recovers the room's
file or names it as unpublishable, never restoring an older save point in silence behind
an `Unloaded`. A forced unload publishes its save point the same way where it took one,
and where it did not, closes the marker `Forced` (the forced unload, sole). **A leave
whose lock outlives the after-left wait keeps its report** (the #94 survey's S7): the
escalation ends the holders and the reported save point is published as on a lock that
freed, the same refusal following where it does not land, so `Unloaded` is never
answered over a leave save point left in the room. **The marker closes clean only for
this run's own save point** (the push review of 197e80b): a report whose `event_run` is
not the run the marker stands open on, the reference this crate minted, is not accepted:
its file publishes as recovered, never as the reported save point (S17, the operator's
ruling of 2026-10-14 on #140), and the marker is left open, so the next load records the
reset. The report's covered `run` is not compared, a run restored and left with no turn
covering the prior run's position. **A verb that finds the run already ended, the lock
free, publishes the room first** (the #94 survey's S11): a publication that refuses or
leaves a file refuses `SavePointNotTaken` naming the publication again. **It never
closes the marker clean** (Codex on #94 at 197e80b), on the rule that nothing is lost
silently, a `Closed` marker meaning a save point of this run's state published (or, for
a run with no state to keep, `no_state`, nothing to keep; 3.0, the conclusion's
outcomes): with the run gone, nothing tells a leave whose publication failed from a run
that crashed with an on-demand save point in its room, and a published file proves no
leave. So a verb that finds the run ended, forced or not, closes nothing and leaves the
marker as it stands: a force on an agent already down ended nothing, and relabelling a
crash as the operator's force would have the next load record `ForcedUnload` where the
cause was `NoCleanUnload`. A conservative label is never a false one. The survey's aim
that a force record no `ForcedUnload` over a leave's save point it published yields to
that rule: a retry after `published` records a reset, forced or not, over a leave that
did take its save point, until the leave's provenance in the marker, the lifecycle
act's, can tell the two apart. A forced leave whose run outlives the after-left wait is
no run found ended either. **An escalation that holds a `Left` concludes by that
`Left`'s outcome row** (Codex on
#109, round 29): it ends the processes, then concludes by section 4's marker-write rule,
publishing and closing `Closed` where the save point published and `Forced` only where
it was not taken (3.0, the conclusion's outcomes), so a published save point is never
relabelled forced. **Only an escalation holding no `Left`, a silent coordinator loop's
(S11), writes `Forced`**, so the next load records `ForcedUnload` and never
`NoCleanUnload` for a run the operator forced and that answered nothing. **A force does
not depend on the territory** (the operator's ruling of 2026-10-08 on #99): where the
territory does not judge, or its groups do not resolve, `force-unload` still ends the
run, through the same leave, waits and escalation, but writes nothing into the unjudged
territory and reads nothing from it: no `admin.log` line, which goes to standard error
alone, and no publication, the room's files waiting for a load, which judges the
territory first. The marker, in the root, closes `Forced`, so the next load records the
loss, and the force prints `Unloaded`: the outcome table's row for an unjudged territory
(3.0, the conclusion's outcomes). Force always works (I3). Its sole, joining and waiting
forms, and its escalation of a silent coordinator loop, are the forced unload of 3.0.

**The leave has a bound of its own**, 150 seconds, or 270 where the files are saved
(3.0's bounds, `leave_bound_ms` in `weaver-types`), as 3.0 states it: **from the leave's
direction**, the moment its dial sends `Leave`, for a forced leave; for a graceful one,
after its declared drain and wind-down bounds where both are declared, and with either
undeclared no deadline at all, a force joining being the recourse (I3). **The
observation before it spends its own bound**, its dial's one second and its answer's
five, never the leave's (the Planner's ruling of 2026-10-12, Codex on #119, round 2):
the coordinator loop hears the leave only after that send and starts its shared deadline
at its lower after that (`weaver-coordinator-Spec` section 6, the shared deadline). **So
the coordinator loop's legs, from the lower to the save point, end inside this crate's
window** wherever the leave is heard within 10 seconds, since they take 140 at most, and
260 where the files are saved. The trace's drain and the SPU's release have what is left
of the bound from that hearing, so a drain that uses all of it can end after this
window, by the time that the leave took to be heard, and what is still queued then is
forfeited as at a worker's death (`weaver-trace-PRD`). The bound runs past the
coordinator loop's 120 seconds for the files and its 120 for the save point's answer
leg, its two-second legs and the loop's 2 seconds to exit (the operator's ruling of
2026-10-08 on
#1, `weaver-coordinator-Spec` section 6), so admin never abandons a save point the
coordinator loop still awaits. A forced `unload` holds the invocation lock at most the
observation's six seconds, the leave's dial's one, the leave's bound, the escalation's
forty-five and the run end's containment bound for the agent's cgroup to empty (section
6.1), 232 in all, and 352 where the files are saved, and a graceful one as many past its
declared drain and wind-down
bounds, or as long as the drain and the wind-down take where either is undeclared,
**before the publication that follows `Left`** (the #99 area 1 review): copying the
leave's save point and any recovered file the room holds, at most section 6's 32 of up
to a gibibyte each, is bounded by that cap and the copy's own speed and not by time, so
a caller builds against that sum plus the copy of what the room holds, never against
the sum alone, beside `show`'s short wait for the lock. A worker that accepts leave
and answers nothing inside a leave that has a bound (a forced one, or a graceful one
with both bounds declared) is a worker that would not exit: the verb goes to the
escalation below without the aggregate, answers provisioned-and-unloaded once the lock
is free and the run end has passed (section 6.1), the run having ended with no leave
answered, which `admin.log` records and the next load's reset reads, and refuses
`WorkerWouldNotExit` where the lock still stands after it. Without the bound a wedged
worker would hold a forced verb, and with it the invocation lock, for ever, and since
the invocation ignores the catchable signals no later verb could recover the agent. A
graceful leave with either bound undeclared has no deadline and is never escalated: it
waits as long as the drain and the wind-down take, and a `force-unload` joining it
lock-free is the recourse (3.0, the bounds; I3).

**The wait has a bound and an escalation, and the report never runs ahead of the lock.**
A run whose lock is still held thirty seconds after left, or past the leave's own bound
where the leave has one, is ended by the escalation: every holder is sent `SIGTERM`, then every holder still
standing ten seconds later `SIGKILL`, and the lock is read a last time five seconds
after that. **The three waits are fixed**, as the leave's and the stop's are, so
a `force-unload` holds the invocation lock at most the forced unload's total stated
above, and a graceful `unload` with both bounds declared at most that total past their
sum. A graceful `unload` with either bound undeclared has no
deadline and never escalates (3.0, the bounds). **The holders are looked for in the
agent's own scope, because a description lock names no pid**: `F_OFD_GETLK` reports a
held lock with an `l_pid` of `-1`, so this crate stats `run.lock` for its device and
inode, reads the pids of `/weaver.slice/weaver-<agent>.scope` and of every cgroup
beneath it (section 6.1), and scans `/proc/<pid>/fd` of each for a descriptor referring
to that file, root reading every table, its own process excluded, since it holds a
descriptor of its own to read the lock. **This search looks at no process
outside the scope, and none is signalled.** No process of the agent stands outside it
(6.1, C2 and C4). **A descriptor
is a holder only where its description holds the lock**: `/proc/<pid>/fdinfo/<n>` lists
a description lock (`OFDLCK`) only on the descriptors sharing the description that took
it, so a process with the file merely open, such as a concurrent `show` reading the
lock, is never named a constituent. **Each target is pinned before it is signalled**:
for each holder found it opens a pidfd (`pidfd_open`), confirms through
`/proc/<pid>/fd/<n>` and `/proc/<pid>/fdinfo/<n>` that the descriptor it found still
refers to the same device and inode and still holds the lock, and only then signals
through the pidfd (`pidfd_send_signal`), so a holder that exited between the scan and
the signal, and a pid reused since, is never signalled, a reused pid holding no
descriptor to root's file. **Where the lock is held and no process of the scope holds
it** the verb refuses `LockHolderUnknown` and signals nothing. Three holders stand
there: a load that PID1 has not moved into the scope yet, a verb that takes the run lock
and stands nothing, and a process outside the agent that was handed the open file, which
root must not kill on the agent's word. The refusal says on standard error that
something outside the agent holds the lock, to try again after a minute, and the command
by which root finds the holder, `fuser -v` on the lock file.

**An agent reported unloaded while any constituent still runs is the one report this
verb must never produce**: where the lock is still held after the escalation, the verb
refuses `WorkerWouldNotExit` and answers no state, which the rollback of this section
records as an act it could not undo, per charter section 5. **The escalation writes no
cgroup**: its lock-free phase ends the run lock's holders, and the conclusion that
follows it, under the invocation lock and the marker-write rule, kills the agent's
cgroup whole (section 6.1, the run end). So what no holder scan names, an organ outliving
the worker by its death signal's instant or a tool that left its execution, is ended
too, and a cgroup that does not empty within the containment bound refuses
`WorkerWouldNotExit` the same way.

**The waits of a load between the run lock and the scope**, read in the code on
2026-12-29, since the escalation cannot end a load there:

| Wait | Bound |
|---|---|
| the record's intake (section 5), the connect and the answer together | 10 seconds |
| the shell's binary asked for its applets | 10 seconds, then it is killed |
| PID1's collection of an old scope that stands empty (6.1) | 10 seconds |
| the request to PID1 and the move (6.1) | 10 seconds, then the helper is killed |
| the save points and the other files read, hashed and written | none in time, only what the files hold |
| an account's name looked up | none of this crate's: the C library's own, not measured |
| the drive | none that a process can set |
| standard error, where its reader stops reading | none |

Root can end a load that waits on a name or on standard error. Nobody can end a process
that waits on a drive that hangs.

**A held lock after a clean leave is the case this clause exists for, and a free lock is
the ordinary end.** The leave the previous step confirmed causes the worker to exit, the
kernel releases the lock, and the verb answers. The defect an earlier form of this
section carried, every unload of a live agent answering `bind_failed` while the worker
was gone, came from reading an init system's ambiguous stop status, and the lock leaves
nothing ambiguous to read.

```graph
node: admin-unload-answers-after-confirmed-stop
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-unload-answers-after-confirmed-stop
```

**`stop` is a conveyance and its answer is a relay.** The operator runs the
verb, admin dials and opens the stop exchange on the coordination channel, and
the coordinator loop's answer, `TurnAborted` or `AtRest`, returns to the operator as
received. Admin holds no opinion about which, per charter section
3. This is the crate's own rule read at a verb: authorizing a stop and
deciding what a stop found are different acts, the second is the coordinator loop's,
and a relay that translated the answer would be admin ruling on a run it does
not conduct.

**Every answer a verb waits for under its invocation lock has a bound, and the stop's is
sixty seconds from the directive.** The enter's is section 2's 900 seconds, the leave's
150 above, and the observation's five seconds from the `Observe`, after the dial's
bound, which covers only the connect. A worker that accepts stop and answers nothing
inside its bound is not ended, a stop being no unload: the verb refuses `Unanswered`,
exits, and releases the invocation lock with the run as it stands, so `show` and
`unload` reach the agent next, and `unload`'s own bounds and escalation are the
recovery. **An observation unanswered inside its bound** refuses `show` with
`Unanswered` too, releasing the shared hold, and claims no state, and inside `load` it
refuses `Unanswered` and inside `unload` it is the silence section 3 meets by directing
leave all the same. **No verb holds the invocation lock past a bound it states**, since
the invocation ignores the catchable signals and a wait without end would leave every
later verb refusing `InvocationInFlight` and `show` answering `InTransition`. The one
exception is the graceful `unload` with either drain or wind-down bound undeclared,
which waits on the agent by the operator's ruling of 2026-10-09, a `force-unload`
joining it without the lock being the recourse (3.0, the bounds; I3). The interior
verbs of section 2 take the same rule by the recipe.

**This record's edge moves to the integration invariant.** The labelling pass
placed it at `axiom-organ-and-submodule`, that being the nearest thing the apex
then held to a statement about domains, and apex section 5.4 settles what an
organ is rather than what an organ is answerable for. This claim turns on the
second question. An organ is answerable for its own domain and for nothing
outside it, per apex section 5.5, and what a stop found is a fact about a run
the coordinator loop conducts. A translated answer is the organ starting to reason about
a domain that is not its own, which is the harm that section states as its own
reason for existing.

```graph
node: admin-stop-answer-relayed-unchanged
kind: assertion
tag: review

edge: asserts
from: weaver-admin
to: admin-stop-answer-relayed-unchanged

edge: grounds
from: admin-stop-answer-relayed-unchanged
to: axiom-harness-integrates-by-the-loop
```

**Rollback is the reap plus one directive, as data.** What a failed load can leave is a
running worker, a connected sink, and a device the SPU took, per charter section 5, and
the rollback walks what stands: direct a forced leave where a run was entered, a run
being undone keeping no save point (the #94 survey's S10), and, unless the leave answers
`OutOfOrder` (no run entered), leave the marker open on that run rather than restore the
one found, since the trace holds its `load` and the next load must record the reset
(section 4); end every
constituent the start step started by the escalation above, which never signals this
invocation, then close the invocation's own copy of the run lock's description, which
frees the lock, and close the sink where one opened.
Each act's failure is logged per section 8, the rollback reports what it could not undo,
and no state is published on any partial outcome, which is the same rule as the partial
load and not a second one.

**No failed unit is left to clear.** The clear the rollback asked of the manager, on
the operator's ruling of 2026-10-01, retired with the manager on 2026-10-03: a worker
that died leaves no name held and no lock behind, so the next load proceeds, and a
constituent still holding the lock is ended by the escalation above.

```graph
node: admin-rollback-logs-its-account
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-rollback-logs-its-account
```

## 4. The inventory

One function, called by `validate` and by `load` step 2 and 3, refusing at
the first failure with the field or check named.

**The parse is the floor's.** `weaver_types::parse` yields a whole
`AgentConfig` or a typed error, per that Spec's section 2, and this crate
adds no partial reader. A parse error maps to `ConfigInvalid` with the field
carried. That the parse is total and exposes no partial value is
`weaver-types-Spec` section 2's claim and asserted there, so what this crate
adds is the mapping and not a second statement of the parse.

**A load reads no prompt**, on the operator's ruling of 2026-10-06 (#1) that the
system prompt is state: the parse takes the declaration's text alone, the serving and
diagnostic enters carry no prompt in bytes or by digest, and every load seats what the
member holds. Of the prompt and the declaration, the one digest a load computes is the
declaration's, `declaration` on the enter, per `weaver-admin-coordinator-contract`
section 5. **The prompt enters state through this crate's `install-state` verb alone**,
on the operator's ruling of 2026-12-02, which replaces the ruling of 2026-10-06's path
through the gate:
the verb reads the prompt on its standard input and stands one run under the `Seeding`
binding, whose enter carries the text (the prompt and the save points, below). **The
enter carries the operator's uid**, `operator`, the value the root's `operator` key
names per section 9, as the record's cause for the operator's acts. No line through the
gate enters a prompt.

**The existence checks are admin's where admin holds custody, and an ask where another
organ does, per charter section 4.3 as ruled 2026-09-05 on issue #456.** The service's
socket stands, the record's intake opening on it (section 5). The agent's uid resolves
and its home directory exists with the expected ownership and modes. **Where `tool-set`
elects `sh`** (#29, `weaver-types-Spec` section 2), the root's `shell-binary` (section
9) is present and judged as the organ binaries are, root-owned and written by root
alone, and **it is statically linked**: its ELF header carries no `PT_INTERP`, a
dynamically linked shell needing execute on the ELF interpreter, which reopens the route
`weaver-gate-Spec` section 8.1 closes (M8). Its applet list, `<shell-binary>.applets`
beside it, one name per line, root's as the binary is, reads. **The binary's compiled
set equals the list**: the inventory runs `shell-binary --list` with an empty
environment and no input, its lines the applets compiled in. The set must contain the
interpreter's two names, `sh` and `ash`, and the rest must equal the list's exactly. A
missing interpreter name refuses, since every shell call would otherwise fail as an
unknown applet after a load that read as ready. An applet compiled in and not listed
refuses, since `busybox <applet>` reaches every applet the binary holds whatever
`commands/` lists (`weaver-gate-Spec` section 8.1). A listed name not compiled in
refuses too, a link to nothing, and a binary that answers no listing refuses, failing
closed. Running it is trusting what the stack installed, as the organ binaries already
judged are trusted. **Every inventory judges the shell and builds its grant**,
`restore`'s included, since every verb that reads a declaration takes the one inventory,
`check-model` and `lay-schema` excepted, which take the parse alone (the model's check
at pairing, and the schema, laid, below), so none holds a serving binding electing `sh`
without its grant. The grant, which the enter carries, is the two paths this crate
authors as deployment facts, `shell-binary` and the run directory's `commands/`, the
gate reading no root of this crate's (`weaver-types-Spec` section 2), and the answer
bound below. **Where `tool-set` elects `run_python` or `write_file`**, shell-con's
binary, its account and its folder, and where it elects `run_python` its interpreter and
tree, are judged by section 9's rule, and the inventory builds shell-con's grant
(`weaver-gate-shell-con-contract` sections 6 and 9, `weaver-types-Spec` section 2).
**The grant carries bounds of the declaration as this crate resolves them**, a declared
value or the key's default: in its `python`, the four of `[shell-con.python]`, and of
`[shell-con]` `clock-max-seconds`, the ceiling on each of the shell-con's calls, the
call's own clock being its tool's and the coordinator loop's to state (the operator's
approval of 2026-12-24, `weaver-coordinator-Spec` section 6). Each is the value the
start step puts on shell-con's argument vector (section 6), so the parties hold one
number. **Each grant that lets a tool run carries `tool-answer-bytes` as this crate
resolves it**, the shell's and shell-con's alike and the same number on both, whether or
not the declaration elects the other (the operator's approval of 2026-12-25,
`weaver-types-Spec` section 2): each tool's answer is held to it and the tools' text
states it. **The serving binding itself carries `turn-tool-seconds` as this crate
resolves it** (the operator's approval of 2026-12-25, `weaver-types-Spec` section 2),
beside the grants and on neither: it is one number for a turn, whatever tools are
elected, and the coordinator loop alone reads it. Any failure refuses with
`BoundaryUnverified`, nothing is repaired, and nothing is built, per charter section 2.
**The model binding's artifact is checked for presence and never resolved here.** An
empty member refuses `ConfigInvalid` naming
`spu-instruction.decoder.model-binding.artifact`, the omission being the declaration's,
and whether the named artifact resolves is the SPU's at admission under the agent's
identity, per `weaver-spu-Spec` section 3: a look from here runs as root and cannot see
a directory the agent uid is denied, so `ArtifactUnresolvable` is never this crate's
refusal and the walk raises it at no site. `check-model`'s read as root, the one
override of that rule, refuses with its own `ModelUnread` (below, the model's check at
pairing). **A declared adapter's artifact is checked the same way** (weaver-spu adapter
binding amendment ADP-1): an empty member refuses `ConfigInvalid` naming
`spu-instruction.decoder.model-binding.adapter.artifact`, and this crate neither
resolves, opens nor hashes the adapter, whose digests are the declaration's claims and
the SPU's to check at admission. **The base's `sha256` and `file-type` are judged for
shape here**, on the operator's ruling of 2026-12-09 that precision is declared with the
model: the parse judges them (`weaver-types-Spec` section 2), and neither the inventory
nor `validate` opens the base. Confirming them against the artifact is `check-model`'s
at pairing, as root (below, the model's check at pairing). The checks are a list a
reviewer reads against the charter's boundary, and review is the instrument that holds
the set, stated rather than left to look like an omission. **One member of the set has a
test and has had one since the crate landed**, as of 2026-09-07 per issue #481: a home
that does not exist refuses `BoundaryUnverified` and the walk builds nothing, the absent
directory still absent after the refusal. That claim is bought by perturbation, the walk
creating the home on the miss and the test failing on the directory it finds, and it
takes its own record below so that the tag on each record names the instrument that
holds it.

```graph
node: admin-existence-checks-repair-nothing
kind: assertion
tag: review

edge: asserts
from: weaver-admin
to: admin-existence-checks-repair-nothing

node: admin-missing-home-refuses-and-builds-nothing
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-missing-home-refuses-and-builds-nothing
```

**The store election is judged here too, as of 2026-09-04.** Every election but
`none` stands a member, so every election but `none` requires the member's
binary beside the worker's, and a box that lacks it refuses with
`BoundaryUnverified` rather than running without a leg the declaration never
declined: the leg's standing is the declaration's fact and not the directory's,
per `weaver-state-PRD` section 4 and issue #381, and a missing binary is never
read as an absent member. Absent, the election resolves to the embedded engine
under that same requirement. **Every agent has a member** (the operator's ruling of
2026-12-02): `none` is out of the grammar, and a declaration electing it refuses at the
parse, `ConfigInvalid` naming `state-store.engine`, per `weaver-types-Spec` section 2.
So every serving agent stands a member and needs a laid schema (below). An engine
this build does not provide refuses at the declaration's parse, `ConfigInvalid`
naming `state-store.engine`, per `weaver-types-Spec` section 2, and the walk's
two questions to the service engine's gates retired with that engine on the
operator's ruling of 2026-10-02 on #1. The grant surface is not judged here, only read, at the
enter and again at the leave, per `weaver-trace-PRD` section 3.1.

**The schema is judged here too, as of 2026-12-11**, on the operator's rulings of that
day that the agent owns its schema, that nothing on the agent's side changes it, and
that the tee's filter is part of it (the schema, laid, below). **A serving binding and
`install-state`'s `Seeding` binding need a laid schema**, and a diagnostic binding none:
a diagnostic declaration carries no `[state-schema]`, the parse refusing one `BadValue`
naming `state-schema` (`weaver-types-Spec` section 2), so a diagnostic inventory skips
the schema's judgment, opens no `schema.toml`, resolves the default election below and
hands an enter naming no `schema`. A diagnostic member stands no declared table and
proves no named query, the preload door's opener carrying no schema in this act
(`weaver-state-Spec` section 4). Under a serving or `Seeding` binding, the inventory
refuses `ConfigInvalid` naming `state-schema` where the declaration names no schema, the
parse taking one without `[state-schema]`, since a new agent's declaration carries none
until its schema is laid (`weaver-types-Spec` section 2). Where it names one, the
inventory opens `schema.toml` beneath the territory's descriptor without following a
link and without blocking, judges it on that descriptor as `agent.toml` is judged
(section 9), and reads it through that descriptor alone, at most one byte past 65536. It
refuses `ConfigInvalid` naming `state-schema` where no file stands, where the bytes'
sha256 is not `[state-schema].sha256`, or where the floor's schema grammar refuses them
(`weaver-types-Spec` section 2.1), so a schema not laid, or another than the one
declared, never stands a member. A file that stands and does not judge refuses
`BoundaryUnverified` naming it, never read as no file. So `validate`, `load`, `restore`
and `install-state` of a serving agent refuse naming `state-schema` until `lay-schema`
has laid the schema, and `check-model` and `lay-schema`, which take the parse alone,
never meet this judgment. A file standing where the declaration names no schema, which a
lay stopped between its two writes leaves, refuses as no schema named, and the same lay
asked again completes it. **The schema's judgment is the inventory's last**, after the
loop's (below, the loop folder), so a new agent, which holds neither, refuses naming
`loop`, the answer `deploy/create-agent.sh`'s closing probe owes a new agent's
`validate`, and an agent with its loop installed and no schema laid refuses naming
`state-schema`. `install-state` judges no loop and meets the schema's judgment directly.
**The election the tee applies is resolved from the file's `[election]`**, whose grammar
is the retired `[state-election]`'s unchanged, and an absent `[election]` resolves to
every kind with no payload path, `all_kinds` true and the keys empty, as a diagnostic
binding, which names no schema, resolves. **Beside it the resolution fills `carried`
from the file's rules** (`state-management-spec-16` TF-CARRY), by the floor's
`SchemaFile::carried`, the one resolution the parse bounds (`weaver-types-Spec` section
2.1): each `[[rule]]`'s kind with every payload path its conditions and copies name,
which the tee carries apart from `keys`, so the operator's election means what it meant.
**A serving or `Seeding` enter carries the bytes as read and their sha256**
(`weaver-admin-coordinator-contract` section 3), and the coordinator loop hands them to
the member in its opener (`weaver-coordinator-state-contract` section 2). **This crate
links no engine**, so it judges the file's grammar and digest and never the SQL of a
named query: the member stands each declared table beside `event` and `field` and proves
each named query against the stood schema at its open, and a query it cannot prove
refuses the enter there (`weaver-state-Spec` section 3). The declaration's
`[state-election]` retires and refuses `UnknownField` naming `state-election`, as
`[restore]` does (`weaver-types-Spec` section 2). Nothing is cached between verbs, so
every serving or `Seeding` inventory reads the file again.

**Every election but `none` requires the member's own account too, as of
2026-09-15**, per issue #545. The account is `weaver-<name>-state`, derived
from the same validated name section 1's identity is, and read from the
account database rather than declared, for the reason the agent's home is read
rather than composed: the uid the spawn drops to, the uid that owns the
territory are one kernel fact, and a declaration naming it would be a second place that fact is stated
and a value the operator could move under a running agent. A box lacking the
account refuses `BoundaryUnverified` naming the account, exactly as a box
lacking the member's binary does and for the same reason, the provisioning
being what is absent. **The account's primary group is the state group** of the
same derived name, resolved by name, and is not gid 0: the member passes the
territory by its primary group and section 9 judges the territory against the state
group, so a box where the two differ, or where the state group does not resolve,
refuses `BoundaryUnverified` at the inventory rather than at every load.

```graph
node: admin-member-account-required-at-inventory
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-member-account-required-at-inventory
```

**A restore is judged here too, and it names a save point**, on the operator's ruling of
2026-10-02 on #58, which retires the record restore of 2026-09-04 (issue #432), and on
the operator's rulings of 2026-10-06 on #1 (the A3.0 items) (items 1, 3 and 5), which
shape the selection. **It is judged wherever a state member stands**, which is every
serving agent, `none` having retired (the operator's ruling of 2026-12-02,
`weaver-types-Spec` section 2). **The manifest of section 6 is the record of what is
loadable**: the inventory reads it, root-owned in the territory's `save-points/` of
section 9, one line per published or named save point, and selects the latest, the line
of highest ordinal, whose file must stand under its name and digest to the line's
digest. **The latest is never passed over** (the Planner's ruling of 2026-10-08 on #94,
beyond the survey's S9): its file gone, of other bytes, or not reached or judged (an
open or a read that fails, an owner, group, mode or size not as published) refuses the
load `BoundaryUnverified`, naming the line and what was found, and no older save point
is restored in its place. The operator names an older one with `restore`, a deliberate
act the manifest records, which makes it the latest; a save point so named is judged as
before. **No state is restored older than the latest unasked**: the publication defers
on any entry it declines and a load refuses on any deferral (section 6), and the
selection refuses where the latest does not stand, so older holdings return only by the
operator's name. **A member stands by the declaration's election, never by the box's
account** (the #94 survey's S2): until `none` retires, an agent electing it restores,
publishes and waits on no member, though the box carries the member's account. **A file
no line names is not loadable**, whatever stands in the directory, and the way such a
file becomes loadable is the `restore` verb, which judges it as below and appends the
line that names it, marked as named at a restore, so the manifest records what this
crate published and what the operator named and nothing else; there is no
operator-supplied save point, only a save point named at a restore, on item 3. **The
verb judges a listed name too**: the file is opened and judged as the load judges it
below before the verb answers, gone refusing `BoundaryUnverified` and not digesting to
its line refusing `ConfigInvalid` naming `restore`, as the load would, so `RestoreNamed`
means named and judged loadable now, never a line whose file has since gone or changed.
**The verb makes the named save point the latest** (the operator's ruling of 2026-10-08
on #99): a listed one that a newer line outranks is named again under the next ordinal,
marked as named at a restore, so the load that follows continues from it. **The line it
writes gives up the changes that no save point holds** (below), so the latest is named
again too where a load would land some. **From S0d, and from S8b once the run lock is
freed, the verb first publishes the room's finished save points as recovered** (section
6), as a `load` from there does and refusing as it refuses, and only then writes its
line, so no recovered save point outranks the name (CodeRabbit on #715). **The line it
writes keeps its source's `prompt` state**: the same digest where the source line names
one, `null` where it holds none, and no member where the source carries none or no line
names the file, so `read-prompt` answers `PromptUnknown` over it. A line `restore`
writes never carries `null` for a prompt it does not know. **The declaration's
`[restore]` retires**, on the operator's answer of 2026-12-02: a declaration that
carries it refuses `UnknownField` naming `restore` (`weaver-types-Spec` section 2), so
the only way to load older state is to name it with `restore`, which admin-con reaches
through the operator contract's `restore_named` (section 8.12) after reading
`list-save-points`. A manifest that stands beside published files and does not read, or
a named line whose file is absent, refuses `BoundaryUnverified` naming the manifest, and
no manifest and no file is an agent's first load; a listing of `save-points/` that fails
refuses the same way and is never read as an empty directory (the custody audit's G9).
**The selected save point's bytes are judged here**, before any process exists, under
this crate's custody through the descriptor it opens and never by path: the entry
judgment of section 9 (a regular file, not a link, root's, mode 0640, grouped to the
access group (judged by name, section 9), carrying no access-control entry beyond its
mode), a stamp line of exactly its version's members, a check over the bytes that holds,
a digest equal to the manifest's and a published name computable from the stamp per
`weaver-state-Spec` section 3, and any of these failing refuses `ConfigInvalid` naming
the save point, so a damaged save point never reaches the member and the operator names
another. **The judgment is the member's format rule read twice, and held equal by one
corpus**: this crate links no interior crate, so its reader of the format and the
member's parse are two hand-written readers, and the workspace's save-point corpus
(`crates/weaver-types/tests/fixtures/save-points/`, a sound file and one malformed each
way with a verdict per file) is read by both crates' tests, so a reader that admits what
the other refuses fails its own test. **The schema is the member's to judge**, at the
opener and answered on the enter's `restored` ask of `weaver-coordinator-state-contract`
section 2: this crate links no engine and the member's vector carries no flag, so the
one party that can read the schema a save point stands under against the one it runs is
the member, and a mismatch refuses the enter there, before `load` is authored. The
schema it runs includes the laid file, whose sha256 the save point's stamp names, so a
save point taken under another schema refuses there too (`weaver-state-Spec` section 3).
**The lineage that crosses the enter is resolved here from the stamp and the manifest
line**: the digest, the run, the sequence and the last turn the stamp covers, and
`named_at_restore`, true where the line arrived by the `restore` verb; `built_from`
names the cut where the run plays on from a replay (`weaver-admin-operator-contract`
section 8.21.1), and no other load names it. **The descriptor is opened at the selection
and placed at the spawn**: the save point is opened for reading, close-on-exec, at the
inventory, and placed at its fixed number in the member's process at the spawn alone,
per section 6 and `weaver-state-Spec` section 2, so no path rides the vector and the
agent, whose worker never holds the descriptor, never reaches the save point. No save
point selected is an absent descriptor and no refusal, the member standing empty.

**The load tells shell-con which lists of the agent's files to keep.** Where it stands a
shell-con, it writes `keep` in the socket folder (section 6) after the state member's
room was published: the `files` of every line of the manifest, each once, sorted, one to
a line, and nothing else. Every line can still be named by `restore`, so none is left
out. It is a regular file of root's, `0640` in shell-con's group, made anew at each load
and never written over, and it is empty where no line names a list. A manifest that does
not read refuses the load.

**An agent that elects a tool of shell-con's lands nothing, nor does one whose save
point names a list of files**: the enter's `land_changes` is false for it, so its state
goes back to the save point its files go back to. The second holds where the tools were
taken away after the run that left the changes, whose turns may have worked on files
that are gone. The turns stay on the trace.

**What an agent's files are to it is said.** Where the save point a load restores names
a list of files and the declaration elects no tool of shell-con's, the load writes one
line to `admin.log`: `the agent has files that are not laid, since its declaration
elects no tool that works with them; its save points keep them`. `show` then has
`files_not_laid` with that list, the latest line's, loaded or not. Of a loaded agent
with a shell-con, `show` has `files`, read from the file `files` in the socket folder
(section 6). That file is shell-con's account's, so it is read as a stranger's: no link
followed, a regular file, the account's, at most 1 KiB, exactly `list`, `folder`,
`store`, `limit` and `room` in their kinds. Anything else and `files` is absent, one
line goes to standard error, and `show` still answers (`weaver-admin-operator-contract`
section 3).

**A load lands what the last run did not save, unless a `restore` gave it up**, on the
operator's approval of 2026-12-29 (`weaver-state-Spec` section 3.1). The state member's
room holds that run's changes in `changes-<n>`. At a `restore` this crate writes the
highest `n` that stands into its line, as `changes_given_up`. At a load it lists the room
again, and the enter's `land_changes` is true where a changes file stands and the
manifest's latest is no `restore`'s line, or is one that gave up a lower `n`. So:

- the operator who names a save point loses the turns after it, also where it is the
  latest already, and they do not come back at any later load;
- the turns of a run that stood after the `restore` land after a crash, although the
  `restore`'s line is still the latest;
- a new save point's line ends what was given up, so it does not matter that the member
  counts from one again once a save point has removed its files.

A room that does not list refuses `BoundaryUnverified`, so no load passes over turns it
could not see. This crate reads the names alone, and the member judges the file. A
text-form install's run starts from nothing, so nothing lands there. `admin.log` says it
where a load asks for the landing.

**The clean-unload marker is written at both ends, and a write that fails refuses the
verb at that end**: at the load after the enter answers, where a failed write rolls the
load back, and at the unload after the member has stopped, where a failed write refuses
the unload as unrecorded, the run being gone either way, so no run stands or ends with a
reset the marker could not say. **The marker is this crate's, and it is written only
once a run stands**, on the operator's rulings of 2026-10-06 on #1 (the A3.0 items)
(item 5): at every load, after the enter answers `Ready`, this crate writes, in the
agent's config root under its own custody, a marker naming the run it minted as open,
and an unload whose leave save point published, or whose run had no state to keep
(`Left.no_state`), marks that run closed, graceful or forced alike, as 3.0's outcome
table for the conclusion gives row by row (I4). Every caller answered `Left` concludes
by the rule below, so the first to conclude closes it and the rest find it closed and
change nothing (3.0, the conclusion; I1); a force that escalates a silent coordinator
loop, holding no `Left`, writes `Forced` after the kill and never before it, by the same
rule, while an escalation holding a `Left` concludes by its row (3.0, the forced unload;
I3). **A diagnostic run writes no marker**, a replay's and a declared diagnostic
binding's alike (the operator's word of 2026-12-30): it saves no state, so what a dead
run left, its open marker and the changes in the member's room, stands for the next load
as if the diagnostic run had never been. It lands no changes either. The cgroup's record
says that its run writes no marker (section 6.1, the record's `unmarked`), and every
verb that ends a run reads it there: `unload`, `force-unload`, a force that joined and a
load's rollback each end such a run's processes and its cgroup and leave the marker byte
for byte. Where a joined force asks whether another run stands, the record answers for a
run that writes no marker, and the marker for every other. **The marker-write rule**,
the one rule every writer cites (I1, I4):
- (a) every marker write is under the invocation lock;
- (b) the writer reads the marker first;
- (c) a write that closes a run leaves alone a marker naming another run, that run
  concluded and superseded;
- (d) it leaves alone a marker already closed for its run, the marker being written once
  per run;
- (e) otherwise it writes.

The writes that close a run are the conclusion's (3.0, the conclusion's outcomes), the
escalation's `Forced` where it holds no `Left` (a silent coordinator loop, S11 phase b;
one holding a `Left` writes as the conclusion does) and a force's in an unjudged
territory (K5, the outcome row). The two writes that open a run, the load's `Open{run}`
after the enter answers and a rollback's after `load` is on the trace (K1), take (a) and
(b) and then replace the marker of the earlier run, whose reset the load has already
resolved from it. A rollback before `load` is on the trace writes nothing, and a verb
that finds the run ended (S0d) writes nothing. **A load that rolls back after its `load`
event is on the trace leaves the marker open on that run** (the operator's ruling of
2026-10-08 on #99), whether or not this crate read its `Ready`: an enter refused after
`load`, or a `Ready` past the load bound, authored `load` all the same, so the next load
records the reset. The rollback's forced leave says which it was: `OutOfOrder` is a
coordinator loop never entered, so no `load` is on the trace and the marker stays as it
was found; `Left`, or no answer, is a run that may have authored `load`, and the marker
names it, a conservative reset rather than a false clean one. A load that finds a marker
naming a run still open resolves the enter's `reset`, which rides apart from the lineage
and whether or not a save point stands, to that run with `NoCleanUnload`, or with
`ForcedUnload` where `force-unload` closed that run without its save point, per
`weaver-types-Spec` section 4. An agent's first load finds no marker and resolves no
reset. **A marker that stands and does not read refuses** (the custody audit's G8): one
that is a link, torn, foreign or past 4096 bytes refuses the load before any process
stands and the unload before it writes, `BoundaryUnverified` naming the marker, never
read as no marker, since an absent marker resolves no reset and a run left open would
load without its `NoCleanUnload`. The marker's temporary is created `0600` without
following a link, root and gid 0 set on it, and only then given its `0644`. Branching
from a record is the builder's, outside the agent, and this crate never reads a record
for a load. **The judgment is this crate's because the save point is**, per charter
section 4.3's custody rule: a look at a thing admin holds, taken at the load's cheapest
moment before any process exists, and an ask of nobody. **The instrument is
perturbation**: a `restore` naming an absent or unlisted save point refuses naming
`restore`, watched to fail when the manifest check is dropped; a file whose digest is
not its line's is not the latest, watched to fail when the digest comparison is dropped;
a damaged save point refuses naming it, watched to fail when the check is dropped; a
load rolling back before its `load` event is on the trace leaves the marker as it found
it, watched to fail when the rollback writes it; and one rolling back after leaves the
marker `Open` on its run (K1), watched to fail when the rollback restores the marker it
found.

```graph
node: admin-restore-save-point-judged-at-the-inventory
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-restore-save-point-judged-at-the-inventory
```

**A reachable organ's boundary is judged here when one exists, per charter section 4.3
as ruled 2026-09-05 on issue #438.** The refusal's shape is fixed now so the act that
charters the first loopback or off-host organ lands it rather than electing it: a
declaration whose reachable organ carries no boundary refuses `ConfigInvalid` naming
that organ's `boundary` member, ahead of every look at the box, because the omission is
the declaration's and not the provisioning's, and admin grades nothing about the
boundary it finds, a declared one being accepted whatever it is. Today no organ in the
base is reachable other than by kernel peer identity, no such member exists on the
declaration, and the floor's parse refuses a binding to a loopback port or an off-host
endpoint as an unknown field, so this clause binds the future act and judges nothing on
this date. The load event's carrying of what was declared is `weaver-trace-PRD` section
3.1's to state with that act.

**One check in that list is the second walk's mechanism and is held mechanically
instead.** The territory is root-owned and not searchable by the agent uid: the agent
uid is not the owner, holds no group search bit through any membership, and the other
bits carry no search. Section 10's second walk derives a perturbation-verified test from
that one check, so it takes a record of its own rather than riding the review the rest
of the list takes, a single record for the whole list having claimed the test for checks
no test touches.

```graph
node: admin-boundary-denies-agent-traversal
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-boundary-denies-agent-traversal
```

**"Through any membership" is the whole of the requirement, and the gid set the walk
reads is where it is met.** The start step drops the worker to the agent's own group by
name, per section 6, so the worker's runtime egid is the agent's own group whatever
primary group passwd records. A walk reading the passwd gid alone therefore asks about a
credential the worker does not run under, and where the operator provisioned a shared
primary - which is the case section 6's own argument for naming the group cites - the
two disagree: a territory at `root:weaver-<agent>` mode `0710` passes a walk that
sees only `users`, and the running worker traverses it. So the walk reads the group the
start step sets, the passwd primary, and the user's supplementary memberships, and it
**over-approximates on purpose** - the question is what the agent could reach, so a gid
too many refuses a boundary that might have held and a gid too few admits one that does
not.

```graph
node: admin-boundary-reads-every-gid-the-worker-holds
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-boundary-reads-every-gid-the-worker-holds
```

**The devices the binding assigns are not checked here, and the absence is
stated rather than left to be inferred.** The parse has already answered that
the assignment is present and well-formed, per `weaver-types-Spec` section 2,
which is the whole of what this crate needs to know about it. Whether those
devices exist on the host, whether they have room, and whether they can reach
each other are questions about hardware, and admin reasons about the device at
no point, per ruling C of 2026-07-31, so they belong to the one authority on
the device and are answered at admission. The check would be easy to write
here and that is what makes stating its absence worth the sentence: an admin
that verified the GPU would be the second arbitrator ruling C removed,
reintroduced as a convenience.

**This record grounds in the integration invariant as well, and the two edges
are separate reasons.** That the device has one authority is the domain
partition `axiom-organ-and-submodule` draws, and it is what gives the question
somewhere else to belong. That admin forms no view of it anyway is apex section
5.5's bound, an organ being answerable for its own domain and for nothing
outside it, with what the device can carry reaching a load through the coordinator loop
rather than through a second check here.

```graph
node: admin-checks-no-device
kind: assertion
tag: review

edge: asserts
from: weaver-admin
to: admin-checks-no-device

edge: grounds
from: admin-checks-no-device
to: axiom-organ-and-submodule

edge: grounds
from: admin-checks-no-device
to: axiom-harness-integrates-by-the-loop
```

**The name is checked before anything else is touched.** The agent name is
validated as a name, non-empty ASCII letters, digits, `-` and `_`, its root of
section 9 is admitted, and the constructed identity is `weaver-<name>` from the
validated name, never from a caller-supplied string, which is the name-validation discipline of charter
section 7 landing at the one site that constructs. It is the one site because
the same validated name is what section 6's start step interpolates,
so a name reaching a path or a process has one origin and review reads that origin
rather than every use. **A name ending in a reserved suffix refuses**: `-state`,
`-trace`, `-relay`, `-admin`, `-admincon`, `-gate` and `-shellcon`. `-admincon` is the
per-agent
connector account of the operator's ruling of 2026-10-03 on #50, which an agent whose
gate rule names the operator still carries. `-gate` is the gate's door group,
`weaver-<name>-gate`, which the gate connector holds in place of the agent's own
group. The accounts and groups the box provisions for an
agent append those suffixes to its name, `weaver-<name>-state`, `weaver-<name>-relay`
and the rest, so an agent named `x-relay` would own `weaver-x-relay`, which is agent
`x`'s relay account, and the collision would hand one agent another's identity. The
suffixes are reserved rather than the derivation changed because the derived names are
already provisioned on running boxes, and the run directory leaves the collision behind
by its own namespace, per section 3.

**The names `gatecon` and `admincon` refuse as a reserved suffix does**, on the
operator's ruling of 2026-11-10. The box's two connector accounts are `weaver-gatecon`
and `weaver-admincon`, one per box, per section 2 and `weaver-gate-world-contract`
section 1, so an agent of either name would own one of them as its own identity, the
caller of every agent's gate whose rule names it, or the one peer the service admits on
its socket (`weaver-admin-operator-contract` section 8.1). `deploy/create-agent.sh` lays
each account where it is absent, and where an account of the name stands it judges the
account's shape and not only its name, a system account with no login shell, no home and
no group that reaches another account's door, so a standing account is never adopted
unjudged. The third box account, `weaver-admin`, the trace's custodian and the rule's
user of every agent, is laid and judged the same way, and its name is refused below,
since it begins `admin`.

**A name beginning `admin`, and the name `stack`, refuse as well.** Each agent has a
folder of its own beside the config base, the base's parent joined with the name
(`/etc/weaver/<name>/` where the base is `/etc/weaver/admin`), `root:root 0755`, laid
by `deploy/create-agent.sh`, in which the inventory looks for the loop folder (below).
The config bases are every `/etc/weaver/admin*`, as `deploy/decommission.sh` discovers
them, and the stack's record is `/etc/weaver/stack`, so an agent named `adminx` would
lay a folder decommission reads as a config base. The operator's list of 2026-11-26
names `admin`, `admincon`, `gatecon` and any name ending in `-state`, and each is
refused by the rules above. The other suffixes stay refused while an account or a group
of that name stands:

- `-trace` and `-relay`: the trace group, `weaver-<name>-trace`, and the relay's
  account, `weaver-<name>-relay`, of an agent laid before the trace streamed to Weaver
  Web (on the operator's approval of 2026-12-17), which `deploy/decommission.sh` still
  finds and removes.
- `-admin`: the access group, `weaver-<name>-admin`.
- `-admincon`: the per-agent connector account of an agent laid before 2026-11-10,
  which `deploy/decommission.sh` still finds and removes.
- `-gate`: the gate's door group, `weaver-<name>-gate`, the one group the gate
  connector holds for the agent.

**`-shellcon` refuses always** (`weaver-gate-shell-con-contract` section 8, the
operator's ruling of 2026-12-19 on shell-con's account): `deploy/create-agent.sh
--shell-con` makes the account `weaver-<name>-shellcon` (the operator's approval of
2026-12-22), and any agent may be made with it, so an agent named `foo-shellcon` would
own `weaver-foo-shellcon`, agent `foo`'s shell-con uid, the owner of `foo`'s shell-con
folder and the one uid `foo`'s gate admits as its shell-con
(`weaver-gate-shell-con-contract` section 1). `deploy/create-agent.sh`'s name rule
refuses the suffix too, and `deploy/decommission.sh` removes the account and the folder,
where they stand, with the agent's other accounts and its territory.

**The rule sets no length, and making an agent does** (#769):
`deploy/create-agent.sh` refuses a name of fewer than 2 or more than 16 characters, and
whatever else makes an agent holds its name to at most 64. A run's reference is the name
with 42 bytes about it, and 7 more for a replay, so such a name keeps every reference
within the run id's 128 bytes (`weaver-state-Spec` section 3). An agent that already
stands under a longer name still loads and takes every verb but `replay`, which has its
own bound (section 4.2): refusing the name here would leave the agent with no way down.

**The account `weaver-admin` is the box's third account**, beside the two connectors'.
The administrative service runs as it, on the operator's ruling of 2026-11-26. No agent
can take the name `admin`, since it begins `admin`, and `deploy/decommission.sh` lists
the account with the connectors' as the box's, never as an agent's, and removes it after
every agent's accounts.

**The loop folder.** `validate` and `load` look in the agent's own folder for `loop/`,
under a serving binding alone. **Every serving agent runs a Python loop**, on the
operator's ruling of 2026-11-29, and **no default loop is laid** until a release decides
one, on the operator's ruling of 2026-12-08: `deploy/create-agent.sh` lays the agent with
no loop, and the operator installs its first through `install-loop`. So where the
agent's folder or `loop/` does not stand, or `loop/` holds no loop, a serving binding
refuses `ConfigInvalid` naming `loop`, and no run starts.

**Several loops, by name**, from the operator contract's version 10 (section 8.9 there),
on the operator's rulings of 2026-12-16 that every source at the gate is declared to a
predefined loop (`state-management-spec-15` VB-LOOP and VB-ROUTE). `loop/` holds up to
`LOOPS_LAID` (8) loops. A loop is its wire file `loop/<name>.py` beside its cap file
`loop/<name>.cap`, the name under the grammar `[a-z0-9-]{1,64}`, other than `wires`, and
the cap file the decimal `max_decodes`, 1 to 63 with no leading zero, and a newline. A
`<name>.cap` with no `<name>.py` is no loop and is not read, nor is any entry outside
the grammar. A `<name>.py` with no `<name>.cap`, a ninth loop, and `wires.py`, the
retired layout's one wire file, each refuse, the last naming it whatever stands beside
it, since `wires` is no loop's name. `deploy/update-stack.sh` moves it, as root, before
an agent's validate: `default.cap` holding 8 is laid first, as an install lays a cap,
then `wires.py` is renamed `default.py`, and the folder is synced, only where
`default.py` does not stand; where both stand, or `loop/` is a symlink or not a folder,
the update refuses naming the agent and leaves the folder as it stands, and a rollback
of the update puts back every move that may have happened. Every piece is judged on its
descriptor, each opened without following a link, and a piece out of its shape refuses
`BoundaryUnverified`, naming the piece and the check on standard error:

| Piece | Shape |
| --- | --- |
| The agent's folder | a directory, root's, written by no group and no other, no access entry, and its ancestors judged as the territory's are |
| `loop/` | a directory, `root:weaver-<name> 0750`, no access entry |
| `loop/<name>.py` | a regular file, `root:weaver-<name> 0640`, one link, no access entry, of 1 byte to 256 KiB |
| `loop/<name>.cap` | a regular file, `root:weaver-<name> 0640`, one link, no access entry, of at most 3 bytes, the cap and a newline |

Each wire file is opened through the judged `loop/` descriptor and read once through its
own, at most one byte past the bound. The enter carries every laid loop in name order,
each by its name, its wire file's path, the sha256 of the bytes read and its cap
(`weaver-types-Spec` section 4, `loops`), and names one of them the composer, `wires`:
the loop `default` where it is laid, else the first by name. The composer is one object
as before, and the launcher per loop is act D's (`weaver-coordinator-Spec` section 2.5).
Nothing is cached between verbs, so a laid change takes effect at the next load alone.
The grant file and the interpreter are not admin's: the launcher judges them
(`weaver-coordinator-Spec` section 2.5). A diagnostic binding looks at nothing and carries
no loop. **A restore does not change the laid loops**: they stand in the agent's folder,
not in state, so a save point restored runs with the loops laid at the next load.

**`install-loop` lays one loop**, on the operator's words of 2026-11-29: "the loop
goes in through the weaver-admin service". It takes the invocation lock, so it never
lays beside a load reading the folder. It touches no running agent, which goes on with
the files its load read.

**Its standard input is the operator contract's frame** (section 8.9): one line of at
most 4096 bytes with its newline, exactly
`{"length":N,"sha256":"<hex>","name":"<name>"}` and no other member, or that line ending
`,"max_decodes":C}` after `name`, `N` an integer from 1 to 262144, `<hex>` 64 lowercase
hex characters, `<name>` under the name grammar and `C` an integer from 1 to 63 with no
leading zero, 8 where absent. The name and the cap travel on standard input, never as an
argument, since the strict sudo rule takes none a caller chooses. Then exactly `N`
bytes, and the end of input. It reads its input straight from the descriptor, at most
one byte past the line's bound and one past the count, and waits for the whole of it at
most 30 seconds from its start. Then, in order:

1. **The input is judged.** Each of the following refuses `LoopRefused` naming its
   cause, and nothing is written:
   - `frame`: a line out of its shape, bytes short of `length` or past it, or an input
     not ended within the 30 seconds;
   - `name`: a name outside the grammar;
   - `cap`: a cap out of its range, or written with a leading zero;
   - `digest`: a digest that differs;
   - `encoding`: bytes that are not UTF-8, or that hold a NUL.
2. **The agent's folder is judged** as the table above judges it. `install-loop` never
   makes it: `deploy/create-agent.sh` lays it, and where it does not stand the install
   refuses `BoundaryUnverified` naming it. `loop/` is made `root:weaver-<name> 0750`
   where it does not stand, with no access entry, and judged where it does. The names
   laid are listed as the load lists them, and a ninth name, where 8 are laid and the
   name is not among them, refuses `LoopRefused` naming `count`, nothing written. A
   name already laid is replaced alone, and every other loop stands as it stood.
3. **The two files are written and replaced atomically, the cap first.**
   - Each is written to its temporary file, `loop/.<name>.cap.partial` and
     `loop/.<name>.py.partial`, made with `O_EXCL` and set to `root:weaver-<name> 0640`
     through its descriptor. A stale one, which a killed install left, is removed
     first, under the lock.
   - Each is written and synced, its modification time set to the wall clock through
     its descriptor, and renamed over its file: the cap, then the wire file. So the
     wire file's modification time is the moment the install laid it.
   - Where the wire file is not laid, the name's old cap is put back, or a new name's
     cap removed, so the name stands as it stood. An install killed between the two
     renames leaves a new name a stray cap, which is no loop, and a laid name its new
     cap beside its old text, which `read-loop` names; installing again lays both.
   - The folder is then synced. So a load finds the old loop or the new one whole, or,
     after a kill between the renames, a laid name's new cap beside its old text.
4. **The folder is judged again by the load's own judge**, the same code, and the bytes
   it read and the cap are compared with the frame's. So an install a load would refuse
   is never answered installed. A refusal here answers the judge's refusal, the file
   laid.
5. **The outcome is recorded and answered.** Every outcome's `admin.log` line names the
   loop, and its cap, as `loop` and `max_decodes` where the input read, and from the
   rename on the sha256 and the byte count laid, a refusal at step 4 included, so the
   log names what stands in place of the old loop (section 8). The answer is
   `LoopInstalled`, naming `sha256`, `bytes`, `name` and `max_decodes`.

A refusal before the rename leaves the agent's folder as it stood: a `loop/` the install
made is removed through the agent's folder's descriptor, so a folder left closed or empty
never refuses a later install, load or read.

**`read-loop` reads one loop back, or lists them**, on the operator's words of
2026-11-29: "it needs to be in and out". It reads one line on standard input within 30
seconds, at most 128 bytes with its newline, exactly `{"name":"<name>"}` or
`{"list":{}}`, the newline optional, else `LoopRefused` naming `input`, before it opens
anything. It takes no lock, not even the brief shared hold `show` takes, so it never
waits on a holder, and it writes nothing in the agent's folder. It judges the loop
folder with the load's own judge, which reads a wire file at most one byte past 256
KiB. Its `admin.log` line names the loop asked as `loop`. It answers on
standard output:

- **No loop:** where the agent's folder or `loop/` does not stand, or no loop of the
  name is laid, `NoLoop`, alone, at exit 0, and a list `LoopsListed` with no loop. The
  agent's folder is judged first, as the load judges it, so one out of its shape refuses
  even where no `loop/` stands.
- **A laid loop:** where the loop stands and judges, at exit 0, `LoopLaid` on one line,
  then exactly the wire file's bytes, then nothing. `LoopLaid` names `sha256` and
  `bytes` of those bytes, `laid`, the wire file's modification time read from the
  judged descriptor, in UTC (RFC 3339, to the second), `name` and `max_decodes`. The
  bytes are the answer, so where the write of the line or the bytes fails, the program
  exits non-zero.
- **The list:** at exit 0, `LoopsListed`, every laid loop by `name`, `sha256`, `bytes`,
  `laid` and `max_decodes`, in name order, with no bytes after it.
- **A refusal:** where the judge refuses, that refusal at exit 1, so a reader is told
  why a load would refuse. That covers a piece out of shape, a wire file with no cap, a
  ninth loop, `wires.py`, an empty file, a file of more than one link, and a file past
  the bound. A read by name lists the laid loops as the load does and judges the one
  named; a list judges every one.

**`remove-loop` removes one laid loop**, on the operator's approval of 2026-12-17.
Without it, a mistyped name would hold one of the 8 places until the agent is made
again. It is its own line rather than a form of `install-loop`'s frame, so each line's
judge stays exact and an operator can grant installs without removals. Its steps:

1. **Its line is read first**, before any lock or any look: `{"name":"<name>"}` alone,
   the name under the grammar above and not `wires`, read as `read-loop`'s line is read,
   at most 128 bytes within 30 seconds of its start. The list's line and any other
   refuse `LoopRefused` naming `input`.
2. **The invocation lock is taken**, as `install-loop` takes it, so a removal beside a
   load, an install or another removal refuses `InvocationInFlight`.
3. **The agent's folder is judged** as `read-loop` judges it, and where it or `loop/`
   does not stand the answer is `NoLoop`. Then `loop/` and its laid names are judged as
   the load judges them: a folder the load would refuse removes nothing and refuses
   `BoundaryUnverified`, naming why on standard error.
4. **The loop is looked for by its name.** A name not laid answers `NoLoop`, and a
   stray cap with no wire file beside it is no loop and is left. A laid one is judged as
   the load judges it, and a refusal there removes nothing.
5. **Its wire file is unlinked, then its cap, and `loop/` is synced.** A kill between
   the two leaves a stray cap, which is no loop. The answer is `LoopRemoved` naming the
   loop, and the act's `admin.log` line names the removed wire file's `sha256` and
   `bytes` and the loop as `loop`.

**No running agent changes.** The load read its loops once, and the next load runs what
is laid, as an install's change is taken. Removing the last loop is allowed, and a
serving load then refuses as one with no loop laid does. **The removal does not look
at the routes.** Admin cannot read the routes standing in state without a run, so a
route naming a removed loop is refused at the next load, as one naming a loop never
laid is. Weaver Web removes a loop only after it lays routes that no longer name it,
and the list lets it check that.

**The schema, laid.**

**The agent owns its schema, and nothing on the agent's side changes it**, on the
operator's rulings of 2026-12-11: "the agent owns it own schema. HOWEVER that schema is
created by weaverweb ... we do not allow the agent to edit its own schema", and "a
changed schema makes a new agent". Weaver Web writes the file and keeps it as a numbered
version, this crate lays it in the agent's territory once, and the state member stands
its tables and enforces them (`weaver-state-Spec` section 3). The loop, the gate, the
coordinator loop and the member never write it, and no verb replaces it: a changed
schema is a new agent, made on a clean appliance with its schema and its state brought
in, so there is no replace and no migration in place. **Its grammar is the floor's**
(`weaver-types-Spec` section 2.1), and **the declaration binds it by
digest**: `[state-schema]` names the file's `sha256`, over its bytes as laid with no
canonical form, Weaver Web's `version` and the producer's `origin`. **Weaver Web writes
no agent file**, on the planning seat's note of 2026-12-11 on a measurement of Weaver
Web: it hands over the file's bytes and names their sha256, version and origin. So
`[state-schema]` is written on the agent's side, and **this crate is its one writer**:
`lay-schema` writes both the laid file and the declaration's `[state-schema]`, or
refuses. **So the key and the laid bytes cannot disagree: admin writes both, or
refuses.** A new agent's declaration carries no `[state-schema]` until its schema is
laid (`weaver-types-Spec` section 2).

**`lay-schema` lays the file and writes the key.** Admin-con reaches it through the
operator contract's `lay_schema` (section 8.16), and an operator at the box runs the
same line from a root shell. **`deploy/create-agent.sh` lays a schema at creation,
template 1 where the operator names none** (the operator's word of 2026-12-12): its
`--schema`, `--schema-version` and `--schema-origin`, given together, name the file,
the version and the origin, and without them it lays `deploy/schema-template-1.toml`
at version 1 with origin `weaveragent-template-1`. It runs `weaver-admin lay-schema
<agent>` itself with that frame as its last step, after the connector's probe, the
weaver-admin service and gate-con's path unit, so this crate stays the one writer of the
file and the key, and a lay refused there leaves the agent whole with no schema, the run
saying it stands made. A lay answered `InvocationInFlight`, another verb holding the agent
once the service stands, is asked again at most 3 times, 2 seconds apart, and then
refuses naming the verb in flight (the planning seat's note of 2026-12-12). A lay
answered `SchemaLaid` with the frame's digest is laid, `again` true included. **`--no-schema` lays none** (the planning seat's note of 2026-12-12): given
alone, with none of the three, it makes the agent with no schema and asks admin
nothing, for the move that puts an agent, its state and its loop on an appliance
together, which lays the producer's staged schema through `lay_schema`, since a laid
schema is never replaced. Its standard input is the operator contract's frame, as
`install-loop`'s: one line of at most 4096 bytes with its newline, exactly
`{"length":N,"sha256":"<hex>","form":"schema","version":V,"origin":"<string>"}` and no
other member, or that line ending `,"routes":"required"}` after `origin`, the frame
the service writes on a connection of version 9 (below, what `lay-schema` refuses
beside the file's grammar), `N` an integer from 1 to 65536, `<hex>` 64 lowercase hex
characters, `V` an integer from 1 to 2^63 - 1 and `<string>` a string of 1 to 255
bytes, each a printable ASCII byte (0x20 to 0x7E), the rules of `[state-schema]`'s
`version` and `origin` (`weaver-types-Spec` section 2.1). Then exactly `N` bytes and
the end of input, read as `install-loop` reads it, within 30 seconds of its start.
Then, in order:

1. **The input is judged**, each refusing `SchemaRefused` naming its cause before any
   lock is taken, and nothing is written: `frame`, `digest` and `encoding`, as
   `install-loop`'s step 1, `frame` also naming a `version` or an `origin` outside its
   rule.
2. **The locks are taken** as `install-state` takes them: the invocation lock, then the
   run lock. A held run lock refuses `AgentRunning`, an invocation in flight
   `InvocationInFlight`, and from S0d a cgroup still holding a run's leftovers
   `AgentRunning` naming them, killing nothing (section 3.0). It stands no run, recovers
   nothing and publishes nothing, and holds both locks until it answers, so no load
   reads the territory beside a lay.
3. **The declaration and the bytes are judged**, under the locks. It takes the parse
   alone, as `check-model` does (the model's check at pairing, below), the territory
   judged first as every verb's (section 9). A declaration that does not parse refuses
   `ConfigInvalid` as the parse names it, a declaration electing the retired `none`
   among them (`weaver-types-Spec` section 2). One whose binding stands no declared
   table, a diagnostic binding, refuses `ConfigInvalid` naming `state-schema`, since the
   key would make the parse refuse it. Bytes the floor's schema grammar refuses
   (`weaver-types-Spec` section 2.1) refuse `SchemaRefused` naming the member the parse
   names. Then a frame asking for `routes` refuses a schema that declares none,
   `SchemaRefused` naming `routes`, and a named query that hides the `origin` of a table
   taking appends or rules refuses `SchemaRefused` naming `grammar` with `query.<n>`
   (below).
   **The lay judges the file under the grammar and proves no named query**: this
   crate links no engine, so a query is proved only by the state member at its open
   (`weaver-state-Spec` section 3). A laid file whose query does not prove refuses the
   first serving load or `install-state` that stands the member, the member answering
   `restored` with `query-refused: <name>`, and a laid schema is never replaced. The
   remedy is a new agent laid with a corrected file, on the operator's ruling of
   2026-12-11 that a changed schema is a new agent. Proving each query before the file
   is handed over is the producer's, Weaver Web's.
4. **What stands is read**, and decides what is written. Where `schema.toml` stands in
   the territory, it is opened, judged on its descriptor and read as the inventory
   opens, judges and reads it (above, the schema is judged here too), and a file that
   stands and does not judge refuses `BoundaryUnverified` naming it. Then:
   - **Nothing is laid and the declaration names no schema**: the file is laid (step 5),
     then the key is written (step 6).
   - **The laid bytes and the declaration's three members equal this frame's**: nothing
     is written, and the answer names `again` true.
   - **The file stands with these bytes and the declaration names no schema**, which a
     lay stopped between its two writes leaves: the key is written (step 6), and the
     file is left as it stood. Step 3's judgments come first, so where they now refuse
     those bytes the lay asked again refuses there and writes nothing, the file standing
     with no key: a frame asking for `routes` the file lacks, or a named query the
     reading refuses. A frame without the member, a root shell's or one on a connection
     of version 8, completes the first. Otherwise no lay completes the file and none
     replaces it, so the operator takes the agent down and creates it again
     (`deploy/HowToDeployANewAgent.md` section 7) with a corrected schema.
   - **Any other case** refuses `SchemaRefused` naming `laid` and writes nothing: other
     bytes laid, a declaration naming another schema or other members, or one naming a
     schema where no file stands. A changed schema is a new agent, so nothing is ever
     replaced.
5. **The file is laid once, and never replaced.** The temporary `.schema.toml.partial`
   is made beneath the territory's descriptor with `O_EXCL` and set to
   `root:weaver-<agent>-admin 0640` through its descriptor, as `agent.toml` and the kept
   prompts are (section 9), a stale one a killed lay left removed first, under the
   locks. It is written and synced, renamed into place with `RENAME_NOREPLACE`, so a lay
   never replaces a file whatever stands at the name, and the territory is synced.
6. **The key is written into the declaration**, whole. The temporary
   `.agent.toml.partial` is made beneath the territory's descriptor with `O_EXCL` and
   set through its descriptor to the owner, group and mode `agent.toml` was judged at,
   `root:weaver-<agent>-admin 0640` (section 9), a stale one a killed lay left removed
   first. It receives the declaration's bytes as the parse read them, a line feed where
   they do not end in one, then the table appended: `[state-schema]`, then `sha256`,
   `version` and `origin` as the frame names them, one to a line, `origin` a TOML basic
   string with each `"` and `\` escaped. The temporary is parsed again by the floor's
   parse and its `[state-schema]` compared with the frame's three, so a declaration a
   load would not read is never put in place. It is synced, and **directly before the
   rename `agent.toml` is read again and compared byte for byte with what the parse
   read**: an operator's edit of the declaration while the lay held its locks, which
   admin's locks do not cover, refuses `BoundaryUnverified` with the temporary removed
   and the declaration not renamed, so an edit is never lost under the appended key. It
   says on standard error that the declaration changed and that `schema.toml` stands with
   the frame's bytes, and never `laid`, which answers another schema: step 5 may have
   laid the file in this same lay. The same lay asked again reads the edited declaration
   and completes it, step 4 finding the file and no key. Otherwise it is renamed over
   `agent.toml`, and the territory is synced. This rename is the one write of a lay that
   replaces a file, and what it replaces is the same declaration with the table
   appended. An edit that lands between that second read and the rename is the one
   window left, as narrow as `sudoedit`'s own rename.
7. **Both are judged again** by the inventory's own judge of the schema, the same code,
   the declaration parsed again from the territory and the file read beneath it, so a
   lay the inventory would refuse is never answered laid. A refusal here answers the
   judge's refusal, with what was written left in place.
8. **The outcome is recorded and answered.** The `admin.log` line names the sha256 and
   the byte count, the frame's `version` and `origin`, and which of the two it wrote,
   the file, the key, both or neither, and the act's record is queued as every verb's
   but the four reads' (section 8). The answer is `SchemaLaid`, naming `sha256`,
   `bytes`, `version`, `origin` and `again`, true where both stood already and nothing
   was written.

A refusal before a rename leaves the territory as it stood, the temporaries removed, and
a lay stopped between its two renames leaves the file laid and the key unwritten, which
every inventory refuses as no schema named and the same lay asked again completes. The
declaration's other members are never changed by a lay. A hand edit of `[state-schema]`
through `sudoedit` that moves it off the laid bytes refuses at every inventory, as a
schema not laid does. No verb reads the file back: Weaver Web keeps the bytes it wrote
and names their digest in the frame. The file is read by the inventory of every verb
that takes it (above), and by no verb that ends or reads a run. **The instrument is
perturbation.** A lay whose bytes differ from a laid file, and one whose `version` or
`origin` differs from the declaration's, each refuse `laid` and leave the file and the
declaration as they stood, watched to fail when the comparison is dropped. A lay into a
new agent's declaration writes the key, which then parses to the frame's three, watched
to fail when step 6 is dropped. A lay asked again after one stopped between its two
writes writes the key and answers `SchemaLaid`, watched to fail when that case is
dropped. A serving load whose declaration names no schema refuses `ConfigInvalid`
naming `state-schema`, and so does one whose declared schema is not laid, each watched
to fail when the inventory's look is dropped. A diagnostic load's inventory opens no
`schema.toml` and hands an enter naming no `schema`, watched to fail when the look runs
whatever the kind, and the diagnostic inventory then refuses naming `state-schema`.

**The prompt and the save points.**

**The held turn: `release-turn` and `refuse-turn`**, on the operator's ruling of
2026-12-16 at 02:54 UTC (`weaver-admin-operator-contract` section 8.17, whose state
table is the authority). Each reads one line on standard input within 30 seconds,
exactly `{"run":"<run>","turn":"<turn>"}`, each value 1 to 256 bytes with no control
character, else `HoldAnswerRefused` naming what failed. It takes no lock and judges no
state. It dials the agent's coordination socket and opens the held turn's exchange with
the answer of its own name, the run, the turn and the uid of section 2's cause, and
waits at most 10 seconds. It answers `TurnReleased` or `TurnRefused` from the
coordinator loop's answer, `NotHeld` from `NotHeld` and from every `OutOfOrder`, and
`Unanswered` where no worker accepts the dial or answers in time. Its `admin.log` line
names the answer, the run, the turn and the uid.

**A channel's conversation: `set-conversation`**, on the operator's rulings of
2026-12-16 at 18:42 and 18:43 UTC (`weaver-admin-operator-contract` section 8.19, whose
state table is the authority). Only the operator sets a channel's current conversation,
through this line from Weaver Web or a root shell, one conversation at a time per
channel, and no loop sets it. A channel is a route, named by its `position`
(`state-management-spec-15` VB-ROUTE). It reads one line on standard input within 30
seconds, exactly `{"channel":P,"conversation":"<c>"}`, or `null` for `"<c>"` to clear
it, at most 128 bytes with its newline, `P` a decimal integer from 0 to
9007199254740991, the largest integer a JSON reader holds exactly, and `<c>` 1 to 64
bytes of ASCII letters, digits, `.`, `_` and `-`, else `ConversationRefused` naming
`input`. It takes the invocation lock, refusing `InvocationInFlight` where an invocation
holds it. **It keeps the setting first.** `conversations` in the territory,
`root:weaver-<agent>-admin 0640`, holds one line
`{"channel":P,"conversation":"<c>","uid":U}` per channel that has a conversation, in
`channel` order, `U` the uid of section 2's cause, at most `CONVERSATIONS_HELD` (64)
lines. The act replaces that channel's line, or removes it for `null`, by the
temporary-file and rename steps the loop's files use, and a 65th channel refuses
`ConversationRefused` naming `count`. **Then it tells a serving worker.** In S2 and S3
it dials the coordination socket with the exchange of that name
(`weaver-admin-coordinator-contract` section 3), carrying the channel, the conversation and
the uid, and waits at most 10 seconds. It answers `ConversationKept` naming the channel,
the conversation and `at`: `next_turn` where the coordinator loop took it, and
`next_load` where no serving worker stands, where none answers in time, or where the
coordinator loop answers `OutOfOrder`, the setting held in every case. A listener at the
socket that is not the agent's worker is treated as no worker: `next_load`, said on
standard error, and it is told nothing (`weaver-admin-operator-contract` section 8.19).
**An install that did not conclude holds every setting back**: directly before the
emptying, an install's `Seeding` run writes `seeding.pending` in the territory, beside
`conversations` and written as it is, root's, grouped to the access group, mode `0640`,
by a temporary and a rename with the territory synced. So it survives a reboot as the
room's save point does, where the run directory, on a tmpfs, does not. The install
removes it once it answers, and a serving load removes it once it has published the room
under the run lock, each syncing the territory. Where it stands, `set-conversation`,
under the invocation lock, refuses `InvocationInFlight` while a run holds the run lock
or the room holds a finished save point not yet published, saying so on standard error
and keeping nothing; with the lock free and the room drained the record is stale,
removed, and the setting goes on. A removal missed costs one refusal, never a setting
kept past the routes it named. **It survives an unload**: the file is the operator's
setting, not state, and a serving load reads it under the run lock and hands each line
on the enter as `conversations`. Its 64 lines bound that member at 8209 bytes as the
enter spells it, `"conversations":` and the array with each line at its longest, 127
bytes, and the enter's complete-envelope check stands as before. A file that fails the
floor's judgment refuses the load `ConfigInvalid` naming `conversations`. **Every act
that may change the routes empties it**: `install-state` and `install-tables` directly
before their `Seeding` run stands, once every judgment and the selection have passed,
since from then a save point the run takes may become the next load's, published at the
leave or recovered later whatever the act answers; and `restore` in the step that names
the save point the next load seats, once the name is made the latest, since a restore
brings back the save point's routes (`state-management-spec-15` section 8). A refusal
before that point keeps every setting, and a file that will not go refuses
`BoundaryUnverified`. A file removed whose territory then fails to sync refuses the
same, and the act's line still names it emptied, since the settings are gone. Each may
number the channels otherwise, so the operator sets each channel again. Each of those
acts' `admin.log` lines names `conversations` emptied, and the next serving run's record
opens with no `conversation.set`. Its own `admin.log` line names the channel, the
conversation, `at` and the uid.

**The nine tables: `install-tables`**, on the operator's ruling of 2026-12-16 at 03:49
UTC (`weaver-admin-operator-contract` section 8.18, whose order is the authority). It
reads the frame of section 8.18 on standard input, as `install-state` reads its own.
**Before any lock** it judges the frame, reads the declaration and the laid schema,
refusing `ConfigInvalid` naming `state-schema` where the schema declares no `routes`,
judges the rows against the laid schema's nine tables by the floor
(`weaver-types-Spec` section 2.1), each declared table of the nine standing, and
`queries` where the schema declares it (`state-management-spec-15` VB-QUERIES), and no
key naming another, refusing `TablesRefused` naming `entries`, and `table` where the
entry is one of the nine's or `queries`, and runs the floor's checks of
`state-management-spec-15` sections 1, 2, 3, 4 and 7 and the `tools` digests, refusing `TablesRefused` naming the
table and the row. It then takes the locks as `install-state` does and, **under the run
lock, judges the declaration and the laid schema again** on the inventory it takes
there, so a declaration or schema changed since the first judgment refuses as the first
would. It judges the agent down (S0 or S0d, recovering S0d's save points first), finds
the save point the next load would seat, refusing `NoSavePoint` where none stands, and
stands the tables-form `Seeding` run naming it as the lineage
(`weaver-admin-coordinator-contract` section 3). It publishes the run's save point as the
latest, and the manifest line keeps the restored save point's `prompt`, a digest or
`null`, a run's report naming another refusing `Malformed` with the save point
published; where the restored line names none, recovered, the line holds what the run
read of the restored state. A run whose check or read-back fails publishes nothing. The
answer is `TablesInstalled`, and the `admin.log` line names the sha256, the byte count,
the save point and the entries' digest and count.

**What `lay-schema` and `install-state` refuse beside the file's grammar**, from
`state-management-spec-15`:
- **`lay-schema` refuses a schema that declares no `routes` where its frame asks for
  them**, `SchemaRefused` naming `routes`, by the floor's `declares_routes`
  (`weaver-types-Spec` section 2.1). The refusal is version 9's, on the operator's
  ruling of 2026-12-17: the service asks by ending the frame's line
  `,"routes":"required"}` on a connection of version 9 alone
  (`weaver-admin-operator-contract` section 8.16), and a frame without it lays as
  version 8 does, the service's on a connection of version 8 and a root shell's
  alike, so template 1 and `deploy/create-agent.sh`'s laying stand as they were. A
  serving inventory's refusal of such a schema, `ConfigInvalid` naming `routes`, lands
  with D1 and the runbooks (below), so no child before it changes a serving turn. A
  `Seeding` inventory of `install-state` never refuses it, so the old agent's state
  can be read out, but `install-tables` refuses it at both its judgments (above), so
  no tables-form run stands on a schema whose clear would name no table.
- **`lay-schema` refuses a named query that reads a table a named append or a
  `[[rule]]` names and selects no `origin` column**, `SchemaRefused` naming
  `grammar` with `field` `query.<n>`, the query's place, on the planning seat's answer
  of 2026-12-17 (`state-management-spec-15` VB-APPEND). **The member's proof at open is
  the final judge** (`weaver-state-Spec` section 3): it asks the engine which table and
  column each result column comes from. Admin links no engine, since it runs as root and
  parses a producer's text, so its judgment is a reading of the statement's text, and
  a schema whose query the reading admits and the proof refuses lays, then refuses its
  first load, and is never replaced. So the reading leans to refusal. It reads a table
  wherever a `FROM` list or a `JOIN` names one, a parenthesised one and one inside a
  subquery or a common table expression included, string literals and comments left
  out, and never an alias or a name a `WITH` clause binds. It admits the query only
  where the statement's first select list, the one the engine names its result
  columns by, holds for each such table an item that is the column `origin` by name,
  bare or under the table's name, its alias or a subquery's, or a star over the table
  read in that select's own `FROM`, bare or under the table's name or alias, an alias
  of the item's own allowed. **The forms only the proof catches** are an `origin` by
  name that does not come from the table, as a subquery's literal named `origin` or an
  `origin` two joined tables both hold, and the reading refuses some the proof
  admits, as a star over a subquery that selects the whole table and a scalar subquery
  selecting `origin`, which the producer rewrites. The probes both crates' tests read
  (`crates/weaver-types/tests/fixtures/query-origin-probes.txt`) record each verdict,
  the gaps named.
- **`lay-schema` refuses a schema whose named query reads a `hidden` table** or its
  search index (`weaver-types-Spec` section 2.1), `SchemaRefused` naming `grammar` with
  `field` `query.<n>`, by the same reading of the statement, and after an `IN` that
  names a table besides. A string standing where a table's name is due is refused beside
  any hidden table, since the reading keeps no string's text. The member's proof is the
  final judge here too, and the one judge of the rows of `queries`. A table some
  prepared write names is read as an append's is, for the `origin` its readers select
  and for the `operator` its installed rows carry.
- **`install-state` runs the floor's checks on the rows of the nine tables and of
  `queries`** it carries (`weaver-types-Spec` section 4.2, at the laying), after the
  rows' own judgment and before any lock, each table's rows across its parts in order.
  It refuses `TablesRefused` naming `check`, the table, the row's place among that
  table's rows counted across its parts, the check by its name and, for a check of one
  column, the column, as in
  `{"kind":"tables_refused","cause":"check","table":"routes","row":2,"check":"spelling","column":"caller_kind"}`,
  on the planning seat's answer of 2026-12-17 (`weaver-admin-operator-contract`
  section 8.16). The checks, and the `origin` rule below, run whatever version the
  connection that asked speaks, and the `routes` refusal alone is version 9's, so no
  lower connection lays rows unchecked (the planning seat's answer of 2026-12-17). It
  refuses a supervisory rule whose named append binds `noun`, or binds
  `received` where the rule's `receives` is not `turn`, since a rule has no single
  matched noun and receives no text but the turn (`state-management-spec-15`
  VB-APPEND and section 4). The routes' check of the agent's own principal reads the
  agent's uid and its groups, the gate's own count of a dialer's, only where an install
  carries one of these ten. An account that does not resolve, or whose groups do not
  read whole, a lookup of either source failing, refuses `BoundaryUnverified`, since
  a narrower set would admit a route naming a group the lookup missed.
- **A row of a table some named append names carries `origin` `operator`**: an
  `install-state` whose row of such a table holds an `origin` empty or of any other
  value refuses `TablesRefused` naming `check`, the table, the row, the check `origin`
  and the column `origin`, before any lock, on the planning seat's answer of
  2026-12-17. Admin never writes the value in: Weaver Web writes it, and admin carries
  the bytes as sent. An absent or `null` `origin` refuses first by the rows' own rule,
  `PromptRefused` naming `entries`, since the grammar holds that column required.

**The runbooks change in D1**, the code child that derives the access rule from
`routes`, and not in B8, the gate's child, which keeps reading the rule the raise
carries from the declaration until D1 swaps its source. **So version-6 routing lands
with D1 and never before it**: a dialer the declaration's rule admits but no route
names would be admitted and find no loop. Until D1 the coordinator loop runs the one
laid loop for every dialer, as version 5 does. In D1: `deploy/create-agent.sh`
stops writing the declaration's `allowed-uids` and instead writes the first `routes`
row the operator's first Install state carries (gate-con's uid and the agent's loop);
`deploy/HowToDeployANewAgent.md`'s declaration and first-install steps, and
`deploy/verify-lifecycle.sh`, `deploy/turn.py` and `tools/identity-run/run-arm.sh`
where they read or write `allowed-uids`, follow it, with `deploy/test_plans.py`'s
cases.

**`install-state` is `seed` renamed**, on the operator's ruling of 2026-12-11, "Seed is
renamed Install state". The old word `seed` stays an alias of `install-state` while the
service speaks version 8 to 12: the same verb, the same input and the same answers,
reached by its own fixed line, which an operator's rule grants beside
`install-state`'s. Its removal moves to a later version, not yet named
(`weaver-admin-operator-contract` section 8.16). The
binding `Seeding` and the answers `PromptSeeded` and `StateSeeded` keep their names in
this act.

**`install-state` enters the system prompt into state**, on the operator's ruling of
2026-12-02 that every administrative task goes through admin-con, the prompt included,
and his answers of the same day: the `Seeding` run enters the prompt "with no
generation", and "a new prompt replaces the old". It is the one path by which a prompt
enters state: the gate refuses every `system` line (`weaver-gate-world-contract` section
2). Admin-con reaches it through the operator contract's `install_prompt` (section
8.12), and an operator at the box runs the same line from a root shell.

**`install-state` also enters the agent's named state entries beside the prompt**, on
the operator's ruling of 2026-12-10 that an agent's path is pairing, then Prepare state,
then the loop, and his pick on the hub of the same day, "fill the store as it is now,
with seed widened to carry named entries", whose design reads "Admin's seed writes each
entry as a write event in its one run and publishes the save point" (hub choice
c-mxhwirb2-2). **An entry whose key names a table of the laid schema carries that
table's rows**, on the operator's ruling of 2026-12-11 that Install state sends each
table as one entry, and of 2026-12-14 that a table too large for one crosses as parts
that land together in the one run (step 2, below). Admin-con reaches it through the operator contract's
`install_state` (section 8.16), on the same root line, through its `seed_state`
(section 8.14) on the alias's, and, for an install too large for one frame, through its
`install_series` (section 8.20), a series of frames on the same root line (section
4.1), which is written ahead of its code. **An install replaces all of state**: its
`Seeding` run restores no save point, so the next load holds the install's prompt and
entries alone, and whatever a loop wrote since the last install is gone from the next load, though it stays in the trace, and a
rebuild from the trace honours the install in the event and field rows it rebuilds,
following the lineage the record names, where the install's `load` names none, and
rebuilds no declared table's rows in this act (`weaver-state-Spec` section 3). An entry
is removed by an install without it.

**Its standard input is the operator contract's frame**, as `install-loop`'s: one line
of at most 4096 bytes with its newline, then exactly `N` bytes and the end of input, read
as `install-loop` reads it, within 30 seconds of its start. The line takes one of two
forms, and a first line naming `form` `series` opens the series of section 4.1 in
place of a frame:
- **The prompt form**, exactly `{"length":N,"sha256":"<hex>"}`, `N` an integer from 1 to
  32768. The bytes are the prompt's text, and the install enters no entry.
- **The state form**, exactly `{"length":N,"sha256":"<hex>","form":"state"}`, `N` an
  integer from 1 to 262144. The bytes are one JSON object with two members, `prompt` then
  `entries`: `prompt` the prompt's text as a JSON string, and `entries` an array of at
  most 32 objects, each with two members, `key` then `value`. The entries' order is the
  order the run writes them in.

**The entries' canonical form** is the `entries` array spelled compactly, in the loop
contract's spelling of a written value (`weaver-coordinator-loop-contract` section 2.2), its
objects' members `key` then `value`, in the order given. Its sha256 is the entries'
digest, and the count is the array's length. Then, in order:

1. **The input is judged**, each refusing `PromptRefused` naming its cause before any
   lock is taken: `frame`, `digest` and `encoding` (not UTF-8, or holding a NUL), as
   `install-loop`'s step 1. Then the prompt's own two judgments (#743,
   `weaver-admin-operator-contract` section 8.12):
   - `encoding`: a control character, Unicode category Cc, other than tab, line feed and
     carriage return;
   - `frame`: an escaped length past 32768, the bytes of the text's JSON string form
     with the quotes excluded, as the contract counts it.

   **The state form's object is judged next**, still before any lock. It refuses
   `PromptRefused` naming `frame` where it does not parse as one object, holds a member
   other than `prompt` and `entries` or either twice or out of order, or where `prompt` is
   not a non-empty string or `entries` not an array. The prompt is then judged as the
   prompt form's text is, above. Each entry refuses `PromptRefused` naming `entries`
   where it is not an object with exactly `key` then `value`, where `key` is not a string
   of 1 to 255 bytes, where `value` is absent, `null` as the whole value, or outside the
   loop contract's write grammar (section 2.2 there: no fraction or exponent, nesting at
   most 64 deep, no member named twice, no lone surrogate), or where its spelling passes
   61440 bytes (`STATE_WRITE_VALUE_BOUND`). The array refuses `entries` where it holds
   more than 32 entries or names one key twice. **Why 32**: the answer names each entry's
   key and digest, and a verb's answer stays within 64 KiB (operator contract section 3).
   The worst key, 255 characters each U+0001, spells 1530 bytes escaped, so an entry's
   member in the answer is at most about 1640 bytes, and 32 of them about 52.5 KB beside
   the answer's other members.
2. **The agent is judged** as the load's inventory judges it (this section), its
   declaration, territory and laid schema included, with one exception
   named for `install-state`: the loop is not judged, neither the agent's folder beside
   the config base and its ancestors nor `loop/`, since the `Seeding` run stands no loop
   and reads none, so an agent with no loop laid installs its state while its load still
   refuses `ConfigInvalid` naming `loop` (the planning seat's answer of 2026-12-04 on
   #739). An agent whose declaration names no schema, or whose declared schema is not
   laid, refuses `ConfigInvalid` naming `state-schema`, as its load does (the schema is
   judged here too, above), since the member stands the declared tables before the run
   writes an entry and an entry's key may name one. So a new agent's schema is laid
   before its state is installed. Every agent stands a state member, since a prompt held
   nowhere is seated nowhere: a declaration electing `none` refuses at the parse, which
   admin answers `ConfigInvalid` naming `state-store.engine` (`weaver-types-Spec`
   section 2). **Then `identity` is judged**, still before any lock: a prompt whose
   `identity` answer would pass the state seam's 1 MiB answer bound
   (`weaver-coordinator-state-contract` section 3) refuses `PromptRefused` naming
   `identity`, so no installed prompt is one a load cannot seat. Its cost needs the
   declaration's session, so it follows the agent's judgment: an oversized prompt to an
   agent whose declaration does not parse refuses `ConfigInvalid` first. Within the
   escaped bound of step 1 no prompt reaches the 1 MiB, and the check stands as the
   seam's own. **Then each entry whose key names a table of the laid schema is judged as
   that table's rows**, still before any lock, on the operator's ruling of 2026-12-11
   that Install state sends each table as one entry, or as parts (below). **An entry
   whose key names a table some `[[rule]]` names, or a part of one, refuses**
   `PromptRefused` naming `entries`: only the rules write a rule's table, each row
   naming its event and the member's mark (`state-management-spec-16` TF-ROW). Its
   `value` is a JSON array of
   objects, one per row, an empty array installing the table with no row. Each object
   holds only the table's columns, each at most once, and every `required` column and
   the key column present and not `null`. A value present is of its column's type: an
   `integer` column's an integer from -2^63 to 2^63 - 1, the engine's range, narrower
   than the write grammar's, a `boolean` column's `true` or `false`, a `text` column's a
   string, and a `json` column's any value of the write grammar, held as its compact
   spelling. A column that is not required may be absent or
   `null`, and absent reads as `null`. No two rows hold the same key value. The entry's
   spelling is held to the 61440 bytes every entry's is (step 1). **A table too large
   for one entry crosses as parts**, on the operator's ruling of 2026-12-14: the entry
   keyed by the table's name is its first part, and an entry keyed by that name, a `.`
   and a number from `2`, in decimal with no leading zero, is a further part. Part N
   stands only where part N - 1 stands earlier in the entries, other entries between
   them or not. Each part is the table's rows by the rules above, and no key value
   stands in two parts of one table. A key that is a declared table's name, a `.` and
   digits is judged as a part, so `notes.1`, `notes.02`, or `notes.3` with no `notes.2`
   before it, refuses. One of that shape whose name is no declared table's, or holding
   anything but digits after the `.`, is no part. Step 1's bounds of 32 entries and
   262144 bytes bound a table's parts, and the prompt and every table's parts share
   them. A table that needs more crosses in a series, whose bounds are section 4.1's. A
   part holding one row spells it inside `[` and `]`, so a row whose compact
   spelling is over 61438 bytes can never cross, and a producer that splits a table
   refuses it, or a table the frame cannot hold, and never truncates a row or leaves rows
   out. **A split table's first part states its count**, on the operator's pick of
   2026-12-15: its value is an object of exactly `parts`, an integer of 2 or more, and
   `rows`, the part's rows, its compact spelling at most 61440 bytes. A later part is
   its rows alone, and a table in one entry is its rows alone, an array, stating no
   count. A part missing, fewer parts standing than the first part states, a part
   extra, numbered above that count, a count that disagrees, below 2, stated by a later
   part or absent from a first part that later parts follow, and a later part with no
   first part before it each refuse (the operator contract's section 8.16). An entry out of these rules refuses
   `PromptRefused` naming `entries`, as step 1's entries refuse, and an entry whose key
   names no table and is no part is judged by step 1 alone and lands as before. **The key alone decides**: an existing
   agent's entry carried into a schema whose table bears its key's name, `entries` under
   template 1 (`weaver-types-Spec` section 2.1), is judged as that table's rows, and one
   whose key is that name, a `.` and digits, `entries.2` for one, is judged as a part of
   them. One holding a string, or any value that is not those rows, refuses
   `PromptRefused` naming `entries`, before any lock, and so does `entries.2` where no
   `entries` stands before it. So an agent holding such an entry is not carried under
   template 1, since a loop that reads that key by `read` would lose it. Moving such an
   agent (another key for the entry, another template, or a loop changed to find the
   rows by a named query) is the operator's and Weaver Web's, and admin converts
   nothing. **Then the enter is rendered** (#743): the enter that
   will carry the prompt to the coordinator loop, at its widest (the run's reference of
   the length every minted one has, the largest ordinal, a reset for the longer reason,
   every binary a run may hand named in the stack, the `schema` member at
   its widest with all four of its members, a 64-hex `sha256`, `bytes` 65536, `version`
   2^63 - 1 and an `origin` of 255 bytes each escaped, 510 bytes with every byte a `"`
   spelled `\"`, and under the state form the `entries` member at its widest, a 64-hex
   digest and a count of 32, or of 8192 for a series), must fit one coordination
   envelope of 64 KiB
   (`weaver-types-Spec` section 4), else `PromptRefused` naming `frame`. The escaped
   bound keeps the prompt to half the envelope. The enter carries the declaration's
   digest, not its text, so this refuses only a declaration
   whose parse hands on a member wide enough to carry the enter past it, such as a
   session's name, which the grammar does not bound. Nothing is taken before any of
   these checks, so the order costs nothing, and nothing is laid. The enter is judged
   again on the inventory taken under the run lock (step 3), before the room is touched
   or the copy laid, so a declaration saved since this step refuses the same way.
3. **The locks are taken** as a load takes them: the invocation lock, then the run lock.
   A held run lock refuses `AgentRunning` (section 3.0's `install-state` column), and an
   invocation in flight `InvocationInFlight`. The recovery a load makes of an ended run
   (S0d) is made first, as the load makes it.
4. **The copy is laid.** `prompts/<sha256>` in the territory, `root:weaver-<agent>-admin
   0640`, written, synced and renamed into place atomically as `install-loop` lays the
   wire file, so `read-prompt` can answer the text a save point holds. A copy of the
   same digest already standing is judged by its bytes and kept. **Under the state form
   the copy is the prompt's text alone**, decoded from the object's `prompt` member and
   named by that text's own sha256, which the manifest line's `prompt` names, not the
   frame's bytes or digest.
5. **One run stands under the `Seeding` binding** (section 6). The start step stands the
   worker and the state member, and no gate, no SPU and no loop: the run makes no
   generation, so it needs no device and no model resident. The enter carries the
   prompt's text and, as every serving and `Seeding` enter does, the laid schema in its
   own sealed memfd (`weaver-admin-coordinator-contract` section 3), so the member stands
   the declared tables before the run writes an entry. The coordinator loop seats
   nothing, authors the run's `load`, enters the prompt as one turnless `message.system`
   through the identity door (`weaver-coordinator-Spec` section 6.1), and answers the
   enter. **Under the state form the enter also carries the entries**, in a memfd
   holding exactly their canonical form, sealed against every write, growth and shrink
   and against further seals (`F_SEAL_WRITE`, `F_SEAL_GROW`, `F_SEAL_SHRINK`,
   `F_SEAL_SEAL`) before it is sent. It crosses as the enter's third `SCM_RIGHTS`
   descriptor, after the sink and the state channel's end (section 5), the laid schema's
   memfd and the act records' following it, so nothing more crosses at the exec and
   section 10's allowlist stands. The enter names the entries' digest and count. It cannot carry the entries themselves: it fits one
   coordination envelope of 64 KiB, and the prompt takes up to half of it. After the
   prompt's `message.system`, the coordinator loop writes each entry as a turnless
   `state.write`, in the entries' order, reads each back from the member before the
   next, and answers the enter only once every entry has read back as written
   (`weaver-coordinator-Spec` section 6.1). An entry that does not read back refuses the
   enter, and the run rolls back, the `Seeding` run publishing no save point, as the
   prompt's own refusal at the door does. **An entry whose key names a declared table is
   written the same way**, one turnless `state.write` carrying its rows whole, so the
   rows cross the trace, and the member lands them in that table in the same transaction
   (`weaver-state-Spec` section 4).
6. **The run leaves cleanly at once**, as a graceful unload with no turn and no
   wind-down: its save point is taken and published, and holds the prompt as the newest
   run's turnless `message.system`. Every later load's `identity` answer carries that
   run's messages, and the coordinator loop seats them as the prefix. It also holds each
   entry as that run's `state.write`, so a loop's `read` of a keyed entry, one whose key
   names no table of the laid schema, answers the installed value at every later load
   until a write of its own under the key is newer (`weaver-coordinator-loop-contract`
   section 2.2, the newest write wins). **A row of a declared table is not found by
   `read`**, which answers from `event` and `field` by the write's key, so a `read` of
   the table's name answers the entry's value as written, the rows whole, and a loop
   finds one row by the named query ask (`weaver-coordinator-loop-contract` section 2.2,
   row 10). So an existing agent recreated under template 1 has its entries installed as
   keyed entries, an agent holding an entry keyed `entries`, or `entries.` and digits,
   not carried under it (step 2), and they are rows of `entries` only where the operator
   or Weaver Web installs them so (`weaver-types-Spec` section 2.1). The coordinator
   loop reports the entries' digest and count beside the prompt
   (`weaver-admin-coordinator-contract` section 3), and the published manifest line carries
   them (section 6).
7. **The outcome is recorded and answered.** The `admin.log` line names the prompt's
   sha256 and byte count and the save point published, and under the state form the
   entries' count and digest. The answer to the prompt form is `PromptSeeded`, naming
   `sha256`, `bytes` and `save_point`. The answer to the state form is `StateSeeded`,
   naming the same three and `entries`: for each entry in write order its `key`, the
   `sha256` of its value's spelling and that spelling's `bytes` (`weaver-types-Spec`
   section 4). A save point whose reported entries' digest or count is not the frame's
   is no install, as one whose prompt is not the frame's is not.

**A run that does not leave cleanly publishes nothing new at its `install-state`.** Its
failure is the load's or the leave's refusal, named as those verbs name it, and a
half-entered prompt is never seated, nor a part of the entries: the save point is taken
only after the enter is answered, and the enter is answered only once every entry has
read back. **A save point the run took and did not publish is recovered as any run's**
(the Planner's ruling of 2026-12-02 on #715): where the run ended after step 6 took its
save point and before its publication, the file stays in the member's room, and the next
`load`, `unload` or `install-state` publishes it as recovered (section 6), so the prompt
may still become the latest. `install-state`'s refusal says so in that case, beside
naming the step that failed, and the `admin.log` line names the file left in the room.
Otherwise the next load restores the save point that was latest before. The copy laid at
step 4 stays, read by no load until a recovered save point names it.

**The rows' judgment is watched by perturbation.** Under template 1, a state-form frame
whose one entry is keyed `entries` and holds a string refuses `PromptRefused` naming
`entries` before any lock, nothing laid and no run stood. The perturbation drops step
2's look for the key among the laid schema's tables, and the string, judged by step 1
alone, passes to the run.

**The value is one across four places**: the frame's `sha256`, the `admin.log` line, the
`Seeding` run's `message.system`, whose text it digests, and the identity recall's
`seated` at every later load (`weaver-trace-Spec` section 3, #619).

**`read-prompt` reads back what the published manifest makes the next load seat.** A
save point waiting in the member's room may be recovered first (section 6), and the next
load then seats its prompt instead: the case of an `install-state` that took its save
point and did not publish it, whose refusal already said the prompt may still become the
latest (the Planner's ruling of 2026-12-02 on #715). It takes no lock and writes
nothing, as `read-loop`. It reads the manifest's latest line (this section) and its
`prompt` member. Where the member names a digest whose copy stands in `prompts/` and
digests to its name, it answers `PromptHeld` on one line, naming `sha256`, `bytes` and
`save_point`, then exactly the bytes, at exit 0. A copy is read within 262144 bytes, the
frame `seed` admitted before #743, so a copy an earlier build kept still reads back,
though `install-state` lays none past 32768 now. Where the line holds no prompt, or no
manifest stands, it answers `NoPrompt`, and where the copy is not kept, `PromptUnkept`
naming `sha256` and `save_point`. Where the line carries no member, written before the
member existed or holding more than one prompt message (this section, the manifest
line's `prompt`), it answers `PromptUnknown` naming `save_point` (the Planner's ruling
of 2026-12-02 on #715): its state may hold a prompt the former seeding turn entered,
which the next load seats, and admin holds no digest of it. Each answers at exit 0. A
copy that stands and does not digest to its name refuses `BoundaryUnverified` naming it.

**`list-save-points` lists what a load can restore.** It takes no lock and writes
nothing. It answers `SavePoints` at exit 0: every manifest line in ordinal order,
newest last, each with `name`, `sha256`, `ordinal`, `taken`, `how` (`published` or
`named`), `prompt` (`null` both where the line holds none and where it carries no
member; `read-prompt` tells them apart for the latest line alone), and `loadable`, `true` where the line's file stands and judges as
the load judges the latest, or the reason it does not. Where the object would pass the
64 KiB a verb's answer carries (`weaver-admin-operator-contract` section 3), the oldest
lines are left out and `cut` names how many, but the newest line and each marked save
point's stay. The object's `keep` and a line's `marks` are what `save-points.kept` holds
(below). A manifest that does not read refuses
`BoundaryUnverified` as the load would.

**The manifest line's `prompt`** is the sha256 the save point's run seated or entered,
taken from the `prompt` member of the coordinator loop's `SavePointTaken` or `Left`
(`weaver-admin-coordinator-contract` section 3), `null` where the run held none. A line
written before the member existed carries no member, which is not `null`: its prompt is
unknown to admin, and `read-prompt` answers `PromptUnknown` over it. **So does a line
whose save point holds more than one prompt message** (the planning seat's decision of
2026-12-04): an agent seeded by more than one seeding line before the prompt went
through admin holds several turnless `message.system` events, which no one sha256
names, so the coordinator loop's report leaves `prompt` out and admin writes no member.

**The manifest line's `entries`** is `{"count":N,"sha256":"<hex>"}`, the count and digest
of the entries a state-form install's `Seeding` run wrote,
taken from the `entries` member of
the coordinator loop's `SavePointTaken` or `Left` (`weaver-admin-coordinator-contract`
section 3). It stands on that run's line alone. A serving run's line carries no
`entries` member, since its holdings are the install's entries and whatever its loop
wrote, which no one digest names, and so does a prompt-form install's line and every
line written before the member existed. **So does an install's line published as
recovered** (section 6): no report names
its entries, so admin writes no member, and the save point's holdings stand as taken. `list-save-points` and the operator contract's `save_points` do not carry it in
this version.

**The save points an agent keeps.** On the operator's approval of 2026-12-29, an agent
keeps its newest save points and beside them every marked one.
`weaver-admin-operator-contract` section 8.22 holds the state table and the words.

- **The file is `save-points.kept`, in the territory**: one JSON object of `keep`, 1 to
  1000, and `marks`, at most 100, each a `save_point` by its sha256 and the `owner` that
  marked it, `person` or a pack's number. `keep-save-points` alone writes it, by a
  temporary and a rename, as `conversations` is written. No file is ten and no mark. One
  that is not root's own, or does not read, refuses the verb and the list, and nothing
  is removed beside it, since a mark in it is not known.
- **`keep-save-points`** reads one line, at most 256 bytes: `{"keep":N}`,
  `{"mark":{...}}` or `{"unmark":{...}}`. It takes the invocation lock and no other, so
  it is answered while the agent runs. It marks only a save point that the manifest
  lists and whose file digests to its line, and answers `SavePointNotHere` for another.
  It removes nothing.
- **Save points are removed in one place alone**: at the end of an `unload` that stayed
  graceful, whose own save point is published, after its marker is closed. The run is
  gone by then, so nothing is removed that a run stands on, a replay's among them. A
  forced unload, an unload that took no save point, a replay's unload, `save-point`, an
  install, `restore` and `load` remove nothing.
- **What stays**: the newest `keep` that are counted, every file of each, and every
  marked one. The next load's save point is the newest, and the number is at least one,
  so it always stays.
- **What is counted**: a save point whose file stands and that no mark names. Those that
  carry one `idle_since` (below) count as one with the one it names, by the newest of
  them. Where that one is marked, none of them is counted, and all of them stay.
- **The order**: the files first, the oldest first, then the directory is synced, then
  the manifest is replaced (section 6). A file that is not removed stops it there, with
  the manifest as it was. A crash in between leaves lines whose files are gone:
  `list-save-points` says so of each, no load takes one while a newer one stands, and
  the next clean unload drops them. A line whose file is gone for another cause, newer
  than a counted one, stays and is never dropped.
- **A save point's files go after it.** The next load hands shell-con the lists that the
  lines left name, and shell-con removes the others from the store
  (`weaver-shell-con-Spec` section 12.7).
- **An update removes none.** `update-stack.sh` ends its verify in a graceful unload,
  and an agent made before `keep-save-points` could be told no number and laid no mark.
  Where the admin that the update replaces does not know the verb, and such an agent
  lists ten save points or more, the script sets the number first, one above what the
  manifest lists and at most 1000, and names it in its plan.
- **Nothing here refuses the unload**, which is done. `admin.log` takes one line for
  each file removed and one for what stopped the removal.

**A side talk in an agent that serves on would stand on a save point while an unload of
the agent's own ends.** No act builds one yet. The act that does names here what keeps
that save point.

**The manifest line's `idle_since`** is the sha256 of the save point that this one
counts with, taken from the member of that name in the coordinator loop's `Left` or
`SavePointTaken` (`weaver-admin-coordinator-contract` section 3): the run loaded it and
did nothing until its leave. Where the one it loaded carries the member itself, that
one's word is written, so a chain of idle loads names its first. A restore's line repeats
what the line before it says of the same file. A line without the member counts for
itself: a recovered one's, and every line written before the member existed.

**The model's check at pairing.** On the operator's ruling of 2026-12-09, who chose
"admin-con checks at pairing as root, with a new ask, overriding the #456 rule for this
one check", `check-model` confirms the serving decode binding's base against the
binding's `sha256` and `file-type` (`weaver-types-Spec` section 2). Admin-con reaches it
by `check_model` (`weaver-admin-operator-contract` section 8.13), and the console asks
it at the pairing's confirm, going on only on `ModelChecked`. On a standing stack no
console pairs, the operator runs the line from a root shell. It overrides
`weaver-admin-PRD` section 4.3's #456 rule for this one check. The rest of that rule
stands: the inventory, `validate` and `load` open no model file.

1. **The declaration is read and parsed**, under the invocation lock, with the agent
down (section 3). It takes the parse alone, not the inventory: no boundary is judged and
no store is asked. An agent with no config root refuses `NoSuchAgent`, and a declaration
that does not parse refuses `ConfigInvalid` as the parse names it, a serving decode
binding without the members among them. A diagnostic declaration refuses `ConfigInvalid`
naming `binding-kind`, though its parse admits both members: the check confirms a
serving binding alone, and a declaration naming no kind is serving.
2. **The artifact is read beneath one models root alone.** The artifact path must be
   absolute and lie under one of two roots, judged on its components as written, with no
   `.` or `..` among them: the agent's models root, its root's `models-root` or, where
   none stands, the model mount `/mnt/weaver/models` (section 9,
   `weaver-admin-Spec-vm-environment` section 1), or the stack's own models directory,
   `<prefix>/models`, where the runbooks and the carry install lay models. Where both
   roots hold the path, the deeper one is its root, so a `models-root` that holds
   `<prefix>/models` beneath it leaves the stack's artifacts judged from the stack's root.
   Any other path refuses `ModelUnread` with the reason `off-mount`. A descriptor is held on that
   root, opened as a directory from `/` by `openat2` with `RESOLVE_NO_SYMLINKS`, which
   triggers an automount where one stands. Every directory above the root must be owned
   by root and writable by neither its group nor others, so no other account can
   redirect that path, else `ModelUnread` with the reason `custody`. The root itself may
   be written by the pull's account. **Every file and directory of the artifact is
   opened from that descriptor** by `openat2` with `RESOLVE_BENEATH`,
   `RESOLVE_NO_MAGICLINKS` and `RESOLVE_NO_XDEV`, so a filesystem mounted beneath the
   root is not crossed, so the kernel resolves each relative link under its own hop
   bound, and an absolute link or a link that leads off the mount, one swapped in during
   the run included, fails the open. An `EAGAIN` from `openat2`, which the kernel
   answers on a `..` component when a rename or a mount anywhere moved during the
   lookup, is retried up to 8 times before it counts as a failure. The root read
   therefore never leaves the root, whichever account writes beneath it. **Each file is
   first opened with `O_PATH` and `O_CLOEXEC`** and must be a regular file by `fstat`,
   so a device node or a named pipe is refused before any open that could act on it.
   **It must have one link**: a file whose `st_nlink` is above one refuses `ModelUnread`
   with the reason `custody` before its bytes are read, since a hard link carries
   another file's inode beneath the root, made earlier or by any account, and no path
   rule sees it. **The agent's own account must not hold it**: a file or a directory of
   the artifact that the agent's uid owns, or that the agent's uid or one of its groups
   can write, refuses `ModelUnread` with the reason `custody`, which holds the base to
   `weaver-spu-PRD` section 7 at pairing. It is then opened again by the same name under
   the same flags, read-only with `O_NONBLOCK` and `O_CLOEXEC`, and must be the same
   file by `st_dev` and `st_ino`, and its header and bytes are read through that second
   descriptor alone. A directory of the walk is opened the same way with `O_DIRECTORY`
   and listed through its own descriptor, and one already open on the walk's path, by
   `st_dev` and `st_ino`, refuses as a loop. **Names come from the entries as written**,
   never from a link's target: the split pattern, the container selection and the walk's
   relative paths read the names the artifact holds, as the SPU's do. The SPU reads a
   safetensors artifact's sidecars from its container's target directory, so a
   safetensors layout of links into a blob store does not load though it passes here,
   and the operator lays such a model as regular files. The files are the artifact's in
   the order the weights hash reads them (`weaver-spu-Spec` section 3): one file, a
   split's shards in split order, or a directory's regular files in the canonical walk's
   order, dot-entries outside it. A file that does not resolve, is not a regular file,
   leads off the root, closes a loop or cannot be read refuses `ModelUnread` naming it
   and the reason.
3. **The precision is read from the headers of the containers the load reads**, without
   loading, selected as the SPU's resolution selects them (`container_within` in the SPU
   crate, beside `weaver-spu-Spec` section 3's walk): a reference naming a file is that
   file and, where the file is one shard of a split, its split. A reference naming a
   directory selects, at the directory's top level alone, the regular files, dot-entries
   aside, whose names end `.gguf` or `.safetensors`: one such file, or the shards of one
   split sharing a stem and a count. Any other set is ambiguous, which the load refuses
   `ArtifactUnresolvable` and this check refuses `ModelUnread` naming the directory. One
   such file that is one shard of a larger split is a partial set, which the SPU's pin
   refuses at the missing shard, and this check refuses `ModelUnread` with the reason
   `unresolved` naming a shard it lacks. A reference written with a trailing slash names
   a directory: one that resolves to a file refuses `ModelUnread` with the reason
   `unresolved`, as the SPU's look refuses it `NotADirectory`. On
   a GGUF the precision is `general.file_type`, read from the file, or from the first
   shard where it is split, since a split's later shards carry its `split.*` keys alone.
   It is compared with the value the binding's name stands for. On safetensors it is the
   `dtype` of every tensor of every shard of the split, whichever shard the reference
   names, of which at least one carries the name's spelling and every other carries it
   or `F32`. Every other file of the walk, a sidecar or a later GGUF shard, is confirmed
   by its `sha256` alone. **The header is parsed from the opening bytes of the read that
   hashes the file in step 4**, each file read once, in order from its start, so the
   precision and the digest describe one read of the same bytes, and a change in place
   between two reads cannot be confirmed as a pair. The header read stops at 100,000,000
   bytes, the safetensors format's own header bound, on either format, and a header past
   it or one that does not parse refuses `ModelUnread`. **The first container's header
   fixes the format**, and a later shard of the other format does not parse: a later
   safetensors shard's header is parsed, and a later GGUF shard's opening four bytes
   must be the GGUF magic, its keys unread. A safetensors `dtype` that is not 1 to 16 bytes of ASCII capitals, digits and
   `_`, or a shard naming more than 16 distinct `dtype`s, does not parse either, so
   `found`, which lists them, stays within the service's 64 KiB answer. A safetensors
   artifact whose headers name no tensor is found `absent`. A mismatch, a GGUF with no
   `general.file_type`, or a name with no safetensors spelling over a safetensors
   artifact refuses `ModelMismatch` naming `file-type`, the declared name, what was
   found and the path.
4. **The bytes are hashed**: each file's SHA-256, over the one read step 3 parses its
header from, is compared with the binding's `sha256`, the one digest with a one-file
artifact and the list entry by entry with several. **Each file is read to the size
`fstat` gave at the open its bytes are read through, and no further**: a file that ends
before that size, or holds a byte past it, refuses `ModelUnread` with the reason
`changed`, so a file its writer keeps appending to cannot keep the check reading while
the invocation lock holds every verb of the agent. A mismatch refuses `ModelMismatch`
naming `base-sha256`, both digests and the file. **After the last digest, each directory
the walk listed is listed again through its descriptor**, and an entry added, removed or
renamed since the first listing refuses `ModelUnread` naming it, so an entry added
before that listing refuses rather than standing beside the files it confirmed. **Last,
every path the check resolved is resolved again** from the root's descriptor, as step 2
resolves it: the artifact's, that of each directory the walk listed, and each file's,
every shard of a split and every link's target included. Each must name the object the
check opened, by `st_dev` and `st_ino`, else `ModelUnread` naming it, so the answer is
about the objects each path named at its final resolution, and an object put in
another's place under the same name before then refuses. Nothing past that is detected,
an in-place change to a file's bytes included (the trust boundary, below). A digest of
the wrong shape refuses `ModelMismatch` as a mismatch does: one digest for several
files, a list for one, or a list whose length is not the count of files, so every file
read is held to its own digest.
**Between the digests and the second listings, a GGUF's chat form is judged** against
the list of `weaver-types-Spec` section 4.7: the header's `general.architecture` and the
SHA-256 of its `tokenizer.chat_template`, from the read of step 3. A form that is not
served refuses `ChatFormUntested`, as the load would, so it is learned when the agent is
made. A kind that the SPU does not carry at all refuses so too and is named, where the
load answers `ArtifactUnreadable`. A GGUF that names no architecture does not parse. **A safetensors artifact's form
is not judged here**: it stands in files beside the weights, and the load judges it.
5. **It answers `ModelChecked`** at exit 0, naming the `file-type`, the count of files
confirmed and the artifact, the digests staying the declaration's so the answer is
inside the root program's 64 KiB bound (`weaver-admin-operator-contract` section 8)
whatever the count, and appends one `admin.log` line naming the outcome, and at a
mismatch the check. It changes no state, starts no process, loads nothing and writes no
trace event. Its length is one full read of the base, which for a 30B model at 16 bits
is about 58.6 GB.

**It confirms each file's bytes as its one read found them, inside one trust boundary.**
The check and the load trust that no writer but the console changes the model's files
from the end of the pull to the first load and through each load. After the first load
nothing in this act binds any writer, the console included. The custody rule still
narrows who can write, and each load's BLAKE3 weights hash names only what that load
hashed. Neither detects an in-place change by another writer: not during the check's
hashing, where the entries and the inodes stay the same, not between the check and a
load, and not between the SPU's hash and the decoder's read. The custody rule, that no
file is one the agent's own account owns or can write (`custody`), narrows who can
write, and nothing in this act goes further. Step 4's second listing and final
resolutions refuse an entry added, removed or renamed before them and an object put in
another's place under the same name, and nothing past them. The console's half of the
boundary is its duty: from the end of its pull until the first load it changes nothing
along any path the check resolves, no file, no directory entry and no link on the way,
by writing, renaming, linking or removing (`weaver-admin-operator-contract` section
8.13). The BLAKE3 weights hash each load records names the bytes the SPU read when it
hashed them, not the bytes the decoder read, and the check answers SHA-256, so the
record has no check-time BLAKE3 to compare with: it identifies a later read and does not
by itself show that a change happened. **This check's known limit is the gap the #456
ruling named.** It reads as root, so a check passed here does not prove that the agent's
own account can read the file: a file root reads under a directory the agent's account
cannot traverse passes here. The SPU's resolution at a load, under the agent's identity,
answers that reach as it always has, and no second check is added for it, on the
operator's choice. **The check also holds at pairing alone**: no file is confirmed again
after it, and a change past it falls to the trust boundary above. **It reads nothing off
its models root**: step 2's open beneath the root and step 3's header bound keep the
root read the ruling grants to the directory models are laid in, whichever account
writes beneath it. The instruments are owed with the code act, each
perturbation-verified by removing its check: a fixture artifact under a declared
`file-type` it does not carry, under a `sha256` one byte off, under one digest where it
is split, and under a list where it is one file, each refusing `ModelMismatch`. A split
GGUF whose later shard has no `general.file_type` answers `ModelChecked`. A relative
path or one off both roots, an absolute link, a link inside the artifact whose target
lies off the root, a filesystem mounted beneath the root, a file the agent's uid owns or
can write, a device node, a named pipe, a directory link back to its ancestor, a file
with a second hard link, a sidecar added after the walk listed its directory, a
directory whose top level holds two containers that are not one split, and a safetensors
header past the bound each refuse `ModelUnread`. A split safetensors artifact named by
its first shard with an `F16` tensor in a later shard refuses `ModelMismatch`, and a
GGUF cache snapshot under the root whose files are relative links into a blob store
under the root, its names carrying the split pattern and its targets none, answers
`ModelChecked`, with renames running beside the walk. A running agent refuses
`AgentRunning`, and a fixture that matches answers `ModelChecked`. The operator's sudo
rule that `deploy/create-agent.sh` writes owes the `check-model` line, and the
observer's rule does not take it.

**Gate-con's enrollment.** On the operator's rulings of 2026-11-25, "Pairing is admincon
only" and gate-con "is not started, enrolled or tested at pairing. It is created at loop
install, with its config.", two root lines enroll the box's gate-con for the agent. The
console asks them through the service after a loop lands
(`weaver-admin-operator-contract` section 8.11).
- **They run gate-con's own commands**, `gate-con request` and `gate-con adopt`
  (`weaver-connectors-PRD` section 2), and this crate makes no key of its own (the
  planning seat's decision of 2026-11-30).
- **They read three keys of the agent's root** (section 9): `gate-con-binary`,
  `gate-con-config` and `gate-con-key`. The first is the command's binary, judged as the
  organ binaries are, root-owned and written by root alone, every folder above it
  root-owned and written by no group and no other (section 9's walk, as the shell
  binary's), so a swap between the judgment and the exec needs root. The other two are the paths
  of gate-con's config, which gate-con's unit for the agent reads, and of its key. The
  deploy scripts lay both in one part folder of the agent's own folder beside the admin
  base, `/etc/weaver/<name>/gate/`, beside the loop folder, as `gate-con.toml` and
  `gate-con.key`: the operator's rulings of 2026-11-25 and 2026-11-26 place gate-con's
  config there, root-owned, read per part. The binary they name is the stack record's
  `gate-con-binary`, the gate-con of `crates/weaver-connectors`, which the stack scripts
  build from the stack's own commit, carry in a set, lay with admin-con in
  `/opt/weaver-web/bin` and record by digest and path in the install tuple
  (`deploy/connectors.sh`, on the operator's approval of 2026-12-29). No option names
  another copy. They write the three keys and lay the part only where the stack record
  names it. **The binary is resolved once**: the
  resolved file and every folder above it are what is judged, and the resolved path is
  what both commands run, so a link in a folder of the key's spelling cannot be turned
  between the judgment and the exec; `create-agent.sh` refuses a record whose path
  resolves elsewhere, is outside printable ASCII or ends in a space, which a trimming
  reader would read as another. A
  root holding none of the three refuses either line `ConfigInvalid` naming
  `gate-con-binary`, and one holding some refuses naming the first missing. Each names
  an absolute path to a file, spelled one way: no trailing `/` and no `.` or `..`
  component, since the names below are compared as spelled. Root removes or writes the
  key, the kept request and its temporary file `.<request>.partial`, the config, its
  temporary file `.<config>.partial` and the run folder `.gate-adopt` beside it
  (`gate-adopt` step 3). No two of those coincide, none but the run folder itself stands
  inside the run folder, which an adopt removes whole, and neither the config nor the key
  is itself named `.gate-adopt`. Otherwise the line refuses `ConfigInvalid` naming one of
  the keys whose names meet. A binary that is one of those names, or stands inside the
  run folder, refuses naming `gate-con-binary`.
- **Gate-con's account is resolved by name**, `weaver-gatecon`, with the group of its
  name as its primary and the groups it holds, and so is weaver-admin's, `weaver-admin`,
  the part's one reader. An account or a group that does not resolve, or gate-con's
  account whose primary group is not its own, refuses `BoundaryUnverified`: a box the
  deploy scripts did not lay.
- **The folder each path stands in is the install's**, laid by the deploy scripts:
  a directory, root's, of a group gate-con's account holds, written by no group and open
  to no other (its mode `& 0o027` is 0), and every folder above it root's and written by
  no group or other (section 9's walk): gate-con's own rule for the folders it reads its
  config and key from, so the root program never lays a config gate-con then refuses to
  start on, and gate-con's account reaches both by its group. **Its access list holds no
  named entry but weaver-admin's one, `r-x`** (the operator's ruling of 2026-11-26, 77
  (e): each part has its one reader as its group, nothing for others, and weaver-admin
  reads it through one access entry of its own), beside the owner's, the owning group's,
  the mask's and others' entries the mode shows; another uid's entry, weaver-admin's at
  another permission or twice, or a named group's is refused, as is a list that does not
  read or parse, and a folder on a filesystem that keeps no access list, where the
  config's entry could not be laid once `gate-con adopt` had run. **No default access list stands on it or on any folder above it**, so
  nothing laid there inherits an entry the install did not lay. Gate-con judges the folder
  by its mode and group alone, admits a named read-only entry on its config and refuses
  any named entry on its key (Weaver Web's `src/link/client.rs`), so what this line lays
  is what gate-con starts on.
  Where one does not stand or is out of that shape, either line refuses
  `BoundaryUnverified` naming it. Neither line makes it.
- **Both take the invocation lock** before they read the keys, `gate-adopt` after its
  input is judged, and touch no running agent, which never reads what they lay.
- **Neither changes the gate group.** Gate-con's account holds the agent's gate group
  from the agent's creation, since the inventory refuses a declaration whose
  `allowed-uids` name a uid outside it (section 6), and the access rule names gate-con's
  uid from the creation on. Before an adopt gate-con holds the door and no config, so its
  unit does not start. **Neither starts a unit**: gate-con's units are the stack's install's,
  a `.path` unit watching the config with `PathExists=` starting gate-con's service when
  the config appears (the planning seat's decision of 2026-11-30, its activation named
  2026-12-01).
- **Each command runs with an empty environment and no input**, its standard output read
  at most one byte past 16 KiB, its standard error kept to 16 KiB, and its end waited at
  most 30 seconds, after which it is killed and the line refuses `GateRefused`
  `command`. The clock is read before an end is taken, so an end first seen at or past
  the 30 seconds refuses `command` as well. Gate-con's own words reach the refusal
  escaped, as section 2's object carries every text it did not write.

**`gate-request` makes gate-con's key and its certificate request.** It reads nothing on
standard input. In order:

1. **An enrolled agent is refused.** Where `gate-con-config` stands, it refuses
   `GateEnrolled`, and nothing is touched. A second enrollment is not opened.
2. **A request no adopt took is removed.** Where the key, or the kept request beside it
   at `<gate-con-key>.request`, stands with no config, each is removed, so the new
   request replaces it.
3. **The command runs as root, and gains no privilege by an exec** (`no_new_privs`):
   `gate-con request --key-file <gate-con-key> --group root`. It must be root
   today, for one reason: the key is root's file in a folder that root alone writes, and
   gate-con's account, which reads it by its group, must not be able to replace it.
   gate-con's command makes the key into a new file of root's group at mode 0640, before
   the first key byte is written, and prints one `request` line. **Admin then gives the key
   to gate-con's group**, so the program that also opens the network needs no right to
   change a file's owner. A key that cannot be given refuses as below. Any other end
   refuses `GateRefused` `request`, naming its exit and its reason, and a key it left is
   removed.
4. **The request is kept beside the key**, at `<gate-con-key>.request`, the line as
   printed: `root:weaver-gatecon 0640`, written to a temporary file made with `O_EXCL`,
   synced and renamed over its name, and the key's folder synced, carrying no access
   entry, as the key gate-con writes carries none: a key is read by its connector's group
   alone (77 (c)), and the folder's lack of a default list leaves both bare. It holds no secret, and
   `gate-adopt` hands it to gate-con's check. A line that cannot be kept refuses
   `GateRefused` `request`, and the key is removed with it.
5. **The answer is `GateRequest`**, naming `request`, the PEM the line carried. Its
   `admin.log` line names the outcome alone.

**`gate-adopt` adopts the console's answer into gate-con's config.** Its standard input
is the operator contract's frame (section 8.11): one line of at most 4096 bytes with its
newline, exactly `{"length":N,"sha256":"<hex>"}` and no other member, `N` an integer from
1 to 65536 and `<hex>` 64 lowercase hex characters. Then exactly `N` bytes, and the end
of input. It reads as `install-loop` reads, at most one byte past the line's bound and one
past the count, and waits for the whole at most 30 seconds from its start. In order:

1. **The input is judged.** Each of the following refuses `GateRefused` naming its
   cause, and nothing is written:
   - `frame`: a line out of its shape, bytes short of `length` or past it, or an input
     not ended within the 30 seconds;
   - `digest`: a digest that differs;
   - `encoding`: bytes that are not UTF-8, that hold a NUL, or that are not one JSON
     object.

   Its members are not judged here. Gate-con's check reads them (the planning seat's
   decision of 2026-12-01).
2. **The enrollment's state is read.** Where `gate-con-config` stands, it refuses
   `GateEnrolled`. Where the key or the kept request does not stand, it refuses
   `GateNotRequested`, so the console asks `gate-request` first.
3. **The command runs as gate-con's account**, never as root, since it reads what the
   network sent:
   - Root makes a private folder for the run, `.gate-adopt` in `gate-con-config`'s
     folder, a stale one removed first, mode 0700 set through its descriptor, so no umask
     the operator runs under narrows it. A stale one that cannot be removed
     refuses `GateRefused` `adopt` naming it, and nothing runs. It writes into it the kept request
     and the answer's bytes, each new, root's, mode 0644, and only then hands the folder
     to `weaver-gatecon`. A folder that cannot be made, written or handed over refuses
     `GateRefused` `adopt`, and nothing runs.
   - It runs `gate-con adopt --request <request> --answer <answer> --key-file
     <gate-con-key> --out <folder>/config` as `weaver-gatecon`, its groups that
     account's own, under no-new-privileges. A process that is neither root nor already
     the account does not run it, and refuses `GateRefused` `adopt`.
   - `adopted` at exit 0 goes on. `refused` at exit 4 refuses `GateRefused` `answer`,
     naming gate-con's reason (`key_mismatch`, `not_signed`, or a clock's reason). Any
     other end refuses `GateRefused` `adopt`, naming its exit and its reason.
   - The folder is removed at the line's end, whatever the outcome.
4. **The config written is judged**: a regular file of one link, owned by
   `weaver-gatecon`, of 1 byte to 64 KiB and UTF-8. With the line step 5 appends, it
   parses as TOML to a document whose top-level `gate_socket` is that line's string,
   checked before step 5 lays it, so a config gate-con cannot read is refused before the
   commit: a `gate_socket` it already names, under any spelling, a table left open at its
   end, a string left unclosed, or a last line with no newline that the appended line
   joins into something that does not parse or hides it. One out of that shape refuses
   `GateRefused` `config`.
5. **The config is laid.** Its bytes, then the line `gate_socket = "<the gate's
   socket>"`, the string written by the `toml` crate's writer, so every character TOML
   wants escaped is, the path section 6 lays as `gate.sock` in the agent's gate door, go to a
   temporary file made with `O_EXCL` in `gate-con-config`'s folder:
   - set to `root:weaver-gatecon 0640` through its descriptor and given weaver-admin's one
     access entry, `r--`, the mask `r--` with it, so the mode still reads 0640 (77 (e):
     the entry is laid by the program that writes the file), written and synced;
   - renamed over `gate-con-config`, and the folder synced.

   So gate-con, reading its config as root's through its own group, finds no config or
   the whole one. A failure before the rename lands refuses `GateRefused` `laying`, and
   the temporary file is removed. A gate socket's path that is not UTF-8 refuses
   `GateRefused` `laying` before the temporary file is made, since its line would name
   another file. **Once the rename has landed the adopt is committed**:
   the config stands, so a refusal would leave the console a state in which every later
   ask answers `GateEnrolled` and nothing it can ask corrects. A failure of the folder's
   sync after it is therefore no refusal: it goes on to step 6, the answer is still
   `GateAdopted`, and its `admin.log` line names the unsynced folder. Where that line is
   lost (the territory unjudged, `admin.log` not opening or not taking the line), each
   such failure goes to standard error, standard output and the answer unchanged, so the
   word that a committed config is not yet durable is never lost with the line. **The config is
   durable only once the folder's sync succeeds.** After a failed sync a power loss can
   undo the rename, so the box can come back with no config and, step 6 having run, no
   kept request, while the console holds `GateAdopted`. The recovery is a fresh
   enrollment: a `gate-request` on a box with no config passes step 1, removes the key
   step 2 finds, and makes a new key and request. `local_address` is not appended:
   gate-con dials by the machine's routes until a later ruling places it (the planning
   seat's decision of 2026-12-01).
6. **The kept request is removed**, and the answer is `GateAdopted`, naming `agent` and
   `agent_id` from gate-con's `adopted` line and the `sha256` of the config laid. Its
   `admin.log` line names that digest (section 8). A removal that fails is named in the
   same line and is no refusal either: the request holds no secret, a later
   `gate-request` finds the config and answers `GateEnrolled` before step 2 would remove
   it, and the take-down removes it with the key.

A refusal before step 5's rename leaves no config and the key and the kept request
standing, so the console may ask `gate-adopt` again with a corrected answer, or
`gate-request` for a new key.

```graph
node: admin-identity-from-validated-name
kind: assertion
tag: review

edge: asserts
from: weaver-admin
to: admin-identity-from-validated-name
```

### 4.1 The install in a series

**`install-state` takes an install too large for one frame as a series of frames, into
the one `Seeding` run it stands**, on the operator's approval of 2026-12-24 that the
state install is widened so a whole library's documents table fits. The loop of such an
agent looks its library's documentation up in state, in a declared table whose index
is a sibling act's. Section 4's prompt form and state form stay as they are, one frame
each. **A series is a state-form install in everything after its input**: wherever a
document says what a state-form install's run, enter, entries, save point or record
does, a series' does the same, and this section states only what differs.

**Three documents state it, each its own part.** `weaver-admin-operator-contract`
section 8.20 states the wire between the connector and the service, the entries'
digest to the byte, and every refusal as the sender reads it. Its section 8.8 states
the connection's states. This section states what the root program reads and judges,
the bounds that are the machine's, the one write at which the install takes effect,
and what an install of this size asks of the trace, the memory and the disk.

**The shape is a series into one run, never one larger frame.** Each row is a bound
that stands today, read against a library of 40 MB:

| The bound | One frame of 40 MB | A series |
| --- | --- | --- |
| A connector's line is at most 4096 bytes (operator contract section 8.7) | holds: the line names a length and a digest | holds: the ask names counts and one digest, 215 bytes at its longest before its newline |
| The root line takes no caller-chosen argument, and its input is its standard input through sudo (section 2) | holds at any size | holds: the same line and the same standard input, so no new root line and no new grant |
| The service holds a frame whole before it reads the grant, on each of an agent's eight control connections (operator contract section 8.8, K10) | 40 MB held on each, before a grant is read | the grant is read before a byte of state is sent, and the service holds one frame of at most 262144 bytes |
| A frame's bytes arrive within 10 seconds, and the root program reads its input within 30 (operator contract section 8.7, section 4) | both bounds are sized for 262144 bytes and would be set again | each frame keeps both |
| The root program parses its frame as one object (section 4, step 1) | one object of 40 MB parsed as root, held as bytes and as parsed values at once | each parse is of at most 262144 bytes of a caller's input |
| A frame carries one digest | a lost byte is known only after all 40 MB | each frame carries its own |
| A written value is at most 61440 bytes, so that it crosses the tee's socket whole (`weaver-coordinator-loop-contract` section 2.2) | does not grow: 40 MB is at least 652 entries | the same |
| The answer names every entry, inside 64 KiB (section 4, why 32) | gives way | gives way: the answer names the entries' digest and count |

So one larger frame would hold the install in the service before a grant is read and
have root parse one object of the install's size, and would still change the count of
entries and the answer, which no shape keeps. The series changes those two alone.

**Its standard input is the series form.** The first line is exactly
`{"form":"series","frames":F,"bytes":B,"entries":{"count":N,"sha256":"<hex>"}}`, at
most 4096 bytes with its newline: `F` the number of frames, an integer from 1 to 256,
`B` the sum of the frames' lengths, an integer from 1 to 67108864, `N` the number of
entries, an integer from 0 to 8192, and `sha256` the entries' digest, 64 lowercase hex
digits. Then `F` frames follow, each a line that is exactly
`{"length":L,"sha256":"<hex>","frame":n}`, `L` an integer from 1 to 262144 and `n` the
frame's number from 1, and then exactly `L` bytes. The end of input follows the last
frame's last byte. The service writes these bytes for the operator contract's
`install_series`, and an operator at a root shell writes the same bytes.

- **Frame 1's bytes are the state form's object** (section 4): `prompt` then `entries`.
- **Every later frame's bytes are one object of exactly one member, `entries`**, an
  array of at least one entry.
- **The series' entries are the frames' entries in the frames' order**, and their
  canonical form and its digest are section 4's, over all of them.

**The root program reads the series to the end of its input before it answers, but for
one judgment, the bound in force** (judgment 2 below). It judges as it reads, keeps the
first refusal it meets, and from there reads the rest and judges none of it, so a
refusal of a frame's content always follows the input's end. **The bound is known at the
first line, and is answered there**, on the review of 2026-12-24: the root program
answers, reads no frame and ends, so nobody sends a whole library to learn that the
agent does not take it. The service meets the ended root program as the operator
contract's section 8.8 states (K12, K13): it sends the refusal and closes the
connection. Where it had written the last frame already, the refusal is the run's final
line and the connection stands (K5). **It waits at most 30 seconds for the first line,
60 seconds for each frame after what came before it, and 180 seconds from its start for
the end of input**, and past any of them refuses `PromptRefused` naming `frame`. Each is longer than the service
lets a sender take, so a sender inside the operator contract's bounds never meets one
(its section 8.20): between two frames the service waits 10 seconds to send `fed`, 10
for the next line and 10 for its bytes, and the root program waits those 30 and as much
again. The 180 seconds are the 120 the service gives a series, the 30 it gives the root
program to take the last frame, and 30 more for the start.

**The judgments, in order**, each before any lock is taken, and each refusing
`PromptRefused` naming its cause but where another refusal is named:

1. **The first line**: `frame` where it is over 4096 bytes, is not the form above, or
   holds a number out of its range.
2. **The bound in force**: the agent's root is read for `install-bound-bytes` (section
   9), and a series whose `bytes` pass the bound refuses `bound`, the refusal naming
   the bound in force as `bound`. A key that does not read or is out of its rules
   refuses `ConfigInvalid` naming `install-bound-bytes`. Both are answered at once,
   before a frame is read. A root that is refused, or another value of it that does not
   read, fails the invocation before any verb (section 9), so it too is answered with no
   frame read.
3. **Each frame as it arrives**: `frame` where its line is not the form above, where
   `n` is not the next number, where `L` passes what the series' `bytes` leave, or
   where the input ends inside it. `digest` where its bytes do not digest to its line.
   `encoding` where they are not UTF-8 or hold a NUL. Then its object is judged as the
   state form's is (section 4, step 1), the prompt in frame 1 and the entries in every
   frame, each frame holding at most 32 entries, and `frame` where a later frame's
   object is not exactly `entries`, an array of at least one.
4. **The series whole, at the end of input**: `frame` where the frames read are not
   `F`, where their lengths do not sum to `B`, or where bytes follow the last frame.
   `entries` where one key is named twice in the series. `digest` where the entries
   are not `N`, or their canonical form does not digest to the first line's `sha256`.
5. **The agent**, as section 4's step 2 judges it for the state form, with the tables'
   rows and their parts judged over the series' entries as one list: part N stands
   only where part N - 1 stands earlier in the series, in any frame. **An entry whose
   key names one of the nine tables of `state-management-spec-15` section 8, or
   `queries`, or a part
   of one, stands in frame 1**, and one in a later frame refuses `entries`: the nine
   are then laid by one frame of at most 262144 bytes whatever the series holds, which
   is what a serving load's read of them is bounded by (`weaver-state-Spec` section
   4, the `tables` ask). The enter is rendered at its widest with the `entries`
   member's count at 8192. **The agent's name and the declaration's `session`, as JSON
   spells it, are at most 640 bytes together**, or the series refuses `ConfigInvalid`
   naming `session`: every line of the run carries both, and the operator contract's
   section 8.20 counts them so. No other verb and no one-frame form judges it.

**From there the run is section 4's**, steps 3 to 7, with these differences alone:

- **The entries cross to the coordinator loop in their sealed memfd** as a state form's
  do, holding the canonical form of all of them, at most 67108864 bytes, since the
  canonical form of a series is never longer than its frames
  (`weaver-admin-coordinator-contract` section 3).
- **The answer is `StateInstalled`**, naming the prompt's `sha256` and `bytes`, the
  `save_point` published, `save_point_sha256`, and `entries`, the digest and the count
  the coordinator loop reported at the leave (`weaver-types-Spec` section 4.2). It names
  no entry one by one. A save point whose reported digest or count is not the first
  line's is no install, as step 7 has it. **`save_point_sha256` is the published file's
  sha256**, over the whole file, its stamp line, its check line and the engine's image.
  The root program computes it from the published copy as it reads that copy back,
  before the manifest's line is written (section 6), and the line holds it. So it is the
  `sha256` that `list-save-points` answers for that save point, the 64 hex digits in the
  published name, and the digest the next load's `lineage` names as its `save_point`.
- **The `admin.log` line** names what a state form's names and the series' `frames`
  and `bytes`. The manifest line's `entries` is unchanged in form.
- **The act record's `stdin` input** (`weaver-trace-Spec` section 3, `admin.act`) names
  the sha256 of the frames' bytes in their order, joined with nothing between, and
  `bytes`, their sum. It is named only where every frame was read and digested to
  its line and the frames were `F` and summed to `B`. The record of a series cut or
  refused before that names no `stdin`.

**The install's states**, from the ask to the answer. The connection's own states are
the operator contract's (section 8.8), and the coordinator loop's writes are
`weaver-coordinator-Spec` section 6.1's:

| State | What stands | On disk |
| --- | --- | --- |
| N0 | no install. The manifest's latest line names the state that stood before | the old state |
| N1 | the grant read, the run admitted by the service, the root program started, its first line written | nothing of the install |
| N2 | frames arriving. The root program holds the entries it has judged, and the service one frame | nothing of the install |
| N3 | the input ended. The series and the agent are being judged, with no lock held | nothing of the install |
| N4 | the locks held, the marker `Open`, the `Seeding` run standing, its entries being written and read back one by one | the prompt's copy in `prompts/`, which no load reads until a save point names it |
| N5 | every entry read back, and the enter answered | as N4 |
| N6 | the leave's save point taken | as N4, and the finished file in the member's room |
| N7 | the save point published: its copy read back, then the manifest's line appended (section 6) | the new state, the latest |
| N8 | answered `StateInstalled` | the new state |

| State | Event | Next | What a load seats after it |
| --- | --- | --- | --- |
| N0 | an `install_series` granted and admitted, or the line run at a root shell | N1 | |
| N0 | an `install_series` granted under `hold`, the room in the agent's buffer short of what the series needs (the trace, item 3 below) | N0, `buffer_short`, no run started | the old state |
| N1, N2 | a frame written to the root program | N2, or N3 after the last and the end of input | |
| N1, N2 | the caller goes away before the last frame is written: the connection closes, the service cuts a frame out of its order or late, or the service stops | N0. The input ends, and the root program answers the first refusal it had met, `frame` where it had met none | the old state |
| N2 | the connection closes after the last frame is written and the input ended | N3. Nothing was cut, and the run goes on with no caller (section 2) | |
| N1 | the bound refuses, its key does not read, or the agent's root is refused or does not read | N0 at once, no frame read | the old state |
| N1, N2, N3 | another judgment refuses: a frame, a digest, an entry, the agent | N0, once the input has ended | the old state |
| N1, N2, N3 | the root program is killed, or the machine loses power | N0 | the old state: nothing was written |
| N3 | every judgment passes | N4 | |
| N3 | the agent is loaded, or another command holds it | N0, `AgentRunning` or `InvocationInFlight` | the old state |
| N4 | the service refuses the run's intake, `buffer_short` or any word that refuses a load's (section 5), before the marker is written and before a worker is forked | N0, `DescriptorsUnusable`, the agent down as it was | the old state, or the state of an earlier run whose save point this attempt recovered from the room before it opened the intake, as any load does |
| N4 | every entry reads back | N5 | |
| N4 | an entry does not read back, a part's row is refused by its table, the recorder refuses a write, or the enter passes its bound | N0, the run rolled back and its refusal answered (section 3) | the old state: the member answers no `snapshot` after a refused part (`weaver-state-Spec` section 4) |
| N4, N5 | the run dies, the service stops, which ends the run's sink, or the machine loses power | N0, the marker left `Open` | the old state, the load recording `NoCleanUnload` |
| N5 | the save point is taken | N6 | |
| N5 | the leave is refused `SavePointNotTaken` naming a leg | N5, the run standing in S9 (section 3.0) with every entry in it, and the refusal says that the run stands | the state an `unload` or a `force-unload` leaves: the new state where it takes and publishes the save point, and the old where it cannot |
| N5 | the leave is refused another way before a save point is finished | N0, the leave's refusal | the old state |
| N6 | the copy is read back and the manifest's line appended | N7 | |
| N6 | the leave is refused after the save point, the publication is deferred or refused, the root program is killed, or the machine loses power | N0 with the file in the room | the new state, once a `load`, an `unload` or an `install-state` publishes the file as recovered (section 6). The old state where no finished file stands in the room |
| N7 | the answer is written | N8 | the new state |
| N7 | the conclusion refuses after the publication (section 6) | N0, a refusal that says the save point is published | the new state |
| N7 | the root program is killed before it answers | N8 with no answer, a `fault` to its caller | the new state |

**Invariants.**

- **W1. Whole new or whole old.** A load seats a published save point. A series' run
  takes its save point only after the enter is answered, the enter is answered only
  after every entry of the series has read back, and after a refused part the member
  takes none. So no save point, published by the run or recovered after it, holds
  some of a series' entries and not the rest.
- **W2. One write decides.** The install takes effect at the append of the manifest's
  line that names its save point, by the run in N6 or by the recovery of a file the
  run left. Before that line a load seats the old state, and after it the new.
- **W3. Nothing of a series' content is kept where it did not reach N4.** The service
  holds one frame, and the root program holds the entries in memory. Before N4 it
  takes neither the invocation lock nor the run lock, lays no copy of the prompt and
  stands no run. A refused or cut series leaves what every refused act leaves, its
  `admin.log` line and its queued act record (section 8), and nothing to remove or
  resume.
- **W4. An install is never resumed.** Every attempt starts at frame 1 and stands a
  run of its own.
- **W5. The answer's digest is the run's.** `StateInstalled`'s `entries` is what the
  coordinator loop reported after it judged the memfd and wrote every entry, and admin
  answers it only where it equals the first line's.

**The bounds.** A fixed bound is this Spec's constant. The operator contract's section
8.20 states the same numbers for the sender, with the refusal each draws on the wire:

| What | Number | Whose | Why | Refusal |
| --- | --- | --- | --- | --- |
| A frame's bytes | 1 to 262144 | fixed | section 4's state form, kept: the service holds a frame whole | `PromptRefused` `frame` |
| Entries in one frame | at most 32 | fixed | a frame of a series is judged as the state form's | `PromptRefused` `entries` |
| An entry's spelling, a table's part among them | at most 61440 bytes, so a row's at most 61438 | fixed | the tee's socket (`weaver-coordinator-loop-contract` section 2.2) | `PromptRefused` `entries` |
| Frames in a series | 1 to 256 | fixed | with the frame's bound it is the series' top in bytes | `PromptRefused` `frame` |
| Bytes in a series, the frames' lengths summed | 1 to 67108864 | fixed | 256 frames of 262144. It keeps the worker's lines of one install inside the feed's largest buffer, and the member's holding of it and one save point far inside the save point's 1 GiB | `PromptRefused` `frame` |
| Bytes of an install in force for an agent | `install-bound-bytes`, 262144 to 67108864, and 67108864, the fixed top, where the root names none, on the operator's ruling of 2026-12-25 | the machine's operator's, for each agent, who can only lower it (section 9) | what a loaded agent holds in memory and every save point holds on disk is the machine's to spend (below). **An install past 56623104 bytes, 54 MiB, may need a larger trace buffer than the default** (below) | `PromptRefused` `bound`, naming the bound |
| Entries in a series | 0 to 8192 | fixed | 256 frames of 32 | `PromptRefused` `frame` |
| Parts of one table | 2 to 8192 | fixed | the series' entries bound them, and no other number does | `PromptRefused` `entries` |
| The nine tables' entries | in frame 1 | fixed | the `tables` ask's bound (judgment 5) | `PromptRefused` `entries` |
| The first line | 30 seconds from the root program's start | fixed | section 4's bound on a frame, kept | `PromptRefused` `frame` |
| Each frame after what came before it | 60 seconds | fixed | twice the 30 seconds the service lets a sender take between two frames | `PromptRefused` `frame` |
| The end of input | 180 seconds from the root program's start | fixed | the service's 120 seconds for a series, its 30 to feed the last frame, and 30 more | `PromptRefused` `frame` |
| The enter, with every entry's write and read | the load's bound, 900 seconds or the root's `load-bound-seconds` (section 2) | the machine's operator's | unchanged: at most 8192 writes and reads to a member in memory. The code act measures the widest series against it | the load's refusal |
| The leave | 150 seconds, and 120 for the save point's answer (`weaver-coordinator-Spec` section 6.1) | fixed | unchanged. The code act measures the largest store against it | the leave's refusal |
| The save point | at most 1 GiB (section 6) | fixed | unchanged | the leave's refusal |
| Free space to publish | the save point's size and 64 MiB (section 6) | fixed | unchanged | the publication deferred |

**The key `install-bound-bytes` only lowers.** Its default is the fixed top, on the
operator's ruling of 2026-12-25, so no value of it admits an install that an agent
without it refuses. A machine's operator writes it for an agent whose installs should
stay smaller: where the machine's memory or disk does not hold the figures below, or, at
56623104, so that every install the agent admits fits an empty trace buffer of the
default size (next). A series past a lowered bound refuses `bound`. One past 67108864
bytes refuses `frame` for its first line, whatever the key holds (judgment 1), so
`bound` is met only where the key was lowered.

**A large install may need a larger trace buffer, and the default bound admits one.**
Under `hold`, the default setting, an install needs its bytes and up to 10 MiB more of
the agent's buffer (operator contract section 8.20, `needs`), and the buffer is 64 MiB
where nobody has set it. So an install of at most 56623104 bytes, 54 MiB, always fits an
empty default buffer. A larger one may not, by its count of entries, and **an install at
the fixed top never does: it needs up to 77594624 bytes, 74 MiB**. On a machine with
every setting at its default, an install the buffer has no room for is refused
`buffer_short` before it starts, with nothing written, and the refusal names the four
numbers. **The way through is the machine's operator's**, who raises the service's
`--trace-buffer` (section 1) to what the install needs, at most 77594624, and what the
agent's untaken lines may hold beside it. 134217728, 128 MiB, holds any install with 54
MiB to spare. It is set in a drop-in of the service's unit,
`weaver-admin.service.d/trace-buffer.conf` beside the unit's own file, which the scripts
that lay the stack write anew:

```ini
[Service]
ExecStart=
ExecStart=<prefix>/bin/weaver-admin-service --trace-buffer 134217728
```

Then `systemctl daemon-reload` and a restart of the service, **with no agent loaded and
every agent's lines taken by Weaver Web**: a restart ends every run, and the service
holds untaken lines in RAM alone, so those of every agent that Weaver Web has not taken
within the 30 seconds a stop waits are lost (section 5, its stop). Weaver Web, where it
set the agent a `buffer`, raises that too. The ceiling is each agent's, so the memory it
may take is the ceiling for every agent whose lines are untaken.

**The corpus measured** is a documentation table built from a Python tree: one row for
each of 85,475 documented names of 169 packages, and a second table of one row a
package. Its rows hold 33,815,745 bytes of text, of which the names, aliases and
bodies a search reads are 29,160,727. Cut by the packing of the operator contract's
section 8.20 it is **41,941,988 bytes in 173 frames and 690 entries**, a quarter more
than its text, for JSON's escapes and the rows' members. Every figure below that says
"measured" is this corpus's.

**The corpus fits every bound at its default**, the agent's root naming none and the
trace buffer 64 MiB: it is 62 percent of the top in bytes, 68 percent in frames and 8
percent in entries, and with a tenth more rows it is 46,174,282 bytes in 190 frames and
759 entries. **The frames bind before the bytes**: four parts near 61440 bytes fill a
frame, so 256 frames hold about 62 MB of such a table and not 67, about 50 MB of text at
the corpus's ratio. A library past that is not installed by this section.

**How long it takes.** Measured in a release build of the member's store and of this
crate's judgment, driven by an instrument and not by a whole run, on a machine of 16
cores that other builds kept busy, the table carrying the sibling act's index. Each
figure is the slower of two runs. The column "Starved" is a run held to one processor
that nine busy programs of its own priority shared:

| Step | Measured | Starved | Its bound |
| --- | --- | --- | --- |
| Judging the rows, before any lock and again under the run lock (section 4, step 2) | 3.7 s each time | not measured | none that refuses. The code act's test holds a million rows to 60 s |
| The 690 writes with their index, and their reads | 2.9 s | 31.2 s | the load's, 900 s |
| The longest single write, then the longest read | 56 ms, 4 ms | 350 ms, 91 ms | 2 s for the read's answer |
| The save point rendered, written and synced | 1.2 s | 6.2 s | 120 s |
| At each later load, the save point checked, judged and adopted, its index built anew | 1.8 s | 12.6 s | 120 s |

So an install of the corpus is about 12 seconds of work once its frames are in, and a
load of it adds about 1.8 seconds in the member, beside the model's. The frames'
crossing, the publication's copy and the trace's path are not in these figures, and
the code act measures the whole run.

**Memory is planned, not enforced by this crate.** No bound of this Spec refuses an
install for the memory it will take. The figures are planning figures except where one
says "measured", for an install of `B` bytes of which nearly all is one table's rows,
and the code act measures them. **They are the corpus's shape, about 490 bytes a row.**
A row costs its holders something whatever it holds, so a table of very short rows
costs more for each byte, and by how much is not known until the code act measures the
most rows the bytes can hold (below):

| Who holds it | When | About |
| --- | --- | --- |
| The service | while frames cross | one frame, at most 262144 bytes |
| The root program | from the first frame to its end | `B` in the sealed memfd it hands on, and about five times `B` as the judgment stands before the code act: 205 MiB at its peak measured, for the entries, their canonical form and every table's rows parsed. The code act owes a judgment that parses and drops a documentation table's rows part by part (below), which leaves the entries and their canonical form, about twice `B`, beside the memfd |
| The worker | from the enter to its end | `B` as the memfd's bytes read whole, and the entries parsed from them |
| The recorder's queue | while the service reads slower than the coordinator loop writes | at most 1023 lines of at most about 63 KB, so at most about `B` |
| The service's buffer for the agent | until Weaver Web takes the lines | about `B`, inside the buffer's size (operator contract section 8.5.2) |
| The state member | while the run stands, and while the agent is loaded | about three times `B`, 125 MiB measured: each part as written, in its write's `field` row, 42.5 MB, the same rows in their table (`weaver-state-Spec` section 4), 41.0 MB, and the table's index, 16.9 MB |
| The state member, at its peak | as it renders a save point, and as it adopts one at a load | about eight times `B`, 321 MiB measured at a load: the image, its scratch copy and the store at once |
| The root program, publishing | at the leave | the save point's image once (section 6), about 2.4 times `B` |

**The member alone, while the agent is loaded**, plans for about 130 MB for the corpus
and about 200 MB at the top, beside the model, and at a load's peak for about 340 MB and
540 MB. **The install needs more, since its holders stand together.** At the save point
the root program holds about six times `B`, the worker twice, the service's buffer once
and the member eight times: about seventeen times `B` in all, 700 MB for the corpus and
1.1 GB at the top, **which the default bound admits**: a machine that cannot spend it
has the key lowered. The agent is down while an install runs, so no model stands beside
it.

**Disk is the save point's.** A save point is the member's whole store
(`weaver-state-Spec` section 3), so one that holds a library is about 2.4 times `B`:
102.2 MB measured, under a tenth of the save point's 1 GiB, and about 160 MB at the top.
The publication needs that and 64 MiB free, and the room's file and its published copy
stand together until the copy is read back. **Every later save point of the agent holds
the library again**, each clean unload publishing one, and this Spec removes no
published save point: what is kept is the machine's operator's. **The act that states a
retention rule is due before such an agent runs routinely**, on the operator's ruling of
2026-12-25: at 102.2 MB for each clean unload, ten unloads are a gigabyte.

**The trace carries every part whole, as an install always has.** The coordinator loop
authors one turnless `state.write` for each entry of the series, carrying its value, and
the tee carries it to the member (`weaver-trace-Spec` sections 3 and 11). This section
adds no kind and no payload member, and changes no statement that state is rebuildable
from the trace. An install of `B` bytes in `E` entries is `E` lines of at most about
63 KB each, about `B` in all with under 1 KiB of envelope for each line at ordinary
names: 690 lines and about 42 MB for the corpus. No line comes near the feed's bound
of 16,777,216 bytes on a line. **What a slow consumer does to it** follows from what
already stands:

1. **The recorder's queue** holds 1023 records before a submit waits
   (`weaver-trace-Spec` section 6). A series of more than 768 entries can cross the
   queue's high-water mark. The coordinator loop reads the queue once in a `Seeding`
   run, at the leave, and authors at most one pressure `fault` there, naming
   `RecorderCommitPressure`, which reports a deep queue and refuses and loses nothing
   (`weaver-coordinator-Spec` section 4). In a `Seeding` run it is no alarm. The corpus's
   690 stay under it.
2. **The tee** is not the trace's path out: each write is read back from the member
   before the next, which drains the tee's socket, at any size of series.
3. **The service's buffer for the agent** takes the lines until it is full. A `Seeding`
   run has no turn, so `hold` stops nothing in it, and the room that counts is the
   buffer's whole size above the lines not yet taken. **Under `hold` the service judges
   that room twice**, on the review of 2026-12-24: at the ask, before `started`, and at
   the run's intake, before an entry is written (section 5). Each compares the room with
   the operator contract's `needs` (its section 8.20, the one place the formula stands),
   and refuses `buffer_short`. The corpus needs 44,745,700 bytes, which an empty buffer
   of the default 64 MiB holds with 22.4 MB to spare. **An install at the fixed top is
   never taken under `hold` at the default ceiling**, not even by an empty buffer (the
   bounds, above).
4. **With the room judged at the intake, the buffer does not fill in the run.** The
   size is fixed at that step, a change of the setting waits for the run's `end`
   (operator contract section 8.5.4), one run of an agent stands at a time, and `needs`
   counts every line the run may write. So the service reads every line, and the leave's
   drain waits on that reading alone, never on Weaver Web.
5. **What is still left**, each a way an install can become the state, whole, after a
   refusal or with no answer, while the record lacks lines. Each needs a save point the
   run had taken, which the first `load`, `unload` or `install-state` after it publishes
   as recovered:
   - **A one-frame install**, `install-state`'s prompt form or state form or
     `install-tables`, whose room nothing judges: they stand as before the series. Past
     a full buffer the leave's drain waits for Weaver Web, and past its 150 seconds the
     queued records are forfeited and the leave is refused `DescriptorsUnusable`
     (operator contract section 8.5.5, an unload under `hold`). Such a run writes at
     most 256 KiB of entries beside its other lines, so it meets this only where the
     untaken lines nearly fill the buffer already.
   - **A stop after the save point**: the worker killed, the service stopped or dead, or
     the machine's power lost. The lines not yet taken, or not yet written, are lost, as
     for every run (operator contract section 8.5.5).
   - **A machine so starved that the service does not read the queue's last lines within
     the leave's 150 seconds**: the drain passes its deadline and forfeits them, with
     room to spare in the buffer.
6. **Under `mark_gap`** the room is not judged. The lines that do not fit are dropped
   and counted by a `gap`, and the install finishes and is answered `StateInstalled`:
   the record is short, and says so.

So the record holds an install's every part wherever Weaver Web takes lines while the
install runs, or the buffer has room for it, and under `hold` the service sees to the
second before a series writes an entry.

**A part never rides the trace as a digest and a length**, on the operator's ruling of
2026-12-25. That form would cut an install's lines on the feed from about `B` to under
1 KiB each, and would end the record's holding of an installed table's rows: state would
no longer be rebuildable from the trace, and a rebuild would need the frames from Weaver
Web, which keeps them under no contract. So every part is whole, and the buffer is sized
or the lines are taken.

**Every refresh of a library replaces all of the agent's state**, until an install of
one table alone exists, which this act does not add (the operator's ruling of
2026-12-25). No ask replaces one table and keeps the rest, but `install-tables` for the
nine. So a refresh sends the prompt and every entry again, and what a loop wrote since
the last install is gone from the next load, and stays on the trace (section 4).

**What a refusal says of a save point left behind.** This holds for `install-state` in
every form and for `install-tables`, which leave by one path. A refusal of the run, at
its enter or at its leave, says one of four things on standard error: the save point
stays in the room, it is published, the run stands, or this run published nothing.
Beside any of the four it names each save point of an earlier run that this attempt
published as recovered, since the next load then seats that one and not the state that
stood before. Where the run took its save point and did not publish it, the refusal says
so on standard error, naming the file and that it stays in the member's room, as section
4 has every `install-state` say, and the `admin.log` line names the file. The service
carries standard error as `stderr` (operator contract section 8.4), and the sender shows
by it that the install may take effect at the next load. **It is said in every such
case, a leave refused after the save point included.** The code that stands says it only
where the leave was answered, and of a leave refused or unanswered says that nothing new
is published. The code act finds the file by the run its stamp names, by section 6's
scan of the room, and says it there too.

**What does not change.** The prompt's own bounds. That `install-state` is answered
only in S0 and S0d (section 3.0), and replaces all of state. The `Seeding` binding: no
gate, no SPU, no loop, no turn, and the agent's containment as section 6 stands it.
Who may ask: the root line, its alias `seed`, and the grant an operator's rule holds.
The prompt form and the state form, each in its one frame, and `StateSeeded` for the
state form. The entries' canonical form and its digest. `install-tables`, which
carries the nine tables alone in one frame.

**What the code act owes**, each a behaviour with a test that fails when the property
is removed (`weaver-agent-PRD` section 11):

- A series cut after any frame lays no copy of the prompt, takes neither the
  invocation lock nor the run lock and stands no run, and leaves its `admin.log` line
  and its act record alone, watched by a perturbation that lays or locks before the
  end of input.
- A refusal met in frame 1 is answered after the last frame's last byte, and never
  before.
- A series past a lowered bound, and one whose bound's key does not read, is answered
  with no frame read, and the service sends that answer where a frame it was writing met
  the ended root program (`a_series_past_the_bound_is_answered_at_its_first_line`). The
  perturbation reads to the end of input first.
- Under `hold`, a series that needs one byte more than the room is refused
  `buffer_short` with no run drawn and no root program started, one that needs exactly
  the room is started, and lines held count against the room. The same series under
  `mark_gap` is started, and one at the fixed top, for an agent whose root names no
  `install-bound-bytes`, is refused at the default ceiling with no line held
  (`under_hold_a_series_past_the_buffers_room_is_refused_before_started`). The
  perturbations drop the judgment, and judge the size with no regard to the lines held.
- `needs` is one function, the operator contract's formula, at the ask and at the intake
  (`a_series_needs_the_same_room_at_the_ask_and_at_the_intake`), and a run with 256 act
  records of the most bytes a handing holds, the widest names and the widest entries
  writes no more than it (`the_widest_run_of_a_series_writes_no_more_than_it_needs`).
  The perturbations drop the 2097152, and the 1024.
- An intake that names a series past the room is refused `buffer_short` with no worker
  forked, no marker written and no save point taken, after a `buffer` lowered since the
  ask, after a change to `hold` since the ask, and for a series at a root shell
  (`a_series_intake_past_the_room_is_refused_before_an_entry_is_written`). The
  perturbation leaves `series` out of the opening. Every other run's opening line is
  version 11's, byte for byte (`a_plain_loads_intake_is_opened_as_before`).
- From the intake of a series' run to that run's `end`, a `trace_full` that changes
  `on_full` is refused `busy` and changes nothing, and one that lowers `buffer` is
  answered and leaves the run's size. One between `started` and the intake, and one
  beside a plain load, change the setting at once
  (`the_setting_waits_for_the_end_of_a_series`). The perturbation lets the change
  through.
- A series for an agent whose name and session pass 640 bytes refuses `ConfigInvalid`
  naming `session` before any lock, one of exactly 640 is taken, and a load of the first
  agent is not refused for it (`a_series_whose_names_pass_the_bound_is_refused`).
- A refused series whose run left a finished save point in the room names the file on
  standard error, the leave refused after the save point included
  (`a_refused_install_names_the_save_point_it_left`), each other refusal of the run says
  which of the four holds, and one whose attempt recovered an earlier run's save point
  names that one too. The test runs under `install-state` and `install-tables`.
- `StateInstalled`'s `save_point_sha256` is the sha256 of the published file's bytes and
  the `sha256` `list-save-points` answers for it
  (`state_installed_names_the_published_files_digest`).
- A series whose entries' digest or count is not the first line's refuses `digest`
  before any lock, and so does one frame whose bytes are not its line's.
- One of the nine tables in a later frame refuses `entries`.
- A series one byte past a lowered bound refuses `bound` naming it, with the key at its
  floor and at one byte below its top, and one of exactly the bound does not. With the
  key absent, and with it at its top, a series of 67108864 bytes passes the judgment,
  and one byte more refuses `frame`
  (`the_install_bound_only_lowers_and_is_the_top_where_none_is_set`). The perturbation
  reads an absent key as half the top.
- A run that dies between two entries seats the old state at the next load, and one
  that dies after its save point seats the new state whole.
- A table's keys are judged in time that grows with its rows and not with their square.
  The judgment that stands compares each key with every key before it: 3.7 seconds for
  the corpus's 85,475 rows, and by that measure about eight minutes for a million and
  about four hours for the most rows a series can hold, each twice. The test judges a
  table of a million rows inside 60 seconds, and the restored comparison fails it.
- The judgment holds the parsed rows of the nine tables and of the tables an append
  names, which its later checks read, and of no other table.
- A part over a table that carries a search index is found by a search after the run,
  and a refused part is not
  (`a_series_part_is_found_by_a_search_and_a_refused_part_is_not`): the refused part's
  words are found neither in the run's store nor after the next load, which answers from
  the state before the install. The perturbations land the rows with the insert trigger
  left out, and land them outside the part's transaction.
- The cost of replacing a library of about 83,000 rows with the triggers in place is
  measured in a whole run, over an agent whose latest save point already holds it,
  against the enter's bound, the leave's and the save point's.
- The widest series is measured in both its shapes, 8192 entries and 67108864 bytes, and
  the most rows those bytes can hold, against the load's bound, the leave's bounds and
  the memory figures above, on the machine's hardware. **The second is the worst case**:
  a table of one `text` key column named by one letter, its rows spelled `{"a":"wxyz"}`,
  about 5.2 million rows at 13 bytes each. The measurement states the rows and the
  bytes, the time of the judgment, the landing, the save point and the adoption, and the
  peak each holder reached.

**The operator's rulings of 2026-12-25** settle what this section left to the operator:

1. **An install's parts stay whole on the trace** (above).
2. **The fixed top is 67108864 bytes.** It holds the corpus with half as much again to
   spare. A larger library needs the feed's buffer, the save point's size and the
   member's memory measured first, and is a later act.
3. **An install of a library's table alone, keeping the rest of state, is not in this
   act.** It is a design of its own, with its own state table.
4. **The store keeps both copies of a part**, as written and as its table's rows. The
   run's read-back reads the first, which is 42.5 MB of the corpus's 102.2 MB save
   point.
5. **The retention of save points is its own act** (below).
6. **`bound` is a refusal cause of its own.** It is the one cause of `PromptRefused`
   that a person can lift without changing the content, and its number is what they
   need.
7. **The default of `install-bound-bytes` is the fixed top** (the bounds, above).

**Open items, each for a later act and none a question this act waits on:**

- **A retention rule for save points**, the machine's operator's, in its own act, due
  before the agent runs routinely, since each save point may hold a library. This act
  adds none.
- **An install of one table alone.** Until it lands a refresh of a library replaces all
  of the agent's state.
- **Whether the store still needs a part as written**, taken up again on the code act's
  measurement.

### 4.2 `replay`, a finished run again from a page

On the operator's word of 2026-12-30. `weaver-admin-operator-contract` section 8.21 is
the authority for the ask, the stream, the refusals and their order, and the second
trace. This section states the root line that the service runs for it.

**The input is one line and then frames**, on standard input: the first line of section
8.21, and for each frame its line `{"length":N,"sha256":"<hex>","frame":K}` and its
bytes, at most 262144 a frame, 256 frames and 67108864 bytes in all. The line waits at
most 60 seconds for each next byte and 180 seconds for the input's end, in place of the
30 seconds of section 4, since a stream of 64 MiB crosses the network and is judged on
its way. **It reads the input to its end before it refuses**, so whoever sends the
frames sends them all and then reads why.

**What each member may hold, and where it goes.** `session` and `source.session` hold at
least one character, no control character and at most 512 bytes as JSON escapes them, and
differ. `source.run` is 1 to 128 printable ASCII characters, `through` a turn's number
from 1, `elect` two booleans and a number or none, and the counts and digests are judged
against what arrived. **Nothing of the input becomes a path or an argument.** The
names go on the enter, on the trace and in one line of `admin.log`, each spelled as a
JSON string. The stream's bytes go to the worker in a sealed memfd and to no file.

**The steps.**

1. **Read and judge the whole input, before a lock.** The first fault answers, by
   `ReplayRefused` and its `cause`. A `go_on` that is not `null` is judged as below. An
   agent whose name passes 79 bytes refuses `ConfigInvalid` naming no field, since its
   run's name would pass 128. A stream that stops halfway is a `frame` refusal, and
   nothing of it is left anywhere, since it was only in this process's memory.
2. **Take the invocation lock and the run lock**, refusing `InvocationInFlight` and
   `AgentRunning`. A replay never ends another run.
3. **Take the inventory** as a load does and make it a replay's: diagnostic whatever the
   declaration serves, under the ask's `session`, with the ask's `elect` in place of the
   declaration's three switches. The declaration's file does not change. The model the
   record names must be the declared one, else `model`, and the context's size must be
   the declared one, else `context`, each with both sides. A declaration may name the
   folder that holds the model, and then the recorded file must stand directly in it.
   Whether the weights are the same bytes is the worker's judgment, by their hash.
4. **Stand the run**: the intake's sink, the agent's cgroup with its record `unmarked`,
   the worker, and the enter with its member `replay` and the stream as its last
   descriptor (`weaver-admin-coordinator-contract` section 3). No state member stands,
   no gate's door is laid, no save point is published or selected, no act record is
   handed and no reset is named. The run's name ends in `-replay`.
5. **Answer `Replaying` at the worker's `Ready`**, while the turns are still being
   generated, naming the run, its session, the source and the turns to feed. `show` says
   how far it is and how it ended (section 3). A refusal of the worker's, or a step that
   fails, rolls back as a load does.

**A playing on is the same line with `go_on` an object**
(`weaver-admin-operator-contract` section 8.21.1). What differs:

- **The input holds two streams.** The state's is the frames' last bytes, as many as
  `go_on` says. Both are judged before a lock.
- **The inventory stays a serving load's**, with its loops, its laid schema and its
  channels' conversations, under the source's session. A declaration that serves nothing
  refuses `go_on`. **Tools are off by the election taken away before a grant is made**,
  so neither the shell nor shell-con is granted or stood, and turning them on is this
  one step left out.
- **The save point is found by the digest that the ask names**, whatever its place in the
  manifest, and `built_from` goes into its lineage. None published is `NoSavePoint`, and
  a file that is not its line's refuses `BoundaryUnverified`. Nothing is named or
  written, so the latest stays the next load's.
- **The state member stands and the gate's door is laid**, as at a load. No act record is
  handed. The record is `unmarked`, and the run's name ends in `-play-on`, one byte
  longer, so the agent's name may have 78.

**A refused replay leaves the agent as it was**, and so does one that stood and ended:
the marker, `conversations`, the manifest, the save points and the member's room are not
written, a dead run's among them.

**`admin.log`** takes a line at the judgment, which names the source and the new session,
and the verb's last line with the stream's bytes and digest. What was said stands in
neither: `show`'s line names how a replay ended by its `kind` alone, since a difference
holds the text of two tokens.

**The instruments.** `src/replay/tests.rs` breaks each rule of the input alone, and holds
the input's two bounds, the declaration's two comparisons and the marker's rule to their
words. A root instrument there drives the verb on a real cgroup with a stand-in worker:
a dead run's marker, room and changes stand byte for byte after a replay's load, its
`unload`, its `force-unload`, one rolled back and one killed, and after a playing on that
was killed, and the load that follows restores the latest, lands the changes and names
the missing clean unload. After a killed one, `show` answers `Unloaded`. A plain `unload`
does too, and publishes what the dead run had left in the room, as it does for any agent
that is down.

### 4.3 `fork` and `end-fork`, an earlier turn beside the run that stands

On the operator's approval of 2026-12-31. `weaver-admin-operator-contract` section 8.23
is the authority for the asks and the answers.

**`fork`'s input is section 4.2's**, with `go_on` always an object. Its steps:

1. **Read and judge the whole input, before a lock**, as section 4.2 has it.
2. **Take the invocation lock.** The run lock is the standing run's and stays with it.
No run is `OutOfOrder`.
3. **Hold the declared model and context against the record**, as a replay does.
4. **Find the save point.** Where the second stream is sent, it is the one that the ask
   names. Where the member makes the tables, it is the one that its file follows: the
   manifest's newest of this run, or else the one that the run was loaded from. None in
   either form is `NoSavePoint`.
5. **Judge the room.** Three times the save point's bytes, and once those of the lines
or of the changes file, against `MemAvailable` and `SwapFree` of `/proc/meminfo`
   together. Less is `ForkRefused` naming `memory`, with both numbers.
6. **Open the side intake** (section 5) under the purpose `side-intake`. A service that
   does not know the purpose refuses it, and the fork with it, `DescriptorsUnusable`.
7. **Send `Fork`** with the descriptors, and answer what it answers. Where it refuses,
the sink is closed.

**`end-fork` reads nothing**, takes the invocation lock, sends `EndFork` and answers
what it answers. Its wait is the load's bound, since the way back makes a context anew.

**Neither writes the marker, `conversations`, the manifest or the member's room**, so
the next `load` knows of no fork. Each takes its line in `admin.log`, with the side run
and the source, and nothing of what was said.

**A leave that meets a fork waits 10 seconds more**, `SIDE_DRAIN_BOUND`
(`weaver-admin-operator-contract` section 8.23), since the side run's last lines are
written within the leave. This crate adds them to its wait where the observation before
the leave shows a fork.

**The lifecycle's table** (section 3.0) gains no state of its own: a fork stands inside
S2 and S3, and `weaver-coordinator-Spec` section 6.3 divides them. Both verbs are
answered there alone. In S0 and S0d they refuse `OutOfOrder`, and where another
invocation holds the lock `InvocationInFlight`.

## 5. The sink: the intake

**The record's sink is a connection to the weaver-admin service, which is the trace's
custodian**, on the operator's approval of 2026-12-17 (`weaver-admin-operator-contract`
section 8.5). The trace is no file on the agent's machine: the service holds each
agent's untaken lines in RAM, numbers and chains them, and sends them to the admin
connector, which carries them to Weaver Web. Weaver Web decides what is kept. **The
declaration names no sink**: every run that authors a record streams it, whatever its
binding, and a declaration that still names `trace-sink` refuses `ConfigInvalid` naming
`trace-sink` (`weaver-types-Spec` section 2), as a retired `[restore]` does.

**This section runs for every binding and does not read the kind.** A serving, a
`Seeding` and a diagnostic run each author a record, and each is handed the same sink,
per `weaver-agent-PRD` section 6 as ruled 2026-08-24: a diagnostic record is a record.

**The start step opens the intake as root**, holding the invocation lock and the run
lock, before it forks the worker:

1. It connects a stream socket to the service's socket, `/run/weaver-admin.sock`,
   close-on-exec at the socket call. The service admits root's uid for `intake` alone
   (`weaver-admin-operator-contract` section 8.1). A connection refused, or no socket
   standing, refuses the load `DescriptorsUnusable`, naming the service: no run starts
   without its custodian.
2. It sends the opening line, `{"weaver_admin":{"version":11,"purpose":"intake",
   "agent":"<agent>"}}`, and reads the service's answer within 10 seconds. The answer is
   `{"open":{"version":11,"instance":"<16 hex>"}}`, or a `refused` line, which refuses
   the load `DescriptorsUnusable` naming the service's word. **A series' run alone opens
   at version 12 and names the series**,
   `{"weaver_admin":{"version":12,"purpose":"intake","agent":"<agent>",
   "series":{"bytes":B,"entries":N}}}`, `B` and `N` its first line's (section 4.1), and
   the answer names version 12. Every other run sends the line above, unchanged, and
   meets none of what follows for a series. The service answers `refused` `busy` where
   an intake of the agent already stands, since one run of an agent stands at a time,
   after waiting up to 5 seconds for one whose worker has closed to end, as an unload's
   has, `stopping` where the service is stopping, and `buffer_full` where the agent's
   buffer has no room for the run's own lines (`weaver-admin-operator-contract` section
   8.5.2). To an opening that names a series it answers `buffer_short` after those
   three, where the setting is `hold` and the room is less than the series needs (the
   same contract's section 8.20), judged in the step that fixes the run's size. Any
   refused intake comes before the marker is written, before the channels' conversations
   are emptied and before anything forks, so the agent is down as it was, and what the
   room held has been published as at any load. The refusal's standard error names the
   word, for `buffer_short` its four numbers, and that this run published nothing
   (section 4.1, what a refusal says).
3. On `open`, the service writes the run's `run` line into the agent's feed, and the
   start step hands the connected socket to the worker, as the record's sink, by the
   same descriptor passing that `weaver-admin-coordinator-contract` section 5 names. Its own
   copy is closed once the worker holds it. Admin reads no byte of the record and writes
   none.

**The worker writes its record into that socket and reads only two flow lines from
it**, `{"hold":{}}` and `{"go":{}}` (`weaver-admin-coordinator-contract` section 5), so the
agent cannot read its record back: the custody of charter section 7 is the service's
process boundary and its account, where it was the file's mode and directory. **The
intake ends when the worker's end closes**: at the run's end, clean or not, the kernel
closing the worker's descriptor whatever ended the process. The service then writes the
run's `end` line (`weaver-admin-operator-contract` section 8.5.1). Admin repairs
nothing: a service that stops or dies with the intake open ends the run's sink, and the
coordinator loop meets it as a failed record (`weaver-coordinator-Spec` section 4).

**One open site.** The intake is opened in this module and the resulting `OwnedFd` is
what travels, so no other module of this crate holds the service's socket path for a
run, and the worker never sees a path at all, per the descriptor discipline the
contracts fix.

```graph
node: admin-sink-path-dies-at-open-site
kind: assertion
tag: review

edge: asserts
from: weaver-admin
to: admin-sink-path-dies-at-open-site
```

**The service's side** is stated here, since the service is this crate's binary:

- **Its feed.** The service keeps one feed per agent for the life of its instance, and
  numbers, chains and holds every line exactly as `weaver-admin-operator-contract`
  section 8.5 states. It reads the worker's lines as they arrive and writes nothing to
  the worker but `hold` and `go`.
- **Its buffer.** The size Weaver Web sets for the agent through `trace_full`, at least
  32 MiB and at most the ceiling `--trace-buffer` (section 1), 64 MiB where unset, and
  the ceiling where Weaver Web has set none, held in the service's RAM and fixed at each
  run's intake (`weaver-admin-operator-contract` section 8.5.4). It sends `hold` when
  the bytes held pass the buffer less 8 MiB under the `hold` setting, `go` when they
  fall to half, and stops reading the worker when the buffer is full. Under `mark_gap`
  it never sends `hold` and drops what does not fit, counting it. Where an agent's
  buffer is past the mark when a run's intake opens under the `hold` setting, it sends
  `hold` at once. Under `hold` it refuses a series whose lines the buffer has no room
  for, `buffer_short`, at the ask and at the run's intake. Under either setting it
  refuses a change of the setting `busy` from the intake of a series' run to that run's
  `end` (section 4.1). Its own lines count in the buffer, in a room of 64 KiB above the
  size, and a run's intake opens only where the run's own lines fit it
  (`weaver-admin-operator-contract` section 8.5.2). It
  holds a setting and a size only for an agent whose root stands under the base, and
  refuses a `trace_full` for any other name `agent_unknown` (section 8.5.4).
- **Its stop.** On `SIGTERM` it writes `end` `stopping` into every open intake's run and
  closes every intake at once, an intake answered `open` as the stop begins among them,
  so it reads no line the worker writes after the `end`:
  that line's write fails, and the run's service ends (`weaver-coordinator-Spec` section 4).
  It then waits up to 30 seconds for the connector to take every agent's untaken lines
  before it exits. What is not taken then is lost, and the operator contract section
  8.5.5 says so. **The install refuses to restart the service while any agent is
  loaded**, on the operator's answer of 2026-12-17: `update-stack.sh` names each loaded
  agent and restarts nothing, and the operator unloads first, which also lets Weaver Web
  take each agent's trace.

## 6. The start step

**The agent starts the way an appliance does, and the start step is this crate's root
act**, on the operator's ruling of 2026-10-03 on #50 that the agent leaves systemd. No
unit is installed for the agent and nothing is installed to wait for it, and the init
system is asked for nothing but one transient scope per operation that stands the start
step's containment, the load and `install-state` (section 6.1, on the operator's ruling
of 2026-11-07 on #166): restart on a crash or a reboot, sandbox hardening and log
collection belong to whoever packages and deploys the agent, with systemd, a container
or anything else, and are not this framework's. What the transient unit did for the
agent, the start step does itself, as root, in the `load` verb, after section 4's
inventory has passed and section 5 has opened the record's intake, and holding the
invocation lock and the run lock it took, per section 3's order: it prepares the runtime
directory, starts the state member, and starts the worker under the agent's own account,
each child inheriting the run lock's description at its fork, per section 3. Each is
below, and `weaver-admin-systemd-contract` retired with the unit. The code act of #50
removed `crates/weaver-admin/src/unit.rs`, and its deploy act removes the units from the
deploy scripts, which name `weaver-worker@<agent>` only to refuse a box whose agents
still run under one, `update-stack.sh` before an install and `decommission.sh` before an
archive.

**Three bindings, one start step.** A `Serving` load stands the worker, the members the
declaration elects, and through the worker the SPU, the gate and the loop. A
`Diagnostic` load stands them without the gate and with the member's preload door. A
`Seeding` run, which `install-state` stands (section 4, on the operator's ruling of
2026-12-02), and `install-tables` in its tables form (section 4, the nine tables, on the
operator's ruling of 2026-12-16 at 03:49 UTC), stands the worker and the state member
alone: no gate, no SPU and no loop, since it makes no generation. Its enter carries the
prompt's text, or in the tables form the lineage and the nine tables' rows and no
prompt, and no gate instruction (`weaver-admin-coordinator-contract` section 3), and it
holds the same two locks, scope and containment as a load. It leaves cleanly at once,
and its save point is
published as any leave's is.

**The agent's commands directory is rebuilt by the start step at every load** (#29,
`weaver-gate-Spec` section 8.1), where `tool-set` elects `sh`: `commands/` in the run
directory, `<coordination-root>/weaver.run/<agent>/commands/` on tmpfs, root-owned
`0755`, one symlink per listed applet of `<shell-binary>.applets` to `shell-binary`, and
no entry for the interpreter (`sh`, `ash`). A stale one a crash left is removed first,
and the directory is built afresh, never reused. **A rebuild that fails refuses the load
`BoundaryUnverified` and stands nothing**, so no shell is ever offered over a stale or a
partial directory. The run end removes it after the agent's cgroup (section 6.1), a
rollback's included. The directory is `PATH` and a listing: the wall is the gate's
Landlock ruleset, which grants execute on `shell-binary` alone.

**shell-con is stood by the start step at every serving load**, where `tool-set` elects
`run_python` or `write_file` (`weaver-gate-shell-con-contract` section 8), after the
state member and before the worker, holding both locks, so shell-con stands ready before
the gate serves a call. A `Seeding` run raises no gate, so nothing would dial a
shell-con: it judges shell-con at its inventory, as every inventory does (section 4),
and lays and stands none of the four parts below:

1. **`shell-con/` in the run directory**, the socket's folder and neither shell-con's
   cgroup (section 6.1) nor its folder in the territory (section 9),
   `<coordination-root>/weaver.run/<agent>/shell-con/`
   on tmpfs, is laid empty: a stale one a crash left is removed first, and the directory
   is made afresh, owned by shell-con's account and grouped to the agent's own group
   `weaver-<agent>`, mode `2750`, so the socket shell-con binds there takes the agent's
   group and only root and shell-con's uid can make an entry in it (contract section
   1). The start step opens it again for the namespace's copy and judges that
   descriptor: a directory, no link followed, shell-con's, the agent's group, `2750`,
   any other shape refusing the load `BoundaryUnverified`. **The lists to keep stand in
   it before shell-con starts**, in `keep` (section 4). The run end removes it after the
   agent's cgroup (section 6.1), a rollback's included.
2. **Its cgroup** is made beneath the agent's cgroup (section 6.1).
3. **Its child**, after the fork and as root, places itself in shell-con's `serve/`,
   unshares a mount namespace and lays it, clears and locks its capabilities, drops to
   shell-con's account and execs `shell-con-binary` with no-new-privs, its standard
   output a pipe the start step holds and its standard error `shell-con.log` (section
   8), in the steps and the order of contract section 8.1. **The store has no path in
   shell-con's namespace. It is descriptor 3, a detached copy of the folder, so a
   program of a call has no name to call it by.** Admin makes the copy and sets
   `noexec,nosuid,nodev` on it before the fork, and the child places it at 3 last, with
   no other descriptor above 2. Admin holds 3 across the spawn, so the standard
   library's report of a failed exec is never at that number. A copy, a flag or a
   hand-over that is refused refuses the load `BoundaryUnverified`, and `admin.log`
   names the store. **The declared bounds reach shell-con on its argument vector**, as
   the worker's socket reaches the worker as `--gate-socket`: the start step renders it
   from the grant the inventory built: `--clock-max-seconds`, `--answer-bytes`,
   `tool-answer-bytes` as this crate resolves it, `--store-bytes`, the most the store
   may hold, `--tools`, the shell-con tools elected, and `--agent-uid`, the agent's uid
   shell-con admits at its socket (contract section 1); and only where `run_python` is
   elected, its four limits, `--python-address-space-bytes`, `--python-processes`,
   `--python-open-files` and `--python-file-size-bytes`, each a decimal integer, and
   `--interpreter`, the root's `python-interpreter` (`weaver-shell-con-Spec` section 2).
   The vector reads the validated declaration and the root's installed values and
   nothing the invocation composes, as the worker's does. The four values shell-con does
   not apply itself are applied here: `tmp-bytes` and `shm-bytes` are the `size=` of the
   namespace's two tmpfs mounts, each mounted with the fixed `nr_inodes=65536` beside
   it, and `folder-bytes` and `folder-files` make **the folder in memory** (contract
   sections 4, 6 and 8.1): a tmpfs at `/run/work` with `size=folder-bytes`, `nr_inodes=`
   one more than `folder-files`, the folder itself taking one, `mode=0700`, the
   account's uid and gid, and `noswap`, mounted `noexec,nosuid,nodev`. **A mount that is
   refused refuses the load `BoundaryUnverified`**, `noswap` included, and there is no
   second try without it: without it the kernel may write the folder to a swap drive.
   The kernel takes `noswap` from real root alone. A vector shell-con cannot read ends
   it before `ready`, and the load refuses as at readiness (item 4).
4. **Readiness** (contract section 8.4): the start step waits 30 seconds for one line on
   the pipe. `ready` stands shell-con, and the load goes on. Each of the eleven words of
   `weaver-shell-con-Spec` section 4 refuses the load `BoundaryUnverified`, naming the
   word, as that section's table says. The
   shell-con's exit, a line out of shape or the bound's end refuses it
   `BoundaryUnverified` too, naming shell-con, and `admin.log` says which of the three
   it was, with the exit status where there is one: shell-con is part of the boundary
   the load stands, and no new refusal case is needed. Either way the start step kills
   shell-con's cgroup, and the load rolls back.

Where any step fails, shell-con is not stood, its cgroup is killed, and the load rolls
back naming the step. **shell-con is observed, not reaped**, as the state member is:
it is not this crate's child once the start step ends, its lifetime is the scope's, and
pid 1 reaps it. **At an unload** whose leave ended graceful, once the worker has
answered `Left` saying so, the run end signals shell-con `SIGTERM`, so it refuses with
`stopping` and exits, waits a grace for it to end, and then kills the agent's cgroup,
shell-con's beneath it, within the containment bound (section 6.1, shell-con's
signal), on the operator's approval of 2026-12-21. `force-unload`, its forced leave
answered `Left` included, an `unload` whose graceful leave turned forced before its
`Left`, a rollback and a run end over an ended run (S0d) send no signal and take the
kill alone.

**The runtime directory is made by the start step, with its owner and mode stated**:
`<coordination-root>/weaver-<agent>/`, `/run/weaver-<agent>/` by default, owned by the
agent's account and the agent's own group, `weaver-<agent>`, mode `0750`, so the agent
binds its coordination socket there and admin reaches it as root. `create-agent.sh` joins
no account to the agent's own group, the operator's joins being the trace, state and
access groups, so no one else reaches it. The gate's socket stands in the gate's door
below, never here. Systemd made it at `0755` absent an instruction, which is why the mode
was always stated rather than inherited, a boundary whose permissions come from an ambient
default being a boundary nobody elected, per `weaver-gate-Spec` section 3. **The directory
outlives the worker now**, where the unit's cleanup removed it at every stop, so the start
step finds one standing and repairs it rather than trusting it: it is opened without
following a link, judged for its owner, group and mode, and set right, and a coordination
socket left in it by a dead worker is removed, which is safe only because this happens
holding the invocation lock and the run lock this load took, per section 3's order, so no
constituent of an earlier run stands and no other invocation can start one.

**The gate's door is laid by the start step**:
`<coordination-root>/weaver.run/<agent>/gate/`, in the root-owned run directory of
section 3, owned by the agent's account and the gate group `weaver-<agent>-gate`, mode
`2750`. It is made where absent, opened without following a link, and set to that owner,
group and mode where it stands, the owner and group before the mode, and a `gate.sock`
a dead gate left in it is removed, under both locks as above. The gate binds `gate.sock`
there under its own umask, per `weaver-gate-Spec` section 3: the setgid bit gives the
socket the door's group and not the binder's, so it comes out `0770` grouped to the
gate group. **The gate connector holds the gate group and never the agent's own
group**, so it reaches neither the agent's home nor its runtime directory, and the
agent's own uid, which owns the door, is denied at `accept` by the gate's construction.
The operator does not dial the gate and holds no gate group. **Admin hands the worker
the socket's path** as `--gate-socket` in the argument vector below, and neither the
worker nor the coordinator loop derives it from the coordination socket. The gate group
is resolved by name at the load, with the agent's account: a box carrying the agent user
and not the gate group refuses the load `BoundaryUnverified`, naming the group, since an
agent made under an earlier layout is taken down and made again (the operator's ruling
of 2026-10-08).

**The group is named rather than inherited, and the mode rests on that.** The worker is
dropped to the agent's uid and to `weaver-<agent>` as its group by name, never to
whatever primary group the agent user was provisioned with, so where that is shared,
`users` or `nogroup`, `0750` would grant traversal to every member of it and the
sentence above would be false. **It carries a provisioning requirement**: an agent user
created without a group of its own cannot be started, and the load refuses it
`BoundaryUnverified`. The access rule is checked against the gate group, not this one,
below.

**The access rule is checked against the mode that will carry it**, and the
check is this section's. The gate binds its socket in the gate's door, `2750` and
grouped to the gate group `weaver-<agent>-gate`, per `weaver-gate-Spec` section 3,
so a peer reaches `accept` only through that group. A rule admitting a uid outside it names a peer the
filesystem turns away at
`connect(2)`, before the credential check runs: the dialer sees a permission
refusal, the driver reports the socket never stood, and the gate records
nothing because the peer never arrived. That diagnosis cost two runs on
2026-08-27 while it was an unprovisioned box, and the mode makes it the
designed behaviour unless the two are made to agree.

**Two locks on one door may narrow the same set and may not contradict.** So
the inventory refuses a declaration whose `allowed-uids` name a uid outside
the gate group, before the start step runs.

**It refuses as `BoundaryUnverified` and not as `ConfigInvalid`.** The declaration is
well formed and the fault is the box's: the operator wrote a uid that ought to reach the
socket and the provisioning has not put it in the gate group. `ConfigInvalid` names the
declaration's TOML, the format `weaver-types-Spec` section 2 elects, and a deployer
reading it that way deletes the uid - which makes validate pass and breaks the connector
for good, the credential check then denying it at `accept` with nothing saying why. This
is the same fault an unprovisioned home is, and it answers as it does, naming the group
on the way out.

**An agent user without its gate group is named too.** Every load lays the gate's
door grouped to it, so a box that provisioned the agent user and not the gate group is
checked and refused by name, the remedy being to take the agent down and make it again
with `create-agent.sh`, rather than failing the load at the door. A box carrying
neither has provisioned no agent and is not refused on a fact about an agent it does not
have, which is what lets a bare checkout and CI run this at all.

**`allowed-gids` is not judged and uid 0 is skipped.** A gid names no
particular peer, and whether one holding it reaches the socket turns on that
peer's own memberships rather than on the gid - a rule admitting a peer's
primary gid works where that peer is a supplementary member of the gate group,
and an arm refusing every gid but the group's own refused it. Root is skipped
for a different reason: `CAP_DAC_OVERRIDE` reaches the door whatever group it
holds. Both halves rest on the credential check, which is
where they were always decided.

**The check runs last of the inventory's walks**, so it preempts none of them:
an unverified boundary is the older and narrower fact, and a check running
ahead of it made three inventory tests depend on whether the box carried the
agent's gate group. **Unresolvable is not unreachable**:
where the group cannot be read this asserts nothing and the load fails later
and loudly, rather than refusing on a fact it never established.

```graph
node: admin-access-rule-reaches-the-socket
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-access-rule-reaches-the-socket
```

```graph
node: admin-runtime-directory-mode-is-stated
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-runtime-directory-mode-is-stated
```

**The worker is started bare, under its own account, detached, and owning its organs.**
The start step forks, the child inheriting the run lock's description, and the child
does six things before it executes the worker with the vector below. It takes a new
session (`setsid`), so the worker belongs to no terminal and outlives the invocation
that started it, living as long as the agent's scope, below. It points its standard
input at `/dev/null` and its standard output and error at the agent's worker log, a file
of its own beside the operations log and never that log, since an agent holding a
writable handle to the boundary's record could write into it. It replaces its
environment with a fixed one, `PATH=/usr/bin:/bin`, `HOME` the agent's home,
`LANG=C.UTF-8`, and `LD_LIBRARY_PATH` where the root's optional `library-path` names the
directory of the engine libraries, and of the CUDA runtime files the SPU resolves where
the stack carries them (`weaver-admin-PRD` section 7.2), the value `unit-properties`
carried before it retired, `CUDA_CACHE_PATH` and `CUDA_CACHE_MAXSIZE`, below, and
nothing else, so no variable of the caller's or of sudo's
reaches the worker or the organs that inherit its environment. **`library-path` is
judged and recorded**: the directory it names is held to the root's own judgment,
root-owned and writable by no group or other, its ancestors closed as the root's are,
because whatever it holds is loaded into the worker and its organs, and its value rides
the enter for the coordinator loop to record on the `load` event beside the stack, so
the record names the libraries a run loaded, pinning their digests being #71's. **It
resets every signal the invocation ignores to its default disposition and clears its
signal mask**, the set of section 2, and an ignored disposition survives a fork and an
exec, so without the reset the worker, and through it every organ, would ignore the
unload's `SIGTERM` and a packager's stop alike. **The member's child takes its own new
session first and reset the same set the same way after it**, before its own exec, so it
does not belong to the invoking terminal's process group: a caller's hangup or interrupt
reaching that group then reaches only the invocation, which ignores both, and never a
child whose dispositions are already back at their defaults. **It moves to `/` and sets
its file-creation mask to `027`**, since the caller's working directory and umask are
not the agent's. **It gets a folder in memory for the card's cache**, next paragraph.
**It marks every descriptor above its standard streams but its gifts
close-on-exec**, so whatever the caller left open, a root shell's descriptors among
them, never crosses the exec, per section 10's allowlist. It sets `PR_SET_NO_NEW_PRIVS`.
It narrows its supplementary groups to `weaver-<agent>`, then its gid, then its uid, in
that order, because the narrowings need the privilege the last one gives away. Then it
executes. It carries across the exec exactly one descriptor besides its standard
streams: the run lock's description, which section 3 needs held by every constituent of
the run. **The sink, the record's intake, does not cross at the exec.** It crosses in
the enter directive as ancillary data over the coordination channel, per section 5 and
section 7, the route the coordinator loop contract already holds and tests, so nothing
of the record rides the worker's start and the organs the worker forks inherit no handle
to it. The worker binds its own coordination socket in the runtime directory, per
`weaver-coordinator-Spec` section 2.3, and this crate dials it per section 7 as before. The
worker kills its organs when it dies, per `weaver-coordinator-Spec` section 2, so an
orphaned SPU never holds the device.

**The card's cache is in memory and goes with the run** (the operator's ruling of
2026-12-30). The driver of a card keeps what it made of a program for that card, by
default in `.nv/ComputeCache` under the home folder. That is no state, and the home
folder is on the state drive. So the start step makes `card-cache/` in the run directory,
root's and `0700`, and refuses `BoundaryUnverified` where it cannot. The worker's child,
still root, takes a view of the mounts of its own (`unshare`, with the machine's later
mounts and unmounts still reaching it) and puts a tmpfs over that folder there:

- the agent's account and group, mode `0700`, `nosuid`, `nodev` and `noexec`,
- at most 256 MiB and 4096 files, charged to the agent's cgroup as its other memory is.

`CUDA_CACHE_PATH` names the folder, and `CUDA_CACHE_MAXSIZE` tells the driver to keep at
most 192 MiB, so it drops an old entry before a write fails. The model's program and the
classifier inherit both. **The kernel drops the folder with the last process of the
worker's**, after a forced end and a crash too, so every load makes the cache new and
nothing cleans up. A mount that fails ends the child before its exec, and the load
refuses. An agent made before this may still hold an old `.nv` in its home folder. Nothing
reads it any more, and the operator may remove it while the agent is unloaded.

**Specified, not yet built:** on the operator's approval of 2026-12-29, each of admin's
starts of the worker, the state member, shell-con and the gate-con command
names the SELinux domain its child is to run in, per section 12.

**The agent's lifetime is its scope's, and this crate depends on no supervisor**, on the
operator's ruling of 2026-11-07 on #166, which replaced the binding to the invoker's
containment (the ruling of 2026-10-03 on #72). The new session leaves the terminal, and
the start step moves itself into the agent's own scope before it makes the agent's
cgroup (section 6.1), so every process it starts lives there. The invoker's end ends
neither the agent nor a start step already moved, and root stopping the scope stops the
agent, an unclean stop. **The service's stop or restart is the one invoker's end that
ends the agent**, on the operator's approval of 2026-12-17: it holds the record of every
loaded agent, so its end fails each run's next record, or ends at once a run the
service held, which writes no record until `go` (`weaver-coordinator-Spec` section 4), and
the run ends unclean, answering no `Left` (section 5). This reverses #166's guarantee that the service's
restart ends no agent. This crate asks PID1 for one transient scope per operation that
stands the start step's containment, the load and `install-state` (section 6.1), and for
nothing else: no unit per agent, no restart and no supervision. The consequences are
stated in `weaver-admin-operator-contract` section 3: a stop of the scope is an unclean
stop that resets the next load to the latest save point, the invoker's execution context
reaches the agent, and the invoker's cgroup limits do not. The same ruling reverses
toddwbucy/WeaverWeb#15's binding of the agent to admin-con.

**A failed dial is answered from the worker's own exit, which the start step can read.**
The invocation is the worker's parent until it exits, so where the dial's bound expires
it reads the child's status without waiting and the run lock's state. A worker that
exited refuses naming its exit status or the signal that ended it, which says more than
the manager's three values ever did. A worker still running with no socket is a bind
that failed, `BindFailed`, and the rollback of section 3 ends it. **The instrument is a
test whose watch turns on the status it names**: a worker binary that exits non-zero
refuses naming that status, watched to fail when the status read is removed and the
refusal falls back to the absent residency.

```graph
node: admin-failed-dial-reads-the-worker-exit
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-failed-dial-reads-the-worker-exit
```

**The subprocess inherits nothing it was not deliberately given, because every
descriptor this crate holds is close-on-exec atomically at creation,** no descriptor
existing for an instant between its creating call and its flag. The deliberate gifts are
the member's own end of the first door's pair, per the operator's ruling of 2026-08-26,
the save point the member restores, per section 6, and the run lock's description to
each of the worker and the member, per section 3: each is created atomically flagged
like everything else and re-armed onto its child's fixed number in the spawn path
itself, so each inheritance is an act at one site and never a default anywhere. This is
the behavioural half of the custody section 1 opens, and section 10's third walk makes
it a test, where section 1's half is the ownership the compiler holds. The two halves
carry separate records because a test cannot demonstrate ownership and the borrow
checker cannot see a flag. **The behavioural half grounds in apex section 5.1 where
`weaver-coordinator-Spec` section 2.2 grounds the same claim**, a pair with no name being
authenticated by possession of the descriptor and by nothing else, so an end that
crosses an exec is a credential handed to whatever runs next and the window a later
`fcntl` opens is where it is handed over. The ownership half at section 1 grounds in
nothing, being this crate's representation of a descriptor rather than a claim about who
can reach one.

```graph
node: admin-cloexec-atomic-at-creation
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-cloexec-atomic-at-creation

edge: grounds
from: admin-cloexec-atomic-at-creation
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**The worker's argument vector takes no value the invocation's own input composes.** The
only value the start step interpolates is the validated agent name of section 4, so the
authority stays bounded by the agent's root exactly as charter section 7 requires. Its
values are the coordination socket path of section 7, which this crate already derives
from that same validated name, the two organ binary paths section 9 holds among the
operator's installed values, the SPU's being the agent's own, the gate's socket in the
gate's door as `--gate-socket`, derived from the same name, and the named headroom and
classify arguments where their installed values stand. The declaration's `loop-file` and
its worker argument retire on the operator's ruling of 2026-10-20 (#180). The parser
refuses that declaration key by name before the start step. A builder who let any of
these values be composed from the invocation's own input would be widening the delegated
authority by the route the name check closes, so the shape to hold is that the vector
reads the checked name and the agent's root, the installed values and the validated
declaration, and reads nothing else. An earlier form of this clause counted three values
and named the name the one variable, written before any declaration member rode the
vector.

**The classify arm's binary rides the vector too, where it stands, as
`--classify-binary`.** It is the third organ path the vector carries and the
first that section 9 does not hold among the operator's installed values,
because it is derived rather than placed: admin joins `weaver-spu-classify`
to the directory of the worker binary the operator did place, exactly as the
state member's binary is found, per section 9. **Where the file is absent
the flag is absent**, and no load is refused here on that account. A
declaration electing the arm on a box that has no binary is refused by the
coordinator loop at admit, `ConfigInvalid` naming `classify`, per
`weaver-spu-PRD` section 15.3, and **that refusal is not repeated here**:
admin provisions what it holds and the organ judges what it can stand, per
the custody rule of issue #456. Admin passing a flag for a file that is
there, and staying silent about a file that is not, is the whole of its
part.

**The loop's launcher and its grant file ride the vector where the enter will carry a
loop**, as `--loop-launcher` and `--loop-grant`, together or not at all
(`weaver-coordinator-Spec` section 2.5). Both are derived, as the classify binary is: the
launcher is `weaver-loop-launch` beside the worker binary the operator placed, and the
grant file is `lib/weaver-loop/grant` under that binary's prefix, where the stack lays
it. Admin reads neither. The launcher judges the grant file, and the worker forks the
launcher. Where the enter carries no loop, under a diagnostic binding alone, the vector
carries neither flag. A worker
binary with no prefix above it refuses a load that carries a loop,
`BoundaryUnverified`. Enforced by
`admin_hands_the_loops_paths_only_where_the_enter_carries_a_loop` and
`the_loops_launcher_and_grant_stand_where_the_stack_lays_them` in `src/tests.rs`.

**The state member is started here too, as it always was, a direct child of this
crate.** The custodian runs under its own account over a territory this crate prepares,
per `weaver-admin-PRD` section 2, and this crate holds no channel to it once it runs.

**The member runs under its own account, and the charter's sentence is met as
of 2026-09-15**, per issue #545 and the operator's ruling of that date.
`weaver-state-PRD` section 4 has the member holding "a uid of its own over one
subdirectory the agent's uid cannot enter", and it now does: the account is
`weaver-<name>-state`, resolved and required at section 4's walk, the territory
is made `0700` and chowned to it, and the spawn drops to it. The G5 marking
this clause carried from 2026-08-25 to that date retires with the gap it
described, there being no divergence left for an authority to settle. **The
three parts are one act and none of them holds alone**: an account nothing runs
as is a passwd entry, a chown under a spawn that keeps root is a room its
occupant does not need, and a privilege drop into a room the member cannot
write is a member that dies at its first open.

```graph
node: admin-member-spawn-drops-to-its-account
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-member-spawn-drops-to-its-account
```

**The drop's record is perturbation, as of 2026-09-26** (#673 item 6). What it asserts
is that the spawned process runs as the member and holds no group root left it - the
supplementary set narrowed to the member's own group alone, then the gids, then the
uids, in that order, because the two narrowings need the privilege the last one gives
away. **It sets `PR_SET_NO_NEW_PRIVS` before the drop**, as the worker's child does, at a
load and at a seeding alike, so no exec of the member's gains a privilege. **The member
holds its own group alone**, on the operator's ruling of
2026-10-08 on #1 (the custody audit's G11): the territory is `0710` under the state
group, the member's own primary group, so the member passes to its own room by that
group, and the drop sets the supplementary set
from this crate's slice and never from the account database, so no membership the
account carries reaches the member. Neither the access group, which reads `admin.log`,
`worker.log` and the published save points, nor the trace's group is among them, so the
member reads none of those. The
instrument drives `stand_state_member` itself inside a user namespace, where the test
runs as root over the invoking user's subordinate ids: a stand-in member beside the
worker records the identity it runs under into the territory the real path prepared, and
the kernel's status after exec must read every uid the member's, every gid its group's,
the supplementary set that group alone, and no new privileges. **It stood at review
until then** on the
reading that an unprivileged suite could only assert the three calls' refusal. The store
probe's namespaced watch of 2026-09-24 disproved that reading, the same calls succeeding
inside the namespace, and this instrument is that watch pointed at the member's spawn. A
box where the namespace cannot be entered prints a skip naming why and has no watch.

**The territory is the member's own room and a load closes it rather than opening it.**
It is one subdirectory of the agent's territory, made if absent and repaired if present,
`0700` and owned by the member's account. **The repair is unconditional and that is the
half issue #545 found second**: the preparation ran on every load and rewrote the room
to this crate's uid, the parent's group, and `0750`, so a member-owned room did not
survive one load and the ownership could not be held by provisioning alone. The agent's
uid is walled out twice over and neither wall rests on the other, the containing
directory denying it the search bit, which section 4 verified before this runs, and this
directory granting it nothing through owner, group, or other.

```graph
node: admin-member-territory-is-the-members-own
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-member-territory-is-the-members-own
```

**Its vector is the territory and, under a diagnostic binding, the preload socket path,
with the first door's end inherited beside it rather than named on it.** Per the
operator's ruling of 2026-08-26 the first door is a socketpair this crate creates at the
spawn: the member's end crosses by inheritance, its number the code act's one remaining
election, and the coordinator loop's end crosses inside the enter directive, so no
socket path for that door rides the vector and no name exists to ride it. The agent's
uid retires from the vector with both of its uses, the first door judging no credential
under possession and the preload door admitting the operator principal and refusing the
rest without knowing the agent by number. The territory on this vector is the member's
room, `<territory>/state` in the agent's territory (section 6), so the preload socket is
`<territory>/state/preload.sock`. The room is what the member needs to open the
embedded store, and **the vector carries no flag**, per `weaver-state-Spec` section 2:
the territory first and the preload path behind it, the `--engine` flag and the service
engine's three having retired with that engine on the operator's ruling of 2026-10-02
on #1, so one engine stands and the member needs no word to choose it. **The preload path
is present where the resolved kind is diagnostic and nowhere else**, per
`weaver-agent-PRD` section 6 as ruled 2026-08-24, the serving load that elected a record
restore having retired on 2026-10-02 (#58), and its absence is a serving load rather
than a defect: the member binds the preload name only where this vector carries one, so
a serving binding stands no named door by the value not being there. The kind is section
4's inventory's, resolved once and read here, which is the same single-resolution rule
the enter payload's `EnterBinding` follows in section 7, so the verb and the load cannot
resolve differently because only one site resolves.

**The instrument is perturbation, and the claim is this site's half of a two-sided
one.** **What is watched is the vector this crate composes, in both directions, and each
names its removal.** A serving inventory puts one value on it, watched to fail when the
arm that appends the preload name is made unconditional and such a load carries two. A
diagnostic inventory puts two, watched to fail when that same arm is removed and a
diagnostic load carries one. **Two watches rather than one, because one would not fail
on both directions**, and the pair is what apex section 11 asks of a perturbation
record.

**Both directions are this crate's alone and the member's record covers
neither**, which is why the second watch is written rather than left to the
pair. The member's claim is about what it does with what it is given: given a
name it binds one, given none it binds none. So a serving load wrongly carrying
the preload value ends with the member binding it, which is the member's record
holding rather than failing, and a diagnostic load wrongly carrying none ends
with the member binding nothing, which is the same record holding again. **A
split claim covers the two crates' behaviours and not the seam between them**,
and the vector is that seam.

A door standing is the member's observable and is deliberately not the watch
here: a test that read it would break on a member-side regression and be masked
by a member-side fix, which is the one-test-for-two-crates shape the split
exists to prevent. The other half is the member's:
`state-preload-door-stands-only-diagnostic`, asserted in `weaver-state-Spec`
section 4, holds that the member binds no name it is not given. Neither record
stands for the other's behaviour, which is why both exist.

```graph
node: admin-preload-name-follows-the-kind
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-preload-name-follows-the-kind
```

**A save point is restored through a descriptor and published at the verb, never reached
by path**, on the operator's rulings of 2026-10-02 on issues #1 and #58, exactly as
section 5 hands the record's intake down and for the same reasons. The member's state
lives in its memory and crosses loads by save points: the member writes each into its
own room, the territory's `state/`, a new file per save point and never one rewritten,
per `weaver-state-PRD` section 4. **At the load, this crate restores**: as root it opens
the chosen save point in the territory's `save-points/` of section 9, the one `restore`
names or the latest published where none is named, close-on-exec in the opening call,
and places it at its fixed number in the member's process at the spawn alone, the way it
places the first door's end, per `weaver-state-Spec` section 2. No path rides the
vector, and the agent, whose worker never holds the descriptor, never reaches the save
point. No save point in the directory is an absent descriptor and no refusal, the member
standing empty and a rebuild from the trace being the offline builder's, per
`weaver-state-Spec` section 3. **At every load, every unload and every `save-point`,
this crate publishes, under the lock**, on the operator's rulings of 2026-10-06 on #1
(the A3.0 items) (items 1, 3 and 7): as root, at the opening of a load's validate step
under the run lock it took first, after the member has stopped at an unload, and at once
at the `save-point` verb under the invocation lock with the run standing, it copies each
finished save point from the member's room into the territory's `save-points/` and never
moves one, because a move keeps the member's uid and the inventory's entry judgment
would refuse the file as wrongly owned. **Every source is a value the member's account
chose, so it is judged before root reads it**, per section 9: this crate holds the
member's room open as a directory, opens each entry beneath that descriptor without
following links, requires a regular file owned by the member's uid that carries the
save-point format and a finished name, a part name being an unacknowledged save point
that is never published, refuses and leaves in place any entry that fails, naming it,
and copies only from the descriptor it judged, so a link or a planted file in the room
cannot make a root step read a path the member chose. **The room is opened through the
territory's descriptor without following a link and listed through its own**, and each
entry opened without blocking, so a FIFO the member makes under a finished name is
refused as no regular file rather than holding the verb (the custody audit's G1 and
G12). **The scan reads only the stamp line** (Codex on #94, round 30): each entry is
judged by its owner, its size against the save point's bound and its first line, read to
at most 4 KiB, and the whole file is read only at its own copy, where it is opened and
judged again in full and its digest checked against its name, the bytes copied being the
bytes judged in that read. **The room holds at most 4096 finished names** (S16, the
operator's ruling of 2026-10-14 on #140; provisional, measured): the listing keeps
finished names alone and stops past the bound, and the scan then refuses
`BoundaryUnverified` naming the room, before any entry is opened, so the entries a
verb's scan opens and reads are bounded whatever the room holds; every other name is
read by the listing as a directory entry and never opened or kept. The number is
provisional, as the trace queue's is, and measured: every scan records the room's
finished-name count in `admin.log`, a `publish` line in the log's form whose outcome is
`the room holds <n> finished names` (or `more than 4096` where it refused), and the
lifecycle verification prints the largest count its run saw before its take-down. So the
scan's reading is bounded by the room's entry count and not by its aggregate size, a
whole image is read only for a file the cap admits, at most one image stands in this
root process's memory, and a file the member changes after the scan is refused. **One
verb publishes at most 32 room files, and copies one only where its size and 64 MiB more
stand free** on the save-points filesystem, this act's elections (the custody audit's
G23); entries go oldest first and the reported one last, and the cap, the space, a
judgment at the copy that fails, a copy that fails and a standing line whose target
differs each stop the verb at the first entry declined rather than skipping it (the #94
survey's S3), answering a deferral, so every file published is older than every file
left for the next verb and the highest ordinal stays the last taken. A room file that
does not open, stat or read at the scan refuses the verb `BoundaryUnverified` naming it,
left out of the order it would be published later above newer files; one that reads and
is no save point is left in place and named, as it can never publish. **What may be
newer state refuses, never passed over** (the #99 area 1 review): a regular file under a
finished name that another uid owns, the room being the member's own, and a stamp line
naming a save-point format this crate does not read, each refuse the verb
`BoundaryUnverified` naming the file. A finished name is 64 lowercase hex characters and
the suffix, the one form the member writes, so an uppercase name is no finished name and
is ignored, never deferred. **A `save-point` whose save point does not publish refuses
`SavePointNotTaken` naming the publication** (the
#94 survey's S12), as the unload names it, the run still open, and so does one whose
report names another run than the one the marker stands open on, its file published as
recovered (S17; 3.0, the `save-point` verb's publication). **A report is accepted only
for the open marker's run**: the worker runs as the agent's uid, so the position and the
ordering a report carries are taken for this run's save point only, and a report of any
other run is a recovered file. **The publication reads
no declaration** (the #94 survey's S8): the member's uid is the account database's by its
derived name and the room is the territory's, so an unload or a `save-point` publishes
whatever the declaration says after the run began, and an agent electing no member has
no room. A leave's own save point so deferred leaves
its unload refusing `SavePointNotTaken` naming the publication, as one that did not
publish does, until later verbs drain the room. **A load whose publication deferred
any entry refuses `BoundaryUnverified`** (Codex on #94, round 30) after publishing what
it published and before it selects, naming the room in `admin.log`: selection would
otherwise restore a save point older than the room's newest, and a later save point
taken from that stale run would carry a higher ordinal than the holdings left in the
room. Each refused load publishes the next oldest entries, so repeated loads drain the
room and the load that finds it drained selects. The copy is written under a
temporary name, root's, grouped to the access group and mode `0640`, the mode set
through the descriptor so the invoking shell's umask narrows nothing, so the operator
and the connector read it and nothing writes it but this crate, its owner and mode
verified through the open file, then renamed to its published name, overwriting
nothing, every step against `save-points/` as opened at section 9's judgment. **The
published copy is read back before its line is written** (#157, on the operator's
ruling of 2026-10-14 for WeaverWeb): after the rename and the directory's sync, the
published name is opened again through `save-points/`'s descriptor and judged as a load
judges it (section 4), which holds its bytes to the digest its name carries, the room's
digest the line will carry. An entry adopted from under the name is judged that same way
by its adoption, which is its read-back. A copy that does not read back is unlinked
through the same descriptor, the directory synced, and the verb stops as a deferral, no
line written and the room's copy standing for the next verb. `admin.log` names which of
three states the removal left (Codex on #158): the name gone, this unlink's or already
(`ENOENT`), and the directory synced, so the next verb publishes afresh; the name gone
and the directory not synced, so the next verb publishes afresh unless a power loss
first brings the name back, which that verb refuses as an entry of other bytes until
the operator removes it; or the unlink failed and the copy stands under its name, and
every later verb refuses on it, as on any entry of other bytes under a published name,
until the operator removes it.
At a load the deferral refuses `BoundaryUnverified`, as any deferral does; a reported
save point so stopped refuses `SavePointNotTaken` naming `published` at the `save-point`
verb and at the unload alike, in the rows 3.0 already gives a publication that did not
land. **What the read-back proves: that the published file's bytes, as the kernel
serves them at its published name, digest to its manifest line; its durability on the
device rests on the syncs below, since a read right after a write is served from the
page cache.** **The published name is computable from the file's own bytes**:
`<YYYYMMDDTHHMMSSZ>-<digest>.save-point`, the time the stamp line's `taken.wall_ns`
rendered in UTC to the second and the digest the file's, which extends the room's name
rule of `weaver-state-Spec` section 3 to the published form, so a renamed file reads as
not the file its name claims. Only then is the member's copy removed, so a publication
cut short leaves the member's copy standing and is retried at the next verb, and one an
unclean stop left behind is published at the next load. **A line already standing for
the room's copy is judged before the copy goes** (Codex on #94, round 9): the copy is
removed only where the line's target stands and digests to the line; a target gone is
recreated beneath the standing line, the line being the record and no second one
appended; a target of other bytes is left with the copy, then the last sound copy, named
in the log, and stops the verb as a deferral (Codex on #94 at 7a25db2), there being no
skip: the copy may be the newest sound state, so a load refuses until the target is
repaired or cleared. **Several entries published by
one verb are ordered recovered first, then reported, and by the member process's own
count within a kind**, the stamp's `taken.ordinal`, which strictly increases within one
member process, before any ordinal is minted (the operator's ruling of 2026-10-08 on
#99): a reported save point was taken last by construction and is minted last. Neither
the clock nor the covered position orders anything, `taken.wall_ns` naming a file and
never ranking it: the clock can step back between two stranded save points, and the
covered position's run is the run of the last landed event, which changes within one
agent run after a restore once its first distillate lands. **Save points of more than
one member process refuse** `BoundaryUnverified`, naming them, and nothing is published,
as do two of one process carrying one count (a reused process id): the room holds one
member process's files, since a load publishes it whole or refuses before a member
stands, so a second process is a room nothing orders. The operator clears the room, and
until then a load refuses as on any deferral. So the latest the manifest names is the
last taken and never a recovered older file the listing happened to yield later. **A
save point the `restore` verb names that no line names enters with the next, highest
ordinal**, as section 4 says, so every later load continues from it until a newer save
point is published: that is intended, a restore meaning "continue from here" (the
operator's ruling of 2026-10-08 on #99). **`files` comes from the stamp of the file
this crate read and never from the report.** Where a report names another list than that
stamp, the publication refuses `BoundaryUnverified` before any line is written, the file
left in the room. **Each publication appends one
line to the manifest**, `save-points.manifest` in the territory's `save-points/`, a file
this crate creates root-owned and mode `0644` and opens for reading and appending. **No
line is ever rewritten, and lines leave it in one way**: the removal at a clean unload
(section 4, the save points kept) writes the lines that stay, each as it stood, to
`.save-points.manifest.partial` in the same directory, root's and mode `0644`, syncs it,
renames it over the manifest and syncs the directory, so a reader sees the old list or
the new one. A manifest whose creation does not finish (its owner, its mode, the
directory's sync, its judgment or its first line failing) is unlinked again with the
directory synced, so the next publication creates it afresh rather than meeting a file
every later publication would refuse (#99, W1), a torn tail alone truncated as below: one JSON object per line carrying `ordinal`, a monotonic integer minted under the
lock as one past the highest line standing; `digest`; `name`, the published name;
`stamp`, the run, sequence, turn and schema digest the stamp line carries; `files`, the
SHA-256 of the list of the agent's files that the stamp names, its format in
`weaver-shell-con-Spec` section 11, absent where it names none and on a line written
before the member existed; `taken`, its
wall clock; `position`, the trace position of the `save_point` event that named it, the
event's own run and sequence as the coordinator loop reported them in its `Left` or
`SavePointTaken` answer beside the position the save point covers, the two runs
differing after a restore until a distillate lands, or
absent where the file was recovered from the room after an unclean stop and no answer
carried it; and `arrived`, one of `leave`, `demand`, `recovered`, or `restore` for a
line the `restore` verb appended for a file it judged; `idle_since` where the save point
counts with another (section 4); and on a restore's line alone
`changes_given_up`, the number of the newest changes file it gave up, absent where none
stood (section 4). **The manifest is this crate's own file and is judged on its
descriptor before a byte is read or written**: opened `O_NOFOLLOW` and close-on-exec,
read-only or append-only,
and judged by `fstat` as a regular file, uid 0, gid 0, mode `0644` exactly, link count
one; anything else refuses `BoundaryUnverified` naming what was found, so a manifest the
operator pre-created or replaced refuses by uid, a second link refuses by count, and a
link never opens. It is created only where no entry stands, exclusively as root at mode
`0644`, and the directory is synced so the entry is durable before its first line. The
directory is root's, read by the access group and written by no one else: the operator
removes a manifest only as root, which fails closed per section 9, and cannot replace
or write one, which refuses. **What is written is durable before what depends on it is written**: the
published copy, root's, is synced after its ownership is set and the directory after the
rename, before the manifest line names the entry; the line is synced before the room's
copy goes; a line a failed write left torn is rolled back to the length the file had,
and a torn last line a power loss left is dropped at the read, named, and truncated by
the next append, so the publication it was for is retried through the adoption of its
target rather than blocking every load; and the marker is synced as a temporary, root's
and mode `0644` set through the descriptor whatever the umask, renamed, and its root
synced, so it survives the loss of power it exists to record.
**Every other file this crate touches at a publication goes the same way**: the room is listed through its own
descriptor for names alone and every entry opened and removed through it; the published
copy is created exclusively under a temporary name, its owner and mode verified on the
open file, and renamed with `RENAME_NOREPLACE`, so an entry anyone put under the
published name refuses the rename rather than being replaced or followed; the marker
stands in the root this crate owns. **A save point past one gibibyte
is not read**, a bound both readers enforce on the operator's ruling of 2026-10-08 on #1,
the member never writing one: in the room one refuses the publication
`BoundaryUnverified` naming it until it is cleared, in the directory it refuses the
selection as a fault and a restore naming it refuses, so no file a member or
an operator wrote is read whole into this crate's memory past that bound. **The
manifest is the record of what is loadable, and the latest is read from it**: the
highest ordinal, whose file must stand under its name and digest to the line's digest or
the load refuses, per section 4, and a file no line names is not loadable. The directory is root's, read by the access group,
so a save point on demand is readable by the operator at once; a save point reaches the
member's holdings only at a load, through the descriptor this crate hands it, the live
`restore` ask being retired (the operator's ruling of 2026-10-08 on #99). **The verbs
`save-point`, `restore` and `force-unload` are the operator contract's**, per section 2,
and the publication itself carries nothing across it.

**The state member keeps a changes file in its room**, on the operator's approval of
2026-12-29, and after a crash lands it over the save point it follows where the load
asks (section 4, `weaver-state-Spec` section 3.1). The changes file is no save point,
and this crate does not publish it. A `Seeding` run writes none.

**The one name left stands under the member's territory, and it is derived
rather than told.** Per the operator's ruling of 2026-08-26 the preload name
is the territory with a fixed leaf, so no value the invocation's input
composes reaches it and the worker's identity cannot reach the directory it
stands in at all. The first door has no name to derive, which retires the
shared-derivation clause that stood here and the G5 authority it named: the
coordinator loop is handed its end in the enter directive and derives nothing. What
`weaver-admin-coordinator-contract`'s standing ground relies on is unchanged,
this crate holding no channel to the member on either end it couriers.

**No exchange carries the name**, which is why it rides the vector: the
member holds no channel on which a path could arrive. `weaver-analysis` learns
the preload name from the operator rather than from this crate, having no seam
with it, which is the same route the operator's own tooling learns any path by.

**The name's directory is the member's own territory, which this crate
prepares before the spawn**, per the standing clause above, so the bind races
nothing into being. This crate binds nothing itself, the member binding the
preload name under its own account, which reaches that directory because that
account owns it, as of 2026-09-15. The door's gate is its credential
judgment, per `weaver-analysis-state-contract`, and the directory's wall is
what keeps the worker's identity from ever reaching the name.

**The two costs the shared directory carried are settled by the ruling, named
so a reader does not hunt for them.** The lifetime coupling dies with the
location, the member's territory outliving the worker, so no cleanup of the
worker's takes a name whose peer is the operator's. The squat defect
closes the same way: the name stands where the agent's uid cannot write, so a
name replaced before the operator dials it is unrepresentable rather than
defended. The act that closed it is this ruling's and not the account act the
earlier form of this clause predicted, which is why the name did not wait on
the account and the account, landing 2026-09-15, changed nothing here.

**Nothing is waited on after the start, because there is no name to watch.**
The ruling retires the pathname wait with the pathname: the pair exists
before the member does, so a load cannot race a bind that no longer happens,
and a member that dies before serving is discovered by the enter's own first
traffic on a closed pair, per `weaver-coordinator-state-contract`'s dead-peer
clause, the leg not standing and never a refused load. **The preload door is
not waited on at all**, its far end being the operator's to dial whenever the
operator dials it.

**The stale preload name is the member's own to clear, and this crate removes nothing.**
It stands after the unload, with no one listening, until the next diagnostic load. The
room is the member's, the member unlinks before binding, which keeps its bind
clean, and this crate holds no reason to touch a directory whose names it no longer
watches, the pathname wait having retired. What made an unconditional removal safe still
holds and now guards the member's own unlink: a second invocation refuses
`InvocationInFlight` at the invocation lock of section 3, a load meeting a live worker
refuses `AgentRunning` at the run lock, which the member itself holds while it lives,
and the member is started only holding the invocation lock and the run lock this load
took, so a name found standing belongs to a run that has ended, the one-member rule of
`weaver-state-PRD` section 4 held by the guard rather than by a check at the name. A
load killed after the member is forked leaves the member holding the run lock, so the
next load refuses `AgentRunning` until an `unload` has ended the member.

**The member retires itself and pid 1 reaps it.** `weaver-state-PRD`
section 4 has the process retiring with each unload while its holdings stand for
the next, and the mechanism is the first door's closure: the worker's channel
closes at unload and the member's serve loop ends with it. A load that fails
before the enter delivers the coordinator loop's end leaves that end with this crate,
whose invocation exits, closing it, and a load that fails after the delivery
ends the same way, section 3's rollback ending the worker and its exit
closing the end the worker took: the member reads either closure as the
first door's end and retires, so an abandoned member is a bounded cost
rather than a resident one, on every path alike.

**This crate observes the child and does not reap it, and the distinction is
load-bearing.** The wait above reads the child's exit only to end early, so a
member that dies before binding does not cost the load the full bound. **Reaping
is pid 1's by reparenting**: this crate is one invocation per verb,
per section 2, and exits when the verb answers, so the member outlives it and is
inherited by pid 1. That is the arrangement the residency needs rather than an
accident of it, a member reaped by its starter being a member that dies with the
verb that started it.

**So this crate takes no stop obligation** and section 3's rollback gains none,
on every exit path: what would be reaped retires on its own and is collected
where every orphan is.

**The record leaves the agent's machine through the service, and the agent never
reaches it**, on the operator's approval of 2026-12-17, which retired the trace door,
its relay, the relay's account and the trace group. The start step opens the record's
intake before it forks the worker (section 5), and the worker receives it in the enter
directive. **A run's lines open with its `run` line and close with its `end` line in
the agent's feed** (`weaver-admin-operator-contract` section 8.5.1), and every run of
the agent, serving, `Seeding` or diagnostic, writes into the same feed while the
service's instance lasts. A reader finds each run's start by its `run` line and the
record's own `load` event after it, as it found the `load` event in the file before.
**The intake's end is the worker's**: the service writes the run's `end` line when the
worker's descriptor closes, at the run's end, clean or not, so no lifetime pipe binds a
second process to the worker's life.

**Worker death is observed, not reported.** The channel's closure is the observation,
per `weaver-organ-channel` section 2, and the run lock's release is the fact `show` and
`unload` read, per section 3. Admin repairs nothing on either, per the charter.

### 6.1 The agent's cgroup (#111)

**Containment is by cgroup** (the operator's ruling of 2026-10-14, recorded on #111).
Leaving systemd (#50, the ruling of 2026-10-03) gave up the kernel-enforced end of every
process of the unit, and two cases escaped what replaced it:
- **The gate dies mid-call.** The shell ran in its own process group, which only a
  living gate signalled, so a shell open at the gate's death ran on with no supervisor
  (#111 as filed).
- **A tool command leaves its process group**, by a new session or a double fork, so the
  gate's group kill never reached it, even with the gate alive.

Every agent runs in a cgroup of its own, and the kernel kills it whole. The worker's
death is covered too: what the worker leaves behind stays inside, and the next run end
kills it. **This section is the one statement of the mechanism.** The documents that
carry a part of it cite it for the mechanism and carry only their own party's part:
`weaver-gate-Spec` sections 2 and 8, `weaver-coordinator-Spec` sections 2.2 and 6,
`weaver-types-Spec` section 4.2, `weaver-admin-coordinator-contract` section 2,
`weaver-coordinator-gate-contract` sections 1, 2, 4, 5 and 6, and
`weaver-admin-operator-contract` sections 2, 3, 4.1 and 5.

**It specifies a host** (the operator's rulings of 2026-10-14 on #111 and of 2026-11-07
on #166): systemd as PID1, answering the transient-unit call on the system bus, and the
agent's cgroup beneath a scope PID1 makes for the operation, delegated, root's and
admitting a child root makes. A container or cgroup-namespace deployment is later work,
tested and built toward then, and this section specifies none of it. **It adds one
transient scope per operation that stands this containment and no unit per agent** (the
operator's ruling of 2026-11-07 on #166): the load and `install-state`, whose `Seeding`
run stands the worker and the state member in the start step's containment (section 4).
systemd never starts or restarts the agent, and stops it only where root stops its
scope. The scope's request is all this section asks of systemd, and a unit per agent
stays later fleet work.

**The agent's cgroup is made beneath a scope of its own that the start step asks PID1
for, so its lifetime is the scope's** (section 6, the lifetime, and the operator's
rulings of 2026-11-07 and 2026-11-09 on #166).
- **Where:** holding both locks, immediately before it makes the agent's cgroup, the
  start step asks PID1 for the transient scope `weaver-<agent>.scope` in the slice
  `weaver.slice`: the call `StartTransientUnit` on `org.freedesktop.systemd1.Manager`,
  in mode `fail`, with the properties `PIDs` (the start step's own pid),
  `Delegate=yes`, `Slice=weaver.slice` and `CollectMode=inactive-or-failed`, so that a
  failed scope never holds the name. The start step moves itself in place, one code
  path (the operator's ruling of 2026-11-09), and is never re-executed under another
  program. How it speaks to PID1 is an open election (section 11).
- **The confirm:** the call answers with a job and not with the move, and the move can
  land before the call returns or after it (measured, below). So the start step reads
  its own cgroup from `/proc/self/cgroup` until that names
  `/weaver.slice/weaver-<agent>.scope`, within the scope bound, and trusts its own
  reading, never the call's answer. It then makes the agent's cgroup as the scope's
  child, `/weaver.slice/weaver-<agent>.scope/weaver-<agent>/`, named for the agent's
  account, by the floor below, which does not change.
- **One path:** every load takes the step, from an operator's shell or from the service's
  unit alike, so the deterministic path is the same for every load of the agent. A load
  the operator wraps in a scope of another name moves out of it, and that scope empties
  and ends. One wrapped in a scope of the agent's own name stands populated at the read
  before the request, and the load refuses `AgentRunning` (the scope already standing).
- **One scope per agent, in a slice of the agents' own** (the operator's ruling of
  2026-11-09): each agent is one process tree under its own uid, and several agents
  share a host, each in its own scope beneath `weaver.slice`. The scope's name is the
  agent's, and PID1 refuses a second unit of that name. The slice is PID1's and root's,
  made on its first use with no unit file, and it outlives its scopes.
- **The scope already standing:** before the request the start step reads the scope's
  path beneath the mount. A scope standing there and populated holds a run's leftovers,
  the run lock being free by then (section 3): the load refuses `AgentRunning`, naming
  its processes, sends no request and kills nothing (I8), and `unload` ends them through
  the record. A scope standing empty is ending: the start step waits within the scope
  bound for PID1 to collect it, and refuses `BoundaryUnverified`, naming it, where it
  still stands at the bound, whether PID1 still holds its unit or left its directory
  behind, which then refuses every load until root removes it (#520). Where the read's
  open found a scope and nothing stands at its path by its `cgroup.events` read, PID1
  having collected it, the scope is absent, and the step goes on to the request: a load
  right after an unload meets that window. Where its path does not read absent by then,
  the opened scope or another directory standing there or the path not opening, and no
  populated reading comes, it is neither, and the load refuses `BoundaryUnverified`,
  naming the read, sends no request and kills nothing.
- **The request refused:** where the move does not read within the scope bound (PID1
  unreachable, the request refused, its job failed, or its helper not started or still
  running past the bound and killed), the load refuses
  `BoundaryUnverified`, naming what the request answered or that no move followed, and
  makes nothing.
- **What it keeps:** the agent lives until `unload`, `force-unload`, root stopping its
  scope, or its own processes ending. The invoker's end, a connector's restart included,
  ends neither the agent nor a start step already in its scope. The service's stop or
  restart ends every loaded agent's run, since it holds each run's record (section 5).
  Sudo relays `SIGTERM` to admin when the invoker's unit stops, and admin ignores it, as
  it ignores every terminating signal from its first instruction (section 2). Root
  stopping the scope ends every process of the agent, an unclean stop whose next load
  resets to the latest save point.
- **The scope's end is its emptiness:** no verb removes a scope. A start step that
  refuses or rolls back exits and leaves the scope empty, and PID1 stops and collects
  it, the empty cgroup beneath it with it (measured, below). A run end empties it the
  same way. An `install-state` takes the same step to the
  same scope, `weaver-<agent>.scope`, under the agent's two locks with no agent loaded
  (D7), and its scope ends by the same rule: once it has reaped its member, removed its
  cgroup and exited, the scope is empty and PID1 collects it, and one it leaves
  standing is the next operation's to read, as a load reads one (the scope already
  standing).
- **The record:** because every later verb runs outside the agent's scope (from an
  operator's shell or from the service's unit), the start step records the agent's
  cgroup's path in `cgroup` in the run directory, root's and `0600`, beside `run.lock`,
  before its first constituent fork (a helper that carries the scope's request forks
  before it, D2). **It is written atomically** (Codex on #161): to a temporary in the
  run directory, synced, renamed over `cgroup`, and the run directory synced, so a
  crash leaves the old record, the new one, or none, never a partial one. A load that
  meets a temporary left behind removes it. **The record holds the cgroup directory's
  identity beside its path** (Codex on #161): the device and inode the loader's `fstat`
  read on the directory it made. **It names the agent's cgroup alone, and nothing new
  for shell-con**: shell-con's cgroup is beneath it, so the run end's kill and
  removal through the record reach shell-con as they reach every other constituent.
  **It names the run the load made it for**, the run
  reference that load minted, so the record says whose cgroup it is. **It says with
  `unmarked` that the run writes no clean-unload marker**, a diagnostic run's (section 4,
  the marker-write rule). A record without the member is a run's that writes one, so a
  record that an earlier admin wrote reads as it was meant. A later verb opens
  the recorded path and compares the identity. **A recorded cgroup absent at its path is
  A0, already removed** (Codex on #161): a `load`, an `unload` or a `force-unload`, the
  verbs whose start step or run end acts on the record, removes the stale record and
  goes on, acting on nothing there, so an admin killed between the cgroup's removal and
  the record's wedges nothing. **Where that removal fails the record stays**: a run end,
  an `unload`'s, a `force-unload`'s or a load's rollback, says so in `admin.log` and
  refuses nothing, and a load's start step refuses `BoundaryUnverified`, naming the
  record, and stands nothing, so a stale record stands until one of the three removes
  it. **`show`, the read-only verb, reads the absent path as A0 and leaves the record**,
  its ladder reading (rung (iv)) writing nothing, as #166's Part B measured on
  2026-11-10. **Only a cgroup present at the path with another device and
  inode refuses `BoundaryUnverified`**, naming both, and the verb acts on nothing, so a
  verb that reaches another cgroup at that path fails closed rather than act on it.
  Every later verb finds the cgroup through that record, never through its own
  `/proc/self/cgroup`. A record that does not read, or that names anything but a
  `weaver-<agent>` directory on the `cgroup2` mount, refuses `BoundaryUnverified`. **The
  start step never needs the record to find its own cgroup** (Codex on #161): the path
  is deterministic, the scope's path and `weaver-<agent>/`, so an admin killed between
  the `mkdir` and the record's write leaves nothing the next load cannot find. The
  record serves the verbs that follow, and the start step reads it only where it names a
  cgroup other than that path.
- **The scope's requirement:** it must be delegated, so that making subgroups beneath
  it is no breach of systemd's rule that one writer manages each cgroup (the operator's
  ruling of 2026-10-14 on #111, Codex on #161), **and root's** (the operator's ruling
  of 2026-10-15, #166's guard): its directory and its `cgroup.procs` owned by root, so
  no account but root can move a process of the agent out of the agent's cgroup, the
  common ancestor of the agent's cgroup and any cgroup outside it being the scope's or
  above. PID1 makes the scope so, in a slice of root's, whoever invoked the load
  (measured, below). The floor still checks it, the guard staying (the operator's
  ruling of 2026-11-07), and a scope that is not refuses `BoundaryUnverified`.
  `weaver-admin-operator-contract` section 2 carries this.
- **The invoker's containment is no longer judged**, the host's root cgroup included:
  the start step has left it before the floor reads anything. What the invoker still
  hands the start step and the agent is its execution context, which no move changes
  (`weaver-admin-operator-contract` section 2).

**The floor: cgroup v2's unified hierarchy at `/sys/fs/cgroup`, a delegated scope of
root's, and `cgroup.kill` (Linux 5.14), checked before and by making the agent's
cgroup** (Codex on #161). The start step, once its own reading names the scope:
- reads a `cgroup2` filesystem at the mount, by `statfs`,
- reads systemd's delegate mark on the scope's cgroup before any `mkdir`, as root:
  the extended attribute `user.delegate` reading `1`, or `trusted.delegate` where
  systemd set that one, both read,
- reads the scope's cgroup and every cgroup above it as root's, before any `mkdir`
  (#166's guard): the scope's directory and the three files systemd delegates with
  it (`cgroup.procs`, `cgroup.threads`, `cgroup.subtree_control`), and each
  ancestor's directory and `cgroup.procs` up to the mount's root, by `fstat` of the
  scope's descriptor, `fstatat` beneath it and `openat` of `..`, since a move needs
  write on the common ancestor's `cgroup.procs`, which can be any of them,
- where `tool-set` elects a tool of shell-con's at a serving load, reads `memory` among
  the scope's `cgroup.controllers`, before any `mkdir` (the memory limit, below),
- makes `weaver-<agent>/` beneath the scope's cgroup, which answers whether the scope
  admits a child that root makes,
- and requires a `cgroup.kill` file in what it made.

The delegate mark is the first question, the scope's ownership the second, and the
`mkdir` the third, with the memory controller asked before it where shell-con is
elected. **Where the mount is not `cgroup2`, the scope's cgroup carries no
delegate mark or is not root's, the `mkdir` fails other than with `EEXIST` (a cgroup
already standing, which the start judges below), or what it made carries no
`cgroup.kill`, the load refuses `BoundaryUnverified`, naming the cgroup and which,
removes what it made, and stands nothing**, failing closed, as the dial does on a
kernel without its pidfd (section 7). An agent with no containment would be an agent
whose tools outlive their calls. **A scope that offers no `memory` controller refuses
the same way, naming it**, where shell-con is elected, before anything of the agent is
made or forked: its programs would run with no limit on their memory.

**The scope bound: 10 seconds for the move to read in `/proc/self/cgroup`, counted from
the request**, and for a scope standing empty to be collected, this Spec's election, a
ceiling stated here once, as the containment bound is below. One deadline, set at the
request, covers the request, the reap of a helper that carries it, and the confirm: the
request carries the bound as its own call timeout, whatever client section 11 elects,
so no client waits on PID1 past it (`busctl`'s own default is 25 seconds), the helper
is reaped before the confirm reads (D2), and the confirm reads until the same deadline.
The start step reads its own cgroup every millisecond, and the wait ends at the move,
so the ceiling costs nothing where PID1 answers. It decides only how long a stalled
PID1, or a hung helper, holds a load before it refuses, and a tighter one would refuse
a load falsely while PID1 is busy, a daemon reload among them. Each wait has its own
bound, so a scope standing empty and then a stalled request hold a load up to twice the
bound, and a hung helper twice its grace beyond, below. **A helper that carries the
request is held to the same deadline by the wall clock** (#522), since its call timeout
does not reach a hang outside the call: an exec that blocks on its filesystem, or a
system bus that accepts the connection and does not complete it. **Its start is inside
the wait**, since a spawn returns only once the helper has exec'd: the helper is
started on a thread of its own, a start not returned by the wait's end below refuses as
a hang does, naming that the helper did not start, a start that fails answers at once,
and a start that returns later, while admin runs, is killed and reaped by the thread
that made it. That thread ends with admin, so a helper still blocked in its exec at
admin's exit outlives it, and where its exec then returns it runs once, its request
naming admin's pid, which no longer lives: the row "the invoker's containment stopped or
killed", P0 or P1, holds for it, and PID1 starts no scope for it. The start step waits
for the helper until 50 milliseconds past
the deadline, the helper's grace, so that where PID1 stalls the call's own timeout,
which counts from the helper's start a little after the deadline was set, answers first
and names the stall. A helper still running at the grace's end is killed and reaped,
and the load refuses `BoundaryUnverified`, naming the bound and what the helper had
said, as the request refused. The helper is admin's own and root's, forked before the
move (D2), so the kill reaches nothing of the agent. Its output is read while it runs,
so a full pipe never holds it, and is collected until its pipes close, no later than
the wait's end or the grace past the helper's own, whichever is later, so a helper that
answers early leaves its pipes the whole wait to close. A pipe still open then, held by
a process the helper started, refuses the load `BoundaryUnverified`, naming it with the
helper's status and what it had said, whatever the helper answered. So a hung helper
holds a load no longer than the bound and twice the grace. **That ceiling holds for a
helper the kill ends**: one in an uninterruptible wait holds the reap until that wait
ends.
**Measured on 2026-11-09** (`docs/project/admin-root-scope-measurement-2026-11-09.md`),
from root stand-in units: the call took 2.6 ms and 3.0 ms, and the move read 3.2 ms
after the call began where it had landed at the return, and at most 9.6 ms after where
it followed it. The scope was root's and `0755`, its three delegated files root's, both
delegate marks `1`, and `weaver.slice` and the mount's root root's, so every input
#166's guard reads passes. A second request of the same name refused while the scope
stood, a request for an exited pid refused and left no unit, the scope outlived its
invoker's stop, and once its last process exited PID1 collected it with an empty child
cgroup beneath it. A caller whose capability bounding set held no `CAP_SYS_ADMIN` was
admitted.

**The layout.** Beneath the agent's cgroup:

```text
weaver-<agent>/      root's; the agent's cgroup
  constituents/      root's: the state member
  worker/            root's directory; its cgroup.procs the agent's account's
    run/             root's: the worker and every organ it forks (the SPU, the classify arm, the gate)
    tools/           root's directory; its cgroup.procs and cgroup.kill the agent's account's: the shell executions
  shell-con/            root's; cgroup.procs shell-con's, cgroup.kill the agent group's
    serve/           root's; cgroup.procs shell-con's: shell-con
    request/         root's; cgroup.procs and cgroup.kill shell-con's (the kill grouped
                     to the agent's group too): the running request
```

**shell-con's cgroup** (`weaver-gate-shell-con-contract` sections 7 and 8.1), made at a
serving load where `tool-set` elects `run_python` or `write_file` (a `Seeding` run makes
none, section 6), sits beside `worker/` and never beneath it, so no kill the agent's
account writes on `worker/` or `tools/` reaches it and no process of the worker can move
into it. **Three things are named `shell-con/`**: the socket folder in the run directory
(section 6), this cgroup, and the folder in the territory (section 9). In this section
`shell-con/` is the cgroup, beneath `weaver-<agent>/`:

- **Every directory is root's, `0755`**, set through its descriptor as the others are.
  shell-con's account owns the `cgroup.procs` of all three, the one write the kernel
  needs to move a child from `serve/` into `request/`, their common ancestor being
  `shell-con/`. It cannot make or remove a cgroup, nor move a process out of
  `shell-con/`, every other `cgroup.procs` being root's or the agent's account's.
- **Two `cgroup.kill` files are given away, and only to write.** `request/cgroup.kill`
  is shell-con's account's and grouped to the agent's group, mode `0660`, so shell-con
  kills each request and the gate can too. `shell-con/cgroup.kill` is root's and grouped
  to the agent's group, mode `0620`, so the gate, which holds that group, ends shell-con
  whole at a loss, and shell-con's account, which does not, cannot. A request is granted
  nothing beneath the cgroup filesystem (contract section 8.2).
- **The limit on memory** is the next paragraphs'.
- **The gate's handle.** The worker opens `shell-con/` `O_DIRECTORY` once at the enter,
  judges it, and hands it to the gate at its fork beside `tools/`'s
  (`weaver-coordinator-Spec` section 2.2). The gate writes `shell-con/cgroup.kill` and
  reads `shell-con/cgroup.events` beneath it at a loss, waiting 10 seconds for
  `populated 0`, and exits unanswered where it cannot contain (`weaver-gate-Spec`
  section 8.2).
- **The worker's kill and wait reach it at the gate's death.** Where the worker reads
  the gate's death while serving, it writes `shell-con/cgroup.kill` beside `tools/`'s
  and waits for both to empty, each a full bound from its own first kill, before it
  closes an open call `Killed { by: fault }`; inside a leave it writes the kill and does
  not wait, as for `tools/` (below). Service ends in both cases, so shell-con is not
  needed again within the load.
- **The run end ends it with the agent's cgroup.** The run end's `SIGTERM` (section 6)
  comes first; its kill of the agent's cgroup reaches `shell-con/` beneath it, and the
  run end removes `request/`, `serve/` and `shell-con/` with the rest. A shell-con that
  will not empty within the bound is the agent's cgroup not emptying, refused as that
  is.

**The limit on shell-con's memory.** Where
shell-con's cgroup is made, and nowhere else, the start step limits what shell-con and
its programs hold together, after the layout and before the record and any fork:

- **It steps aside first.** The kernel enables a controller for the children of a cgroup
  only where that cgroup holds no process, and the start step stands in the scope. So it
  makes a leaf, `start/`, beneath the scope beside `weaver-<agent>/`, and writes its own
  pid to `start/cgroup.procs`. It cannot move back while the controller is enabled, so
  `start/` stands, empty once the start step has exited, until the run end or the
  scope's collection removes it.
- **It enables `memory`** by writing `+memory` to `cgroup.subtree_control` of the scope,
  of `weaver-<agent>/` and of `shell-con/`, and reads each back. The other cgroups
  beneath `weaver-<agent>/` are offered the controller with them and are given no limit.
- **Two limits.** `shell-con/memory.max` is `memory-bytes` as resolved
  (`weaver-types-Spec` section 2), and `shell-con/request/memory.max` is 256 MiB less,
  which leaves shell-con its room. Both get `memory.swap.max` 0, and
  `request/memory.oom.group` is 1, so a request is ended whole and shell-con is not.
  Each is read back, a `memory.max` in the whole pages the kernel keeps.
- **The files the controller brings are root's**, made by the kernel as the enabling
  writer's, and the start step gives none of them away: `memory.max`,
  `memory.swap.max` and `memory.oom.group` are `0644` and `memory.events` is `0444`.
  shell-con's account reads `request/memory.events` and writes none of them.
- **A step, a write or a read back that fails refuses `BoundaryUnverified`**, naming the
  file, removes what the start made and stands nothing.

**Where shell-con is not elected the layout is unchanged**: no `start/`, the start step
stays in the scope, and no controller is enabled. A `Seeding` run is one of these.

**What meets `start/`.** The scope's populated reading and its holders' scan read the
whole subtree, so a process in `start/` counts as one in the scope does: the scope
standing and populated refuses `AgentRunning`, and the holder scan excludes the asking
process by its pid. The record, the run end's kill and wait, `show` and the gate's and
the worker's handles act on `weaver-<agent>/` and beneath, which `start/` is not. PID1
collects an emptied scope with its empty children.

- **Every directory is root's, and three files are the agent's account's**:
  `worker/cgroup.procs`, `tools/cgroup.procs` and `tools/cgroup.kill`. That is exactly
  what the gate's move of a shell into `tools/`, and the gate's and the worker's kill of
  `tools/`, need: the kernel allows a migration to a writer of both the destination's
  `cgroup.procs` and the common ancestor's, here `worker/`'s. Owning no directory, the
  agent's account can neither make nor remove a cgroup, nor change any other interface
  file (`cgroup.type`, `cgroup.subtree_control`, `run/cgroup.procs`, `run/cgroup.kill`).
- **Every directory is `0755`, set through its descriptor after its `mkdir`** (Codex on
  #161): `mkdir` applies the invoking process's umask, so under a root umask of `077` a
  directory would come out `0700` and the agent's account could not reach its three files.
  The start step opens each directory it made `O_DIRECTORY` and sets its mode by
  `fchmod`, whatever the umask, never by path. `0755` because the agent's account
  needs search on `weaver-<agent>/` and `worker/` to reach `worker/cgroup.procs` and
  `tools/`, and read on `tools/` for the worker's `O_DIRECTORY` open of it and for its
  `cgroup.events`, while write stays root's. `0711` would serve the search but not the
  worker's open of `tools/`, and one mode for every directory keeps the judgment one.
  Nothing
  they let the agent's account read is secret: the pids `show` already prints. The three
  delegated files keep the mode the kernel gives them, writable by their owner.
- **The member sits outside `worker/`**, under its own account, in root's
  `constituents/`. `cgroup.kill` signals without a per-process permission check, so a
  kill the agent's account could write over it would be a kill over state's store. No
  file of `constituents/` is the agent's.
- **Processes are placed only in leaves**, `constituents/`, `run/` and `tools/`, and,
  where shell-con is elected, the shell-con cgroup's `serve/` and `request/`. The
  agent's account can still move one of its processes into `worker/` itself (C1's first
  exception, below). Where shell-con is elected the memory controller is enabled on the
  scope, `weaver-<agent>/` and `shell-con/` (above), so cgroup v2's rule against
  processes in an inner cgroup binds those three: none holds a process, and a move into
  one fails.
- **Root places every constituent itself, shell-con among them.** The start step
  makes the cgroups, sets the delegated files' owners and writes the record before it
  forks any constituent, holding both
  locks (section 3, the order within a load). Each constituent is placed by its own
  child writing `0` to its leaf's `cgroup.procs`, through a descriptor opened before the
  fork, after the fork and before the privilege drop and the exec. So no constituent
  runs an instruction of its own outside the agent's cgroup, and every fork after
  inherits its parent's cgroup.
- **Each shell's child moves itself into `tools/` before its exec** (`weaver-gate-Spec`
  section 8): in its `pre_exec`, before anything else, it writes `0` to
  `tools/cgroup.procs`, opened by `openat` beneath a descriptor of `tools/` the worker
  opens once at the enter and hands the gate at its fork, at descriptor 4
  (`weaver-coordinator-Spec` section 2.2), never re-resolved by path. A worker that cannot
  open it stands no gate, and the load refuses. The child runs only the gate's own code
  until the move, and the gate's spawn returns only once the child has exec'd, so no
  instant exists in which a tool's instruction runs outside `tools/`, or in which the
  gate or the worker could kill `tools/` and read it empty with the child still outside.
  A gate that dies takes the shell with it, by the parent-death signal, which the shell's
  child arms once it runs in the shell's SELinux domain (section 12.3). What the shell
  started itself has no such signal, and the worker kills `tools/` whole when it reads
  the gate's death. Where the worker dies with the gate, what the shell started may stand
  in `tools/` until an `unload`, and no load begins beside it.

**Who does what, and when.**

- **The gate**, at each execution (`weaver-gate-Spec` section 8):
  - The shell's child moves itself into `tools/` before its exec.
  - At every end the gate writes `tools/cgroup.kill`, then waits for
    `tools/cgroup.events` to read `populated 0`, then signals the shell's leader by its
    pid and reaps it within the bound before it answers (Codex on #167): the leader, as
    the agent's account, may have moved itself out of `tools/`, where the kill does not
    reach it, and an unbounded reap would hold the gate. It is the gate's own unreaped
    child, so its pid cannot have been reused. Every end means the
    shell's exit, the clock, a cancel, an interrupt and the channel's closure.
  - The kill replaces the process-group signal: it reaches a command that left its group
    or its session, and leaves nothing holding the pipes.
  - Executions are serial (`weaver-gate-Spec` section 8), so `tools/` holds one
    execution's processes at a time, and one leaf killed at every end is a per-execution
    cgroup without the cost of making and removing one per call.
  - **A gate that cannot contain an execution never answers it** (Codex on #161). A
    write to `tools/cgroup.kill` that fails, or a `tools/` not empty within the bound,
    makes the gate exit with the execution unanswered, so the coordinator loop meets the
    gate's death and closes the execution `Killed { by: fault }`, the worker's kill and
    wait following its bullet below. An answer the gate sent would let the coordinator
    loop advance the turn before it heard the gate's end, with the command still
    running.
- **The worker**:
  - **While serving**, when it reads the gate's death (the channel's closure, `weaver-organ-channel`
    section 2), it writes `tools/cgroup.kill` and waits for it to empty before it closes
    an open execution `Killed { by: fault }` (`weaver-coordinator-Spec` section 2.2). **It
    waits a full bound from its own first kill** (below): it cannot tell whether the dead
    gate delivered a kill first, and nothing on the seam says, so it never assumes one.
    Its kill is idempotent, and a kill the gate delivered only makes the wait shorter. Past the
    bound it closes the execution all the same, closes the turn in flight
    `Stopped { reason: fault }`, and ends service.
  - **Inside a leave nothing waits on `tools/`** (Codex on #161). Where the gate's death
    comes during a leave, a forced leave's reap past the lower's bound among them, and at
    the worker's unwind before it answers `Left`, the worker writes its kill, or makes its
    pinned fallback's one pass (below), and does not wait or repeat. It closes an open
    call `Killed { by: fault }` at once, its `fault`'s account naming a failed
    containment where both the write and that pass fail, and the leave goes on (the
    organ-death table's (A)). The run end's kill and the containment bound hold what
    remains, so the leave's bounds and section 3's totals do not move. After every
    answered execution `tools/` is already empty, so the unwind's kill is a last sweep.
  - **Where its write of `tools/cgroup.kill` fails**, from T1 or T2, no kill was
    delivered by it, so the worker falls back to signalling each pid it reads from `tools/cgroup.procs`, every
    one under its own account, and repeats within the bound until `tools/` empties
    (Codex on #161). **Each pid is pinned before it is signalled**, as section 3 pins the
    run lock's holders: `pidfd_open` on it, then a read of `/proc/<pid>/cgroup` after
    that open confirming the process still stands in `tools/`, then `SIGKILL` by
    `pidfd_send_signal` through the pidfd. A pid reused since the read is then never
    signalled, a reused pid standing outside `tools/`. A pid that fails any step is
    skipped, and the next rescan finds what remains. `pidfd_open` (Linux 5.3) and
    `pidfd_send_signal` (5.1) sit beneath the floor. **Where the write and the fallback both
    fail**, it closes the execution `Killed { by: fault }` and ends service, its `fault`
    (the existing `OrganDeathObserved` case, the gate's death) carrying in its account
    that the execution's containment failed and the kill was not delivered. The record
    then says what happened, and admin's run end, as root, holds the rest. No new fault
    case is added.
  - **"Closed" past the bound means the kill was delivered and the execution can do no
    further work, not that every process of it has exited** (Codex on #161): once `cgroup.kill` has delivered `SIGKILL`, a process
    executes no further instruction of its own and ends when its system call returns.
    So `Killed { by: fault }`, its outcome indeterminate, is the truthful record, and no
    turn follows it, service having ended. The run end's kill and its own bound hold
    what remains, and past that bound the run end refuses `WorkerWouldNotExit`.
  - The worker cannot kill its own cgroup, being inside it.
- **Admin's run end is the conclusion's**, under the invocation lock (section 3, the
  conclusion):
  - **Where:** `unload`'s conclusion, `force-unload`'s, a joined force's conclusion after
    its escalation, the rollback's, and `unload` or `force-unload` over an ended run
    (S0d).
  - **When:** once the run lock is free, so the member has ended on its
    own and no constituent is cut short mid-write.
  - **Ownership is the record's, never the marker's** (Codex on #161): a run end ends
    only the cgroup its record names as made for the run being concluded, judged by the
    record's run and identity. A conclusion whose run the record does not name, a load
    having taken the lock between and made its own, leaves that cgroup alone, whatever
    the marker says. Section 4's marker-write rule governs publication and the marker's
    own write alone. **A rollback always runs the end of the cgroup its own load made**,
    whatever the marker says: a load that rolls back before its `load` event leaves the
    previous run's marker standing, and the cgroup and its record are still this
    load's. **The rollback alone writes its marker before its run end**: its marker
    says what the trace holds (section 3, the rollback), not what is contained, so a
    run end that refuses leaves it written. An escalation that leaves the run lock
    held runs no run end, the cgroup and its record left for the next `unload`, and
    the rollback refuses `WorkerWouldNotExit`. **An escalation's conclusion ends the
    run its record names**, whatever the marker names: what the escalation ended is
    whatever held the run lock, and a load killed between its record and its marker
    leaves the marker on an earlier run. An `unload` or `force-unload` over an ended
    run (S0d) concludes the run its record names.
  - **Never lock-free:** the escalation's lock-free phase ends the run lock's holders
    and never writes a cgroup.
  - **shell-con's signal** (section 6, on the operator's approval of 2026-12-21), at
    `unload`'s conclusion of a run whose graceful leave answered `Left` with `forced`
    false, before the kill and where shell-con's cgroup stands. The kind the leave
    ended in decides (I2), not the verb `admin.log` names, since a forced leave's
    conclusion is logged as `unload`'s, nor the directive alone, since a graceful leave
    can turn forced:
    - **The target:** the run end reads `shell-con/serve/cgroup.procs` beneath the
      agent's cgroup, opened as the kill's files are, after the record's judgment. It
      pins each pid it lists by `pidfd_open`, reads `serve/` again, and signals
      `SIGTERM` by `pidfd_send_signal` only to a pinned pid still listed there, the
      escalation's pinned signal (section 3). After `Left` the gate is lowered and no
      request runs, so `serve/` holds shell-con alone. A pid that is gone when it is
      pinned or read again is skipped, and nothing is refused. No record file is added.
    - **The grace:** the run end then waits on `shell-con/cgroup.events` for `populated
      0`, up to 15 seconds, shell-con's own containment bound (`weaver-shell-con-Spec`),
      so shell-con ending a request is not cut short. Where `serve/` listed no pid,
      nothing was signalled and no grace is waited.
    - **Whatever the wait met, the kill follows**, below. A shell-con still standing at
      the grace's end is said in `admin.log` with its pids and refuses nothing: the kill
      contains it.
    - **The other ends send no signal:** `force-unload`, its forced leave answered
      `Left` included, a joined force's conclusion, a rollback and a run end over an
      ended run (S0d) take the kill alone.
  - **The kill and the removal:** admin writes `cgroup.kill` on `weaver-<agent>/` and
    waits for it to empty. It then removes `run/`, `tools/`, `worker/`, `constituents/`,
    the shell-con cgroup's `request/`, `serve/` and `shell-con/` where they stand, and
    `weaver-<agent>/`, deepest first, an `ENOENT` read as removed, then the scope's
    `start/` where it stands, then the record, then the run directory's `commands/`,
    `shell-con/` and `card-cache/` where they stand (#29, section 6), and only then
    publishes, writes the marker and prints. **The removal of `start/` refuses
    nothing**: a rollback's own start step may still stand in it, and it goes with the
    scope.
  - **The record:** a kill that found processes still standing is said in `admin.log`
    with their pids, the one record that something of the run outlived its leave.
  - **Its failures.** A write of `cgroup.kill` that fails falls back, as root, to the
    worker's pinned signal of each pid read from the agent's cgroup and its descendants,
    repeated within the containment bound. A cgroup that does not empty within the bound,
    or whose kill and fallback both fail, refuses `WorkerWouldNotExit`, naming the pids.
    A removal that fails other than with `ENOENT` refuses `BoundaryUnverified`, naming the
    cgroup, its record left for the next `unload`. Past either, nothing is published, no
    marker is written and no state answered, and the next `unload` concludes the run. A
    removal of the record that fails, the cgroup already gone, is said in `admin.log`
    and refuses nothing: the next `load`, `unload` or `force-unload` reads the absent
    path as A0 and removes the record, or leaves the record where that removal fails, a
    run end saying so in `admin.log` and a load's start step refusing
    `BoundaryUnverified`, and `show` reads A0 and leaves it.
- **Admin's start:**
  - **A cgroup already standing**, at the deterministic path (its `mkdir` meeting
    `EEXIST`) or where a record names one: root's and empty (`populated 0`), it is A1,
    and is removed with any record and made afresh. An A1 that a crash, or an
    invocation that died inside its removal, leaves beneath the scope goes with the
    scope when PID1 collects it, before the start step reads (the deterministic path,
    below). One that is not root's refuses `BoundaryUnverified`, naming it.
  - **A populated cgroup with the run lock free** (the run's leftovers after a crash):
    the load refuses `AgentRunning`, naming the processes, and kills nothing, a load
    never ending a run (I8). `unload` and `force-unload` end it by the run end.
  - **The deterministic path is the scope's**, the same for every load of the agent.
    An empty cgroup a crash left there goes with its scope when PID1 collects it, the
    start step waiting for that before its request (the scope already standing, above).
    A scope directory PID1 leaves behind with one inside refuses every load at the scope
    bound until root removes it (#520), so the start step never meets this bullet's
    first case at the deterministic path.
  - **Its failures.** A `fchmod`, a setting of the three files' owner, or the record's
    write that fails refuses `BoundaryUnverified`, naming it, removes what the start made,
    and stands nothing. A constituent's own write of `0` to its leaf's `cgroup.procs`
    that fails ends that child before its exec, so it never runs outside the agent's
    cgroup, and the load refuses and rolls back as for any constituent that does not
    stand (section 6). A worker that cannot open or judge `tools/` stands no gate, as
    the gate's bullet says.
- **A shell's spawn that fails, its child's move into `tools/` included,** is the
  machinery's: the child ends before its exec, no shell ran and nothing is in `tools/`,
  so the gate answers `Errored` (`weaver-coordinator-gate-contract` section 2), never a
  containment failure.

**The containment bound: 30 seconds for `populated 0` after a `cgroup.kill`**, this
Spec's election, provisional and measured like section 6's, and stated here once. **A
read of `cgroup.events` that fails is read as not yet empty**, by the gate, the worker
and the run end alike, so the wait runs to the bound and ends as a populated cgroup's
does. **At the run end alone, a cgroup gone from its recorded path has emptied**: the
kernel removes only a cgroup with no process and no child, and PID1's collection of the
agent's emptied scope removes the agent's cgroup with it (the scope's end), so the read
of a removed cgroup fails, `ENOENT` or `ENODEV`, and a run end's wait or fallback that
then meets the path absent, or another directory there, reads the cgroup as emptied and
goes on to the removal, which reads `ENOENT` as removed. A path that does not open for
any other reason is not gone. **At the start step a failed read is read as neither
empty nor populated** (#521), the scope step's shape: the cgroup table's start rows for
no populated reading say what follows, and a failed read never refuses `AgentRunning`.
**Each waiter waits the bound from its own first kill** (Codex on #161): the gate from its
kill, and the worker, on the gate's death, from its own, since it cannot know whether
the gate's kill was delivered. An execution's kill fires at the caller's number, and
**its exchange completes within that number plus this bound, or plus twice it where the
gate dies during its own wait** (`weaver-coordinator-gate-contract` section 2):

| Path | Who waits | The exchange completes within |
|---|---|---|
| the gate's kill delivered, `tools/` empties | the gate | the caller's number plus at most the bound, answered by the gate |
| the gate's kill delivered, `tools/` not empty within the bound | the gate, the bound whole, then the worker, a bound whole from its own kill | the caller's number plus twice the bound: the gate exits unanswered at its bound, then the worker kills again, waits, closes the execution `Killed { by: fault }`, and ends service where `tools/` is still populated |
| the gate's write failed, no kill delivered | the worker, the bound whole from its own first kill | the caller's number plus the bound: the gate exits at once, the worker's write or its pidfd-pinned fallback delivers the first kill |
| the gate crashed mid-execution, no kill delivered | the worker, the bound whole from its own first kill | at most the caller's number plus the bound, the crash coming before the clock |
| the gate's kill delivered, then the gate crashed during its wait | the gate, part of the bound, then the worker, a bound whole from its own kill | at most the caller's number plus twice the bound: the worker cannot tell this from a crash before any kill, and its own kill and wait hold the rest |
| a forced leave's reap past the lower's bound | the gate until the reap, then no one: the worker kills and does not wait | the forced leave's own bounds (section 3), never the containment bound: the call is closed `Killed { by: fault }` at the reap, the run end's kill and bound holding what remains |

**A forced leave does not wait it out**: the lower's bound (`weaver-coordinator-Spec`
section 6, `LOWER_BOUND_MS`) runs from the interrupt and does not wait on the
interrupted execution's end, and past it the gate is reaped as at its death, by
`SIGKILL` and then its reaping, so no wait of the gate's own on its containment holds
the reap. A forced leave whose interrupted execution's
`tools/` does not empty within that bound records the call `Killed { by: fault }`,
indeterminate and never re-run automatically, the gate being reaped as at its death, and
the worker's kill and the run end still hold its processes. A forced leave stops work
promptly, so the leave's bounds and section 3's totals do not move. A killed process stays counted
until its exit has released its files and memory, and an SPU's device context is among
them, which can take seconds. A process in an uninterruptible sleep can hold it longer.
- **At the gate:** a `tools/` still populated past the bound makes the gate exit with
  the execution unanswered.
  The coordinator loop then reads a gate's death as it reads any other
  (`weaver-coordinator-gate-contract` section 5), and the worker's kill and the run end hold
  what remains.
- **At the worker: past the bound, the worker ends service** (the operator's ruling of
  2026-10-14, on #161), as an organ death the record cannot hold ends it
  (`weaver-coordinator-Spec` section 4, a latched record). It unwinds and never serves on
  with `tools/` populated, and the run end's kill and its own bound hold what remains.
- **At admin:** past the bound, admin refuses `WorkerWouldNotExit`, naming the pids, and
  answers no state, the cgroup and its record left for the next `unload`. An agent
  reported unloaded while any process of it still runs is the report this crate never
  makes (section 3).

**The scope's state table.** One per agent, for the agent's scope (`P`), with the
events each actor may cause. It composes with the agent's cgroup's table below, which
it does not change: A2, A3 and A4 stand only in P3, and an A1 the cgroup's table leaves
with nothing else in the scope becomes A0 with a stale record once PID1 collects the
scope.

| State | Meaning |
|---|---|
| P0 | no unit `weaver-<agent>.scope` in PID1 and no directory at `/weaver.slice/weaver-<agent>.scope` |
| P1 | requested: the start step has sent the request, and its own cgroup still names the invoker's containment |
| P2 | holding the start step: the scope stands, delegated and root's, and the start step's own reading names it. The agent's cgroup beneath it is A0 or the start step's own A1 |
| P3 | holding a run or its leftovers: the agent's cgroup beneath it is A2, A3 or A4 |
| P4 | ending: the scope holds no process, and PID1 is stopping and collecting it |

| Actor and event | From | To | What it does |
|---|---|---|---|
| admin's start step, the scope's path absent | P0 | P0 | goes on to the request |
| admin's start step, the scope standing and populated | P3 | P3 | refuses `AgentRunning`, naming the processes, sends no request and kills nothing (I8). It is reached only with the run lock free (section 3), so the agent's cgroup is A3 |
| admin's start step, the scope standing and empty | P4 | P0, then the request | waits within the scope bound for PID1 to collect it. Still standing at the bound, it refuses `BoundaryUnverified`, naming it, and a directory PID1 left behind stands until root removes it (#520) |
| admin's start step, nothing standing at the scope's path by its `cgroup.events` read | P4 | P0 | reads it absent, PID1 having collected it since the open, and goes on to the request |
| admin's start step, no populated reading and the scope's path not reading absent by then: the opened scope or another directory there, or the path not opening | not known (P1 to P4, or a path that does not open) | as found | refuses `BoundaryUnverified`, naming the read, sends no request and kills nothing |
| admin's start step, the request | P0 | P1 | asks PID1 for the scope, holding its own pid |
| PID1, the start job | P1 | P2 | makes the scope's cgroup in `weaver.slice`, marks it delegated and moves the start step into it |
| admin's start step, its own reading naming the scope within the bound | P2 | P2 | the floor and the agent's cgroup, unchanged (A0, then A1) |
| admin's start step, the request refused or the bound expiring with no move read | P1 | P0, or P4 then P0 where a move lands after the bound | refuses `BoundaryUnverified`, naming what the request answered or that no move followed, and makes nothing |
| admin's start step, the floor or a later step refusing, then its exit | P2 | P4, then P0 | removes what it made, or rolls back, as the cgroup's table says. Its exit empties the scope |
| admin's start step, the constituents placed, its answer given, its exit | P2 | P3 | the agent's cgroup is A2 |
| the invoker's containment stopped or killed | P0 or P1 | P0 | the start step dies with it, having made nothing. A start job left for a dead pid fails, and PID1 starts no scope with no live process (measured) |
| the invoker's containment stopped or killed | P2 or P3 | unchanged | a start step still running runs on in the scope (measured). Its parent sudo ends and its answer may go unread, and it records its outcome in `admin.log` (`weaver-admin-operator-contract` section 3) |
| root stops the scope | P2 | P4, then P0 | the start step is killed. The empty `weaver-<agent>/` goes with the scope, and a record left names an absent path, A0, which `show` reads and leaves and the next `load`, `unload` or `force-unload` removes, or leaves it where that removal fails, a run end saying so in `admin.log` and a load's start step refusing `BoundaryUnverified` |
| root stops the scope | P3 | P4, then P0 | every process of the agent ends, an unclean stop. The record stays: `show` reads A0 and leaves it, the next `load`, `unload` or `force-unload` reads A0 and removes it, or leaves it where that removal fails, a run end saying so in `admin.log` and a load's start step refusing `BoundaryUnverified`, and the next load that stands resets to the latest save point |
| `unload` or `force-unload`, the run end | P3 | P4, then P0 | kills and removes the agent's cgroup through the record, as the cgroup's table says. PID1 collects the emptied scope, so a wait that meets the cgroup gone from its path reads it as emptied (the containment bound), a removal that meets `ENOENT` after PID1's trim reads as removed, and a cgroup or scope already absent when the run end opens it is A0 |
| the agent's processes all ending, no verb | P3 | P4, then P0 | the record is stale, its path absent, A0: `show` reads A0 and leaves the record, and the next `load`, `unload` or `force-unload` reads A0 and removes it, or leaves it where that removal fails, a run end saying so in `admin.log` and a load's start step refusing `BoundaryUnverified` |
| the agent's account writes a `cgroup.procs` | P3 | unchanged | it moves a process within `worker/` only (C1's first exception). Leaving the scope needs a write to a file of root's (C2) |
| another account, a connector's among them, writes a `cgroup.procs` of the scope or the slice | P3 | unchanged | refused `EACCES`: neither file is its |

**The scope's invariants**, each held where the table says:

| # | Invariant | Held by |
|---|---|---|
| D1 | **The start step makes no cgroup until its own reading names the scope it asked for.** The call's answer is never read as the move. | the confirm |
| D2 | **No process of the agent runs outside `weaver-<agent>/`**, so C4 does not change. The start step forks nothing of the agent before the agent's cgroup exists. A helper that carries the request, where the election of section 11 elects one, is admin's own and root's, forked before the move and so left in the invoker's containment, and the start step reaps it before it reads for the move. The request carries the scope bound as its own call timeout, so one deadline covers the request, the reap and the confirm, and the wall clock holds the helper to it, its start inside the same wait, a helper still running the helper's grace past it killed and reaped (the scope bound, #522). | the order within a load (section 3), and the scope bound |
| D3 | **On every path, the agent's cgroup and every cgroup above it to the mount's root are root's**, and the floor checks it. | PID1's scope, and #166's guard |
| D4 | **The scope's end is its emptiness.** No verb removes a scope, and no refused or killed start step leaves one standing past its own exit. | PID1's collection (`CollectMode=inactive-or-failed`) |
| D5 | **One path.** A load from an operator's shell and one from the service's unit take the same step to the same deterministic path, and a scope of another name the operator wraps a load in changes nothing. | the scope step |
| D6 | **The agent ends only by `unload`, `force-unload`, root stopping its scope, or its own processes ending.** The invoker's end ends neither the agent nor a start step already moved, save the service's stop or restart, which ends the agent's run because it holds the run's record (section 5). Sudo relays `SIGTERM` to its child when the invoker's unit stops, and the start step ignores it from its first instruction (section 2). | the scope, outside every invoker's containment, and section 2's ignored signals |
| D7 | **At most one scope per agent.** The name is the agent's, PID1 refuses a second unit of that name, and the agent's locks order the start steps. | PID1, and section 3's locks |

**The state table.** One per agent, for the agent's cgroup (`A`) and its `tools/` leaf
(`T`), with the events each actor may cause.

| State | Meaning |
|---|---|
| A0 | absent at the deterministic path, whatever the record: a stale record is a sub-case, which the next `load`, `unload` or `force-unload` removes where its removal succeeds and `show` leaves |
| A1 | standing, empty, no run: the start step's own before its first constituent fork, a run's after its last process ended and before its run end, a crash's after nothing of it ran on, or an invocation's that died inside its removal |
| A2 | populated, the run lock held: a run stands |
| A3 | populated, the run lock free: a run's leftovers after a crash |
| A4 | killed, not yet empty: inside a run end's bound |
| T0 | `tools/` empty |
| T1 | one execution's processes in `tools/` |
| T2 | `tools/` killed, not yet empty: inside the gate's or the worker's bound |

| Actor and event | From | To | What it does |
|---|---|---|---|
| admin's start step, the scope's cgroup undelegated (no `user.delegate` or `trusted.delegate` mark) | any | unchanged | refuses `BoundaryUnverified`, naming the cgroup and that it is not delegated, before any `mkdir` |
| admin's start step, the scope's cgroup, a file systemd delegates with it, or any cgroup above it not root's (#166's guard) | any | unchanged | refuses `BoundaryUnverified`, naming the cgroup and that it is not root's, before any `mkdir` |
| admin's start step, the floor missing (no `cgroup2`, the `mkdir` refused, no `cgroup.kill` in what it made) | any | unchanged | refuses `BoundaryUnverified`, removing what it made |
| admin's start step | A0 | A1, then A2 | makes the cgroups and the record, sets the three files' owner, places the member and the worker |
| admin's start step, shell-con elected, the scope offering no `memory` controller | any | unchanged | refuses `BoundaryUnverified`, naming the controller, before any `mkdir` |
| admin's start step, shell-con elected, the step aside, an enable, a limit's write or its read back failing | A0 or A1, the start's own A1 once made | A0 | refuses `BoundaryUnverified`, naming the file, removes what it made and stands nothing |
| admin's start step | A1 | A0, then as above | removes it and its record and makes it afresh |
| admin's start step | A3 | A3 | refuses `AgentRunning`, naming the processes, and kills nothing (I8) |
| admin's start step, the agent's cgroup at its path or the recorded one giving no populated reading, and its path reading absent by then | A0 | as from A0 | reads it absent, removed since its open, and goes on as from A0, a record naming it stale and removed before the `mkdir` |
| admin's start step, the agent's cgroup at its path or the recorded one giving no populated reading, and its path not reading absent by then: the opened cgroup or another directory there, or the path not opening | not known (A1 to A4, or a path that does not open) | unchanged | refuses `BoundaryUnverified`, naming the read and the cgroup, before leftovers are judged, as a cgroup not root's does, and kills nothing (#521) |
| admin's start step | A2 or A4 | unchanged | refuses `AgentRunning` at the run lock, before the cgroup is looked at (section 3). A4 with the lock free refuses `AgentRunning` as A3 does |
| the gate, an execution opened | T0 | T1 | the shell's child moves itself into `tools/` before its exec, and the spawn returns once it has exec'd |
| the gate, the execution's end (exit, clock, cancel, interrupt, closure) | T1 | T2, then T0 | `tools/cgroup.kill`, the wait, then `SIGKILL` to the shell's leader by its pid and its reap within the bound, then the answer. The leader alone is signalled directly, since it may have moved itself out of `tools/` (C1's first exception) where the kill does not reach it; a leader not reaped within the bound is an execution not contained. Its own escapers stay C1's exception, held by C2 |
| the gate, its write of `tools/cgroup.kill` failing | T1 | T1 | no kill was delivered: the gate exits with the execution unanswered, the gate's death below, and the worker's kill, or its fallback, ends it |
| the gate, `tools/` not empty within the bound after a delivered kill | T1, then T2 once its kill is delivered | T2 | the gate exits with the execution unanswered: the gate's death below |
| the gate dies, while serving | T0, T1 or T2 | T2, then T0 | the worker kills `tools/`, waits a full bound from its own kill, and closes an open execution `Killed { by: fault }` |
| the gate dies inside a leave, a forced leave's reap past the lower's bound among them | T0, T1 or T2 | T2 | the worker writes its kill, or makes its fallback's one pass, and does not wait: it closes the call `Killed { by: fault }` at once, and the leave goes on. The run end's kill and bound hold the rest |
| the gate dies inside a leave, the write and the one pass both failing | T0, T1 or T2 | T1 or T2 | the worker closes the call `Killed { by: fault }`, its `fault`'s account naming the failed containment, and the leave goes on. The run end holds the rest |
| the worker, while serving, `tools/` not empty within the bound | T0, T1 or T2, then T2 once its kill is delivered | T2 | the worker ends service and unwinds, never serving on: the run end holds what remains |
| the worker, while serving, its write of `tools/cgroup.kill` failing | T0, T1 or T2 | T1 or T2, then T2 by the fallback's kills, then T0 | no kill was delivered by the write, so the worker pins each pid in `tools/cgroup.procs` by a pidfd, confirms it still stands in `tools/`, and sends `SIGKILL` through the pidfd, repeating within the bound |
| the worker, while serving, the write and the fallback both failing | T0, T1 or T2 | T1 or T2 | the worker closes the execution `Killed { by: fault }`, its `fault`'s account naming that containment failed and the kill was not delivered, and ends service: the run end holds what remains |
| the worker's unwind (the leave, graceful or forced) | T0, T1 or T2 | T0, or as left | the worker writes its kill on `tools/`, or makes its fallback's one pass, and does not wait, before `Left`. The run end holds what remains |
| the worker's unwind, the write and its one pass both failing | T0, T1 or T2 | as left | `Left` is answered all the same, the fault `tools_containment_undelivered` naming the failed containment (the gate's death's own fault instead where the gate died at the lower), and the run end holds the rest |
| the worker dies | A2 | A2, then A3 or A1 once the member ends | the organs die by their death signal (`weaver-coordinator-Spec` section 2.2), and `tools/` keeps what it held, contained |
| the member dies | A2 | A2 | nothing of the cgroup changes |
| the run's constituents all end, after a leave or a death | A2 | A1 where nothing of the agent is left, else A3 | the run lock frees. The organs end by their death signal, and `tools/` is left as the worker left it |
| admin's run end (a conclusion under the invocation lock) | A3, A1, or A4 left by an earlier run end, once the run lock frees | A4 (where populated), then A0 | `cgroup.kill` on the agent's cgroup, re-issued where A4 was left (it is idempotent), the wait, the removal finished and the record's, then publication, the marker and the answer |
| admin's run end, the record naming another load's run | any | unchanged | nothing: the cgroup is that load's, whatever the marker says |
| a load's rollback | A2, then A3, A1 or A4 once the run lock frees | A0 | the run end of the cgroup this load made, whatever the marker says: the kill, the wait, the removal and the record's. **The rollback's marker is written first** (section 3, the rollback), since it says what the trace holds and not what is contained, so a run end that refuses leaves it written, and an invocation killed between the two leaves a record the next verb ends. **An escalation that leaves the run lock held runs no run end**: the cgroup and its record are left for the next `unload`, and the rollback refuses `WorkerWouldNotExit` |
| admin's run end, a rollback's included, not empty within the bound | A3, A1, or A4 left by an earlier run end, once the run lock frees, its kill delivered (A4) | A4 | refuses `WorkerWouldNotExit`, naming the pids, nothing published and no marker written, a rollback's marker excepted (its row above) |
| admin's run end, a rollback's included, its write of `cgroup.kill` failing | A3, A1, or A4 left by an earlier run end, once the run lock frees | A4 by the fallback's kills, or as it was | the pinned fallback over the agent's cgroup and its descendants, repeated within the bound. Both failing refuses `WorkerWouldNotExit` |
| admin's run end, a rollback's included, a removal failing other than with `ENOENT` | A3, A1, or A4 left by an earlier run end, once the run lock frees, killed and emptied | A1 partly removed | refuses `BoundaryUnverified`, naming the cgroup, the record kept for the next `unload`, nothing published, a rollback's marker excepted (its row above) |
| admin's run end, a rollback's included, the record's removal failing | A3, A1, or A4 left by an earlier run end, once the run lock frees, the cgroup removed (A0) | A0, a stale record | said in `admin.log`, refusing nothing: the next `load`, `unload` or `force-unload` reads the absent path as A0 and removes the record, or leaves the record where that removal fails, a run end saying so in `admin.log` and a load's start step refusing `BoundaryUnverified`, and `show` reads A0 and leaves it |
| a wait's read of `cgroup.events` failing (the gate's, the worker's or the run end's) | T2 (the gate's or the worker's wait), or the run end's sources, its kill delivered (A4) | as the bound passing | read as not yet empty, so the wait runs to the bound and ends as a populated cgroup's does, unless at the run end the cgroup is gone from its path, which reads as emptied (the containment bound) |
| admin dies inside a run end | A4, A1 partly removed, or A0, a stale record | as left | the next `unload` or `force-unload` writes the kill again, which is idempotent, and finishes the removal, the record last. Where the cgroup is already gone and only its record stands, that verb reads the absent path as A0 and removes the record (the row for a recorded path absent) |
| admin dies inside the start step | A1 or A2 | as left, or A0 once PID1 collects an emptied scope | A1 goes with the scope when PID1 collects it, the start step having been its last process, and a record left names an absent path, A0, which `show` reads and leaves and the next `load`, `unload` or `force-unload` removes, or leaves where that removal fails. An A1 PID1 leaves behind with its scope's directory refuses every load `BoundaryUnverified` at the scope bound until root removes it (#520). A2 holds the run lock and is the S8b of section 3, ended by `unload` |
| admin dies between the `mkdir` and the record's write | A1, no record | A0, or A1 where PID1 left it | the scope empties with the start step's death and PID1 collects it with the cgroup beneath it. Where it left the scope's directory with the cgroup inside, every load refuses `BoundaryUnverified` at the scope bound until root removes it (#520) |
| a later verb, a cgroup present at the recorded path with another device and inode | any | unchanged | refuses `BoundaryUnverified`, naming the path and both identities, and acts on nothing |
| a later `load`, `unload` or `force-unload`, the recorded path absent | A0, a stale record | A0, no record | the cgroup was already removed: the verb removes the stale record and goes on, acting on nothing there |
| a later run end, an `unload`'s, a `force-unload`'s or a load's rollback, the recorded path absent and the record's removal failing | A0, a stale record | A0, a stale record | said in `admin.log`, refusing nothing: the verb concludes and the record stands for the next `load`, `unload` or `force-unload` |
| a later load's start step, the recorded path absent and the record's removal failing | A0, a stale record | A0, a stale record | refuses `BoundaryUnverified`, naming the record, and stands nothing |
| `show`, the recorded path absent | A0, a stale record | A0, a stale record | reads A0 and answers by the ladder (rung (iv)), writing nothing: the record stands for the next `load`, `unload` or `force-unload`, measured 2026-11-10 (#166 Part B) |
| admin killed between the cgroup's removal and the record's | A0, a stale record | A0, a stale record | the next `load`, `unload` or `force-unload` finds the recorded path absent, reads it as A0, removes the record and goes on, or leaves it where that removal fails (the two rows above), and `show` reads A0 and leaves it |
| admin dies while writing the record | A1, a temporary record and no record (or the previous record) | as left | the next load removes the temporary, then judges the cgroup at the deterministic path as above, the rename never having exposed a partial record |
| admin's start step, `EEXIST` on a populated cgroup | A3 | A3 | refuses `AgentRunning`, naming the processes, and kills nothing (I8) |
| admin's start step, `EEXIST` on a cgroup not root's | any | unchanged | refuses `BoundaryUnverified`, naming it |
| a later verb, a record that does not read or names anything but a `weaver-<agent>` directory | any | unchanged | refuses `BoundaryUnverified`, naming the record |
| admin's start step, a `fchmod`, the three files' owner or the record's write failing | A0 or A1, the start's own A1 once made | A0 | refuses `BoundaryUnverified`, naming the step, removes what it made and stands nothing |
| admin's start step, a constituent's placement of itself failing | A1 or A2 | as the rollback leaves it | the child ends before its exec, and the load refuses and rolls back as for any constituent that does not stand (section 6) |
| the worker, `tools/` not opened or judged at the enter | A2 | A2, then the rollback's | no gate is stood: the enter's gate arm refuses `BoundaryUnverified`, and the load rolls back |
| the gate, a shell's spawn failing, its child's move into `tools/` included | T0 | T0 | the child ends before its exec, no shell ran: the gate answers `Errored` |
| T1 or T2 left by an ended service (the worker's rows above) | T1 or T2 | T0 with the agent's cgroup | ended by the run end's kill of the agent's cgroup, `tools/` being inside it |
| a tool command writes its own pid to `worker/cgroup.procs` (the agent's account can) | T1 | T0 or T1, the process in `worker/` | out of reach of its execution's end and of the gate's death, never out of the agent's cgroup: held by the run end |

**The invariants**, each held where the table says:

| # | Invariant | Held by |
|---|---|---|
| C1 | **No tool process outlives its execution's end.** A shell's child moves itself into `tools/` before its exec, and before the gate answers, `tools/` is empty, a gate that cannot empty it never answering: a command that left its process group or its session is in `tools/` all the same. A gate's death empties `tools/` by the worker's kill, by a pidfd-pinned `SIGKILL` of each pid still in `tools/` where the kill's write fails, and where both fail the execution is closed `Killed { by: fault }` with its `fault` naming the failed containment, service ending and the run end holding the rest. A `tools/` that will not empty within the bound ends service (the gate exits, then the worker unwinds), so no run serves on past an execution it could not end. **Two exceptions are stated.** The first: a command running as the agent's account can move itself out of `tools/` into `worker/` by writing `worker/cgroup.procs`, since the file that lets the gate move its shell lets the shell move itself. That process escapes C1 and is held by C2. **The second is a containment that could not be delivered**: where the worker's write and its fallback both fail, the execution is closed `Killed { by: fault }` with its processes unsignalled, its `fault` naming the failed containment, and they too are held by C2. So C1 holds of every process to which a kill was delivered. A later election of a controller on `worker/` would meet it there and must place it first. | the gate, and the worker on the gate's death |
| C2 | **No process of the agent outlives its run's end.** `Unloaded` is answered only where no process of the agent stands: the run lock free and the agent's cgroup absent or empty. The run end answers it only after killing and removing the cgroup, and past the containment bound it refuses `WorkerWouldNotExit`, never `Unloaded`. A load stands a run only in a cgroup it made. **The window is stated:** after a run ends with no admin verb (the worker dying, then the member, or the worker ending service with `tools/` still populated), leftovers run on until the next `unload` or `force-unload`. A load refuses on them and kills nothing, and `show` names them. They are contained in A3: leaving the agent's cgroup needs a write to a file of root's, which holds on every path because the agent's cgroup sits beneath the scope the start step asks PID1 for, delegated and root's, in a slice of root's, and the floor requires that scope and every cgroup above it to be root's (#166's guard), so the common ancestor of the agent's cgroup and anywhere outside it has a `cgroup.procs` of root's. A load through admin-con holds this as an operator's load does. Root stopping the scope ends them all, an unclean stop. | admin's run end, the start step's refusal on A3, and `show`'s ladder |
| C3 | **The agent's account reaches only three files.** Through them it can move a process within `worker/` and kill `tools/`, and nothing else: no member, no cgroup made or removed, no interface file of root's changed. | the layout's ownership |
| C4 | **Every process of the agent starts inside.** Each constituent is placed by its own child before its exec, each shell's child moves itself into `tools/` before its exec, running only the gate's own code until then, and every fork after inherits. | the start step's placement and the shell child's move |

**What the trace records: nothing new.**
- A tool execution the gate's kill ended at the clock, a cancel or an interrupt is the
  existing `Killed` outcome, its cause as before.
- A shell that exited is its result, and the kill of a straggler left behind it is the
  execution's end, not an outcome.
- A gate's death is the existing `fault` and `Killed { by: fault }`, still indeterminate
  and never re-run automatically, since the command may have completed before the
  worker's kill reached it.
- The run end's kill of a leftover is in `admin.log`, not on the trace.
- **One fault case is added, and no event and no field**: the unwind's sweep of
  `tools/` that delivers no kill while the gate lowered cleanly is the fault
  `tools_containment_undelivered` (`weaver-coordinator-PRD` section 5, on the operator's
  ruling of 2026-10-15), never `organ_death_observed`, the gate not having died.

**The instruments the code act owes**, each perturbation-verified (section 10). They need
a cgroup v2 subtree the suite can write, such as a delegated user scope, and the code act
says which it uses. **Measured on 2026-10-14 in such a scope**, the kernel's side of
this section holds as stated:
- a process moved itself from `run/` into `tools/` where it could write both `cgroup.procs`
  files and their common ancestor's,
- `cgroup.kill` ended a command that had started a new session and double-forked, and
  `tools/` read `populated 0`,
- and a process of the delegatee's uid moved itself out of `tools/` and survived its kill,
  C1's stated exception.

The instruments:
- **C1, at the gate:** a command that starts a new session and sleeps past the clock is
  ended at the clock. Watched to fail when the kill of `tools/` is a process-group signal.
- **C1, the gate's death:** a gate killed with a command open leaves `tools/` empty once
  the worker has closed the execution. Watched to fail when the worker's kill is
  dropped.
- **C2:** an `unload` over a run with a stray in `run/` answers `Unloaded` only with the
  agent's cgroup gone. Watched to fail when the run end's kill is dropped.
- **C2, the start:** a load over a populated cgroup with the run lock free refuses
  `AgentRunning` and kills nothing. A cgroup the start step meets, at its path or
  through the record, whose `cgroup.events` gives no populated reading and whose path
  does not read absent since refuses `BoundaryUnverified`, naming the read, and kills
  nothing. Watched to refuse `AgentRunning` when an unread cgroup is read as populated.
  One removed between its open and its read reads absent, and one replaced by another
  directory reads unread, as does one whose path does not open after its read. Watched
  to read unread when a failed read is unread whatever stands, absent when a replaced
  cgroup is read as gone, and absent when a path that does not open is read as absent.
- **C3, the modes:** a start step run under a umask of `077` still leaves every
  directory `0755`, and the worker opens `tools/` and writes its three files. Watched to
  fail when the `fchmod` is dropped and the directories come out `0700`.
- **C3:** the agent's account cannot write `constituents/cgroup.procs` or
  `run/cgroup.procs`, nor make or remove a cgroup. Watched to fail when a directory is
  given to the agent's account.
- **The floor:** a start step that finds no `cgroup2` mount, a cgroup it cannot make, or
  no `cgroup.kill` in what it made, refuses `BoundaryUnverified` and leaves nothing it
  made.
- **The delegation:** a start judged on a cgroup without the delegate mark refuses
  `BoundaryUnverified` and makes nothing, and the same start on a delegated one stands.
  Watched to fail when the mark's check is dropped and the undelegated start stands.
- **The scope's ownership** (#166's guard): a start judged on a delegated cgroup that is
  not root's refuses `BoundaryUnverified` and makes nothing. Watched to fail when the
  ownership check is dropped and the start stands. The suite's cgroup is its own
  account's, so the instrument takes the owner the floor requires as a parameter, root
  in production, and stands production's root by requiring another uid.
- **The scope step:** a load from an invoker's cgroup that is neither delegated nor
  root's stands, the agent's cgroup beneath the scope. Watched to refuse
  `BoundaryUnverified` when the step is dropped. In the suite the request is a seam: a
  fake PID1 moves the process into a delegated cgroup of the suite's own, as the floor
  already takes a named cgroup. The live instance follows the code, through the
  connector's granted line.
- **The confirm:** a request answered with no move refuses `BoundaryUnverified` and
  makes nothing. Watched to stand, in the suite's own delegated cgroup, when the
  confirm is dropped.
- **The standing scope:** a populated scope at the start step refuses `AgentRunning`,
  names the processes and kills nothing. Watched to fail when the read before the
  request is dropped and the request's refusal answers instead. A scope still standing
  whose `cgroup.events` gives no populated reading refuses `BoundaryUnverified`, naming
  the read, with no request. Watched to refuse `AgentRunning` when an unread scope is
  read as populated. A scope removed between its open and its read reads absent, and one
  replaced by another directory reads unread, as does one whose path does not open after
  its read. Watched to read unread when a failed read is unread whatever stands, absent
  when a replaced scope is read as gone, and absent when a path that does not open is
  read as absent.
- **The scope's end at the run end:** the run end's wait and its fallback over a cgroup
  removed from its path, or with another directory there, end at once, and over a
  cgroup at its path whose `cgroup.events` does not read run to the bound. Watched to
  fail when the path's reading is dropped, and when every failed read reads as empty.
- **The root instruments' making:** an instrument that runs as root, in a root-owned
  delegated scope the operator stands it in, makes the agent's cgroup beneath the cgroup
  it runs in and never asks the system's PID1 for a scope. The serving-leave instruments
  call that making directly. The serving-load composition instruments drive the load and
  set the seam beside `make_agent_cgroup` in admin's `main.rs`, which routes the start
  step's making there. In the suite, production's request refuses, so a test that
  reaches the scope step without the seam is refused and never answered by PID1. Watched
  to refuse at production's request when the seam is dropped, and to fail when the
  suite's request answers.

## 7. The coordination channel

The channel of charter section 6, dialed fresh per verb.

**The socket type is `SOCK_SEQPACKET`, carrying the election of
`weaver-types-Spec` section 4 rather than re-deciding it.** That Spec named
this document a landing site for the boundary-preserving election, and it
lands here on the connection this crate dials: one write is one message, one
message is one JSON envelope, and no framing enters any contract that draws
the channel. A landing site carries an election and does not declare it, so
the election and its envelope bound are both asserted at that Spec's section
4.3 and neither takes a record here. The socket the coordinator loop binds carries the
same type, per `weaver-coordinator-Spec` section 2.3, because a connect against a
listener of another type fails at the kernel and the two sides elect one thing.

**The boundary the type buys is tested where the connection is made, and that
test is this crate's.** The election is that Spec's record and the conduct at
it is this crate's, the division the receive discipline below already takes:
`weaver-types-Spec` section 5 owes the connecting and binding crates a test
with two halves, and the boundary half is that one envelope written on this
channel is one envelope read, arriving neither split nor merged with its
neighbour. Section 10 names it with the substitution its watch turns on,
`SOCK_STREAM` at the creating call leaving every truncation test passing while
the framing every contract that draws this channel rests on is gone.

```graph
node: admin-one-write-is-one-read
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-one-write-is-one-read

edge: grounds
from: admin-one-write-is-one-read
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**The channel is reached in one act, the dial, and the retry bound is the
whole of its subtlety.** The four acts this section carried until 2026-08-05
were admin's bind, listen, accept, and close, and the inversion moved every one
of them to the coordinator loop: the socket lives inside the agent's sandbox and the
coordinator loop binds it as its first act, per `weaver-admin-coordinator-contract`
section
2. What admin does is connect, per verb, to the per-agent name the operator's
configuration places, with the close-on-exec flag asked for in the socket call
itself and the connection closed when the verb answers.

**The dial judges its peer** (#98, #140). The socket's directory is the agent's, so a
name replaced there could aim the verb at another agent's worker, at any listener on
the box, or at a process of the worker's own uid: the gate, the SPU and every tool
process the worker forks run under that uid, and any of them could unlink the name,
bind its own and answer a `Leave` with a `Left` the conclusion publishes on. So the
dial judges the process, not only the account. After the connect, this crate reads the
listener's `SO_PEERCRED`, set when it listened, and requires:

- its uid to be the agent's worker account, resolved by name as the start step
  resolves it;
- **the listening process to hold the run lock's description** (section 3, the run
  lock). The worker is the one process of that uid that does: the start step hands it
  the description at descriptor 9, every constituent marks it close-on-exec as its
  first act, and an organ or tool the worker forks executes before it can bind
  anything, so none of them carries it. A child the worker forks without an exec
  carries it, and runs the worker's own code, so it is the worker for this judgment.
  The member holds it too, under its own account,
  which the uid has already refused. This is read the way the
  escalation reads its holders: the descriptors in `/proc/<pid>/fd` referring to
  `run.lock`'s device and inode, one of them carrying the description lock
  (`OFDLCK`) in `/proc/<pid>/fdinfo/<n>`. No record of the forked pid is kept: admin
  is not resident, and a pid written at the start step would be a second account of
  what the run lock's holder already is.

**The pid is read through a pidfd, which closes the reuse race.** `SO_PEERCRED`'s pid
is a number fixed at `listen`, and it outlives its process: measured on 2026-10-14, a
listener that handed its socket to a child and was reaped still read as its old pid,
which the kernel may hand to any later process, the next run's worker among them. A
socket renamed into place by an impostor would then be judged by a process that never
listened. So the dial also reads `SO_PEERPIDFD`, a pidfd on the listener itself, and
reads the pid it names from its `/proc/self/fdinfo/<n>` `Pid:` line, which reads `-1`
once the listener is gone (measured the same day). The judgment is: `SO_PEERCRED`'s
pid holds the run lock, and after that scan the pidfd still reads that pid. A pidfd's
pid only ever turns to `-1`, and a process cannot give up its pid while it lives, so
one read after the scan shows the pid named the listener throughout. Any failure
refuses `WrongPeer` naming the listener's uid and pid, and `admin.log`'s line names
which one it was, so an operator tells an impostor from a host that cannot judge:
the kernel answering no pidfd, the listener's descriptor table or the run lock not
reading (root reads every table; a reduced capability set or a `/proc` that hides
processes from root would not), a process holding no run lock, or a listener gone.
**`SO_PEERPIDFD` needs Linux 6.5 or later**; where the kernel lacks it the dial refuses
the same way, a peer that cannot be judged being no worker, so no verb that dials runs
on an older kernel.

Any refusal of the peer is `WrongPeer`, at once and with no retry. `show` then refuses
`BoundaryUnverified`, a joining `force-unload` ends the run by the escalation on the
run lock's holders, a load's rollback ends what it stood the same way, and `unload`,
`stop`, `save-point` and `load` refuse `BoundaryUnverified`. The coordinator loop's
check at its accept, root or refused, is the other direction of the same channel.

**The dial retries within a bound because the bind is the worker's first act
and the load's dial may arrive first.** The load's start step starts the worker and then
dials, so the race is real and structural rather than incidental: the elected
bound is one second of attempts at ten millisecond intervals, and a bound
exceeded refuses the load with `NoResidency` rather than waiting without end.
The numbers are this Spec's election and the charter states only that a bound
exists, per its section 4.1 step 6. A retry loop with no ceiling is what this
election exists to refuse, because a worker that never binds would otherwise
hang the operator's terminal rather than answering.

**The connect is nonblocking, and this is a requirement of the bound rather
than a preference.** Measured 2026-08-06: with the listener's backlog full, a
blocking `connect` on an `AF_UNIX` socket was still blocked after three seconds
against a one second ceiling, while the same connect on a nonblocking socket
returned at once with the transient error a retry is for. **A full backlog is
reachable rather than theoretical**, because the coordinator loop serves one connection
at a time, so a second verb arriving while one is in flight meets exactly that.
A blocking connect would therefore leave the bound stated here and unheld,
which is the failure the election exists to prevent, reached by a different
road. The flag is cleared once the connection is made, because the enter
directive and the answer it waits for are blocking work and a nonblocking read
would report an empty channel as a fault rather than waiting. Blocking is not
unbounded: every answer read after the connect is read under its exchange's bound of
section 3, the enter's, the leave's, the stop's or the observation's, so clearing the
flag never leaves a verb waiting without end.

```graph
node: admin-dial-retries-within-a-bound
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-dial-retries-within-a-bound

edge: grounds
from: admin-dial-retries-within-a-bound
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**The credential check is the coordinator loop's and takes no record here.** What
refuses a stranger on this channel is the peer credential read at the
coordinator loop's accept, root or refused, per the contract's section 2, and the
record for it is declared by the crate that performs it, per
`weaver-coordinator-Spec` section 2.3. The four records this section carried for
the earlier design, the bind ordering, the directory's mode, the credential
check, and the listener's closure after one accept, retire with the acts they
described. The closure is not merely relocated: a listener that answers one
verb and closes would leave every later verb with nothing to dial, so the
coordinator loop's listener lives from the worker's start until the seal (section 3,
S7), and the property that replaced the closure is the check itself.

**The receive discipline is the shared obligation.** The receive buffer is
sized to the 64 kibibyte envelope bound and a read returning with
`MSG_TRUNC` set is a channel fault and never a message, per the election's
own terms, and the same bound is asserted on this crate's sends. The bound
is the floor's number and the discipline is this crate's conduct at it,
which `weaver-types-Spec` section 5 owes to the pair-creating crates by
name, so the record for it lands here and not there.

```graph
node: admin-truncation-is-a-channel-fault
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-truncation-is-a-channel-fault

edge: grounds
from: admin-truncation-is-a-channel-fault
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**The enter directive and its ancillary payload are one message.** The envelope is
rendered to JSON and sent with the record's intake (section 5), and the state channel's
end where the member stands, as `SCM_RIGHTS` control data on the same `sendmsg`, and
under a state-form install the sealed memfd of the entries third, then the sealed memfd
of the laid schema where the enter names one, then the sealed memfd of the queued act
records last where it hands any (section 4, `weaver-admin-coordinator-contract` section 3),
which is what makes each descriptor cross once, in the enter exchange, with no separate
delivery to order against anything, the receiver telling them apart by position per the
contract's supply order. The exchange identity is the floor's `ExchangeId { opener:
Admin, ordinal }`, ordinals assigned serially by this crate, per `weaver-organ-channel`
section 1.

**The kind is resolved at the inventory and the payload carries it decided.** The
declaration's `binding_kind` is an option whose absence means serving, per
`weaver-types-Spec` section 2, and the one inventory function of section 4 resolves it,
so the verb and the load cannot resolve differently. The construction follows the
resolved kind: a serving enter takes the declaration's gate instruction into
`EnterBinding`'s serving case, and a diagnostic enter takes its absence. The cross-field
rule lands here because only this crate sees the file whole: a serving declaration
omitting the gate instruction and a diagnostic declaration carrying one are both refused
at inventory as `ConfigInvalid` naming `gate-instruction`, before the start step runs,
which is the taxonomy of `weaver-types-PRD` section 2.1 run over one more field. **The
rule reaches one field.** Past the inventory no disagreement exists to carry, the
payload's shape holding what was resolved, per `weaver-types-Spec` section 4.

```graph
node: admin-kind-mismatch-refused-at-inventory
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-kind-mismatch-refused-at-inventory
```

**The permission members are set here and never read from the file.** The
construction writes `refeed_permission` from the resolved kind, granted
under a diagnostic enter and cleared under a serving one, **a run that plays on
excepted, which is fed before it serves** (`weaver-admin-operator-contract`
section 8.21.1), and its sibling
`column_permission` takes the same rule when its act lands. The inventory
refuses a declaration that grants either, `ConfigInvalid` naming the field,
because the member parses with `default` - one type serving the declaration
and the seam, per `weaver-types-Spec` section 2 as corrected 2026-08-31 -
so an operator cannot grant what only the resolved kind derives, and a
written `false` is overwritten indistinguishably from absence, the bound
that parse buys. Per `weaver-spu-PRD` section 13.14. Perturbation: remove
the permission check from the inventory and the granting declaration
loads. Watched under exactly that removal.

```graph
node: admin-granted-permission-refused-at-inventory
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-granted-permission-refused-at-inventory
```

**The run's identity is minted here and the session's is read.** They are two
different kinds of value and the distinction is worth holding, because an
earlier form of this crate derived one from the other and produced a record
whose runs were indistinguishable. The session is the operator's, declared in
the agent's config and carried uninterpreted, per `weaver-types-Spec` section
2 and the ruling in `weaver-admin-PRD` section 10. The run reference is this
crate's, minted at the load as an RFC 3339 timestamp in UTC at millisecond
resolution, the validated agent name, and eight bytes read from the operating
system's randomness rendered as hexadecimal,
`2026-08-14T16:02:11.482Z-alpha-9f3a1c7d4e2b8a01`,
which reads as a date to whoever opens the artifact. **Nothing is
remembered between invocations to produce it**, which is what makes it
answerable by a crate that holds nothing across time.

**The random part carries the guarantee and the other two carry the reading.**
The instant and the name are what make a reference legible, and a builder may
reason about neither when asking whether two references can be equal: the
clock is adjustable and the name is shared by every run of one agent. The
eight bytes are what answer the contract, and they are read from the operating
system at each load rather than derived from anything this crate holds, which
is what keeps the answer available to a crate that holds nothing across time.
The name is the validated one of section 4, so it introduces no second
authority. **A builder who dropped the random part and leaned on the clock's
resolution would be trading a guarantee for a probability**, and the case it
would lose is the one hardest to see: an adjustment moving the clock backwards
across an instant a previous run already took.

**Sorting references gives calendar order and not a monotonic sequence.** The
instant is a wall-clock reading and an adjustment can move it backwards. A
consumer needing strict order uses the sequence, which is gapless and scoped to
the run, per `weaver-coordinator-trace-contract` section 6.

**The exchange ordinal beside it is a different thing and stays a counter.**
That ordinal is serial within one connection and is the floor's, per
`weaver-organ-channel` section 1, and a per-invocation crate can hold it
because a connection does not outlive the invocation. A reader who sees both
in one envelope is seeing a counter scoped to a connection and a reference
scoped to a session, and conflating them is how the earlier defect was
written.

```graph
node: admin-run-reference-distinguishes
kind: assertion
tag: review

edge: asserts
from: weaver-admin
to: admin-run-reference-distinguishes
```

```graph
node: admin-enter-carries-descriptor-in-one-message
kind: assertion
tag: review

edge: asserts
from: weaver-admin
to: admin-enter-carries-descriptor-in-one-message
```

**One exchange in flight per worker, and the serialization is now the
coordinator loop's.** The channel's layer permits concurrency, per the drawn material,
and the contract forbids a second transition for the same agent. What held
that was admin's map across agents until 2026-08-05, and a per-invocation crate holds
nothing, so the property lands where the standing party is: the coordinator loop serves
one connection at a time and answers a directive arriving out of order with a
refusal, per the contract's section 4 and `weaver-coordinator-Spec` section 2.3.
This crate's obligation reduces to opening one exchange per invocation and
closing the connection when the verb answers, which one verb per process makes
structural rather than disciplined.

## 8. The operations log

**The format is NDJSON, one act per line, and it shares no schema with the trace.** **It
is one per agent, at `admin.log` in the agent's territory**, beside `agent.toml`, the
kept prompts and `save-points/`, on the operator's ruling of 2026-10-03 on #63's sixth
question, carried forward on #50, which moves it from the root's `log-path` of #45, and
on the operator's ruling of 2026-10-07 on #1, which moves it with the declaration from
the operator's home into the territory. The agent's uids never reach it: the agent's own uid
cannot pass the territory, and the member, which passes it by the state group, does not
hold the access group (section 9). The operator and the connector read it through the
access group: it is root's, grouped to the access group, mode `0640`,
set through the open descriptor. This crate appends to it as root, opening
it with `O_NOFOLLOW` so a link planted at the name is refused rather than followed, and
non-blocking and judged a regular file carrying no access-control entry beyond its mode
before a line is written, so a FIFO planted at
the name neither holds the verb nor takes a line. `worker.log` is opened and owned the
same way, and the member's `state.log` in its own room is opened without following a
link and judged a regular file, and set to root and the member's group, `0640`, so the
member reads what it wrote. **shell-con's standard error is `shell-con.log`**, where
`tool-set` elects shell-con (section 6, `weaver-gate-shell-con-contract` section 8),
in the territory beside `worker.log` and opened, owned and judged as `worker.log` is,
root's, grouped to the access group, `0640`: shell-con holds an append descriptor and
never the path, so a shell-con that dies leaves its reason where the operator reads the
worker's. It is not shell-con's folder, which a request writes, and not `admin.log`,
which no agent process holds. **It is bounded as the member's log is, by what writes
it**: shell-con writes there at its start and at its end, never once per request, and
a request's own output goes to its pipes, never to shell-con's standard error
(contract section 8.3), so no request can grow it. A refused `shell-con.log` leaves
shell-con standing with standard error at `/dev/null`, the refusal named, as a refused
`state.log` leaves the member. **Every log is judged on its descriptor for one link and
its owner** (#98): `O_NOFOLLOW` refuses a symbolic link and not a hard one, so a log
with a second link, or owned by any uid but this crate's or the owner it is set to,
is refused. The member's refused log leaves the member standing with no log, the
refusal named. **The worker's own output is not
this log**: the start step points the worker's standard output and error at `worker.log`
beside it, per section 6, because the worker holds that descriptor and an agent holding
a writable handle to the boundary's record could write into it. What this Spec adds is
the rendering: one JSON object per line, the same reading tools the stream's consumers
already hold, and a field set that is this crate's own and deliberately not the event
envelope, because a shared schema is how a second author drifts into the first's record.
The file opens with `O_APPEND` and `O_CLOEXEC` like every descriptor this crate holds.

```graph
node: admin-log-ndjson-own-schema
kind: assertion
tag: review

edge: asserts
from: weaver-admin
to: admin-log-ndjson-own-schema
```

**`admin.log` is the boundary's record, and the trace is the constitution's and the
agent's own**, on the same ruling. A verb that changes the agent, a load, an unload or a
stop that closes a turn, goes on the trace with its cause, the uid sudo reports, through
the coordinator loop, per section 2. Boundary activity that changes nothing in the agent
goes here: a refused verb, a read-only verb, `show` and `read-loop` among them, an
`install-loop`, a `remove-loop`, a `gate-request`, a `gate-adopt` and a `lay-schema`,
and a `stop` answered at rest, never a line per record. **Every act but the four reads
whose record is queued also reaches the trace, timed, at a later load**, as the
`admin.act` record this crate composes and the coordinator loop writes (below), so the
boundary's acts stand on the agent's record as well as here. An act whose record could
not be queued names `unqueued` on its line here and reaches no trace, and one whose
failed append could not be undone names `unrestored` and may reach it (below). Each such
line carries the wall time, the command line, the caller's uid, what was asked, and the
outcome. **An `install-loop`'s line also names the sha256 and the byte count it laid**,
and the loop it named and its cap as `loop` and `max_decodes`, a `read-loop`'s the loop
it was asked for as `loop`, a `remove-loop`'s the loop it was asked for as `loop` and,
where it removed one, the removed wire file's sha256 and byte count, a `gate-adopt`'s
the sha256 of the config it laid, and a `lay-schema`'s the sha256 and the byte count it
laid or found laid, the frame's `version` and `origin`, and which of the file and the
declaration's `[state-schema]` it wrote (section 4, the schema, laid). **A `validate`'s
line names the tool text it printed by sha256 and byte count and never holds it**: the
outcome reads `{"kind":"validated","tool_text_sha256":"...","tool_text_bytes":N}`. The
verb is asked often and prints the same text each time, and a line that grew with the
text would near the 8 KiB past which the service sends no line whole
(`weaver-admin-operator-contract` section 8.6). A loop's install
changes nothing in a running agent, and the loop reaches the trace at the next load, as
the `load` event's composer and its `loops` (`weaver-trace-Spec` section 3). **A refusal
before the agent's root is admitted has no `admin.log` to reach**: a malformed name or
`NoSuchAgent` names no agent whose territory this crate may write, so that refusal goes
to standard error alone, beside the answer object, and to no log. **Every line is one
`write` on a descriptor opened for appending**, so no two writers' lines interleave.

**What is logged is the charter's set.** Transitions directed and their outcomes,
refusals issued, rollbacks with what each act undid or could not, and workers started
and stopped, a load's `ready` line naming the agent's SPU key and path per section 9.
Never a fact about what an agent did, per charter section 2: the moment a line describes
conduct rather than supervision it is a second record of the agent, and the review that
finds one has found a defect. The instrument is named in that sentence and is the only
one available, no mechanism being able to tell a line about supervision from a line
about conduct.

**The line between supervision and conduct is a domain line, and that is what
this record grounds in.** What an agent did is a fact about the working the
coordinator loop is answerable for, and the trace is where that working is recorded. A
line describing conduct would make this crate a second author of an account it
sees only a part of, which is an organ reasoning about a domain that is not its
own, per apex section 5.5. What stays is supervision, which is this crate's own
domain: the transitions it directed, the refusals it issued, and the workers it
started and ended.

```graph
node: admin-log-never-records-agent-conduct
kind: assertion
tag: review

edge: asserts
from: weaver-admin
to: admin-log-never-records-agent-conduct

edge: grounds
from: admin-log-never-records-agent-conduct
to: axiom-harness-integrates-by-the-loop
```

**Every act on an agent leaves a timed record for the agent's trace**, on the operator's
word of 2026-12-11 that every admin act on an agent writes a timed record to that
agent's trace, so an operator sees how long each act took. **This crate composes the
record and the coordinator loop writes it**: the coordinator loop stays the trace's
single writer (`weaver-admin-coordinator-contract` section 5), and this crate links no
trace crate. The record's shape is `admin.act`'s payload (`weaver-trace-Spec` section
3). The weaver-admin account runs the act through its fixed line and this crate, as
root, composes the record, on the operator's rulings of 2026-11-26 (section 2), whose
fixed root program "puts the file's digest in the trace": it puts it there through the
coordinator loop, as every fact admin hands the record arrives.

- **Which acts.** Every verb on an admitted agent but the four reads, `show`,
  `read-loop`, `read-prompt` and `list-save-points`, and a refused act as surely as an
  answered one, its refusal word in the record. **The record is queued exactly where
  the act's final `admin.log` line is written**, by the same call, so the two records of
  an act stand or fall together: a refusal before the agent's root is admitted reaches
  neither (above), and the intermediate lines a long act writes (a rollback's, a
  publication's, a marker's) queue nothing. **The four reads are left out** because
  they change nothing, the service runs them beside any run, and Weaver Web asks them as
  often as it renders, so recording each would put the reads' volume on the trace ahead
  of every run. Their `admin.log` line keeps each of them, as today.
- **The two clocks.** At the act's start, before the agent's root is admitted, this crate
  draws the act's `act` from the operating system's randomness and reads the wall clock,
  the kernel's monotonic clock and the kernel's boot identifier. At its end it reads both
  clocks again, directly before the final `admin.log` line, whose `wall_ms` is the end's
  wall reading. **The final line gains `act`, `started_ms` and `elapsed_ms`**: the act's
  identifier, its start's wall reading, and its duration in whole milliseconds rounded
  down, the difference of its two monotonic readings, which a wall-clock step cannot
  move. So `admin.log` holds the act's start, end and duration at once. **A monotonic
  reading that fails is never read as zero**: the line then carries no `elapsed_ms`, and
  the record is not composed, the line naming `unqueued` with the reason.
- **The queue.** The territory holds `acts.ndjson`, opened and judged as `admin.log` is:
  root's, grouped to the access group, mode `0640`, opened with `O_APPEND`, `O_NOFOLLOW`,
  `O_NONBLOCK` and `O_CLOEXEC`, and refused unless it is a regular file with one link,
  this crate's own, carrying no access-control entry beyond its mode. **It holds only
  records not yet handed**, one per line, and is this crate's alone: nothing rotates or
  truncates it by hand, and this crate replaces it only by a rename within the territory
  (the handing, below). **Every append and every replacement holds an exclusive `flock`
  on the queue's open descriptor**, and an appender that takes the lock then confirms its
  descriptor still names the path, the device and inode of `fstat` matching those of the
  path's `lstat`, and reopens and locks again where they do not, so no record lands in a
  queue a replacement has already read. **The lock is waited for at most 10 seconds**,
  since any process that can read the queue can hold it, and past that an append names
  `unqueued`, a start step hands no acts and a replacement is `not replaced`, the queue
  left as it stands in each. Under the lock, the appender reads the queue's
  length, and where the queue does not end in a line feed (a fragment an earlier death
  left) it writes one line feed first, so a fragment stands on a line of its own and
  never joins the next record. Each record is one line, written in one `write`. **A
  write that fails or writes short is undone under the same lock**, the queue truncated
  back to the length read before it, so no part of an unqueued record stays to be
  handed, and the act's line names `unqueued` with the reason. **Where the truncate
  fails too, the outcome is indeterminate and the line names `unrestored`** with both
  reasons, never `unqueued`: what the write left may be a whole record lacking only its
  line feed, which a later append completes, so the record may yet be handed and reach
  the trace, where its `act` joins it to this line.
- **A record that cannot be queued never changes the act's answer.** The act has already
  answered or refused by its end, and a load that stands or a save point that published
  stays so. Where the record passes `admin.act`'s bound, 4096 bytes compact, or the queue
  is refused by the judgment above, or the lock or the write fails and is undone, nothing
  is queued and the act's final `admin.log` line names `unqueued` with the reason, so the
  act keeps its record of the end there. A failed write that cannot be undone names
  `unrestored` (above).
- **The handing.** A start step that stands a serving or `Seeding` run, a `load`'s or an
  `install-state`'s, takes the queue's lock under the run lock, reads the queue whole,
  notes its length and **releases the lock**, so no act's append waits on a load. It
  judges each line by the floor's `AdminActRecord` judgment (`weaver-types-Spec` section
  4.2). It hands at most 256 records that pass, the oldest, in the enter's sealed memfd
  (`weaver-admin-coordinator-contract` section 3), so the coordinator loop is never
  handed a record it would refuse. **A line that fails the judgment is never handed and
  never blocks a load**: this crate writes one `admin.log` line naming `unhandled` with
  the line's sha256 and length, and drops it at the replacement, **the one way a queued
  line leaves without a trace record**. **Once the enter answers `Ready`**, beside the
  marker's write (section 4), and on `Ready` alone, which the coordinator loop sends
  only once every handed record is committed to the sink
  (`weaver-admin-coordinator-contract` section 3), it **takes the queue's lock again**,
  reads the bytes appended past the noted length, and writes a new queue holding the
  records of the first read it did not hand, then those appended bytes. It syncs the new
  queue's descriptor, renames it into place within the territory and syncs the
  territory, as section 4 lays a file (written, synced, renamed into place, the folder
  synced), then releases the lock. A replacement that fails before its rename leaves the
  old queue, and an `acts` line names `not replaced` with the reason. One renamed into
  place whose territory sync fails names `replaced, its durability unconfirmed`: the new
  queue is what the next read finds. Every append between the two locks lands past the
  noted length, since only a start step under the run lock replaces the queue. **Every
  other outcome replaces nothing**: a refusal before or after `load`, a rollback, or a
  coordinator loop gone before `Ready` leaves the handed records queued for the next
  enter, as does this crate's death between `Ready` and the rename. **A record that
  passes the judgment is handed at least once and never dropped unwritten**, so a record
  the coordinator loop had already written can stand twice on the record, and a reader
  tells the repeat by `act`. This crate never reads the trace to decide which records
  persisted: the record is the service's to hold and never this crate's to read (section
  5). A diagnostic start step hands nothing.
- **No act stands outside an agent.** Every verb names an agent and needs its root
  admitted, `check-model` at pairing included, which names the agent being paired, so
  every record has an agent's territory and an agent's trace. This crate keeps no
  box-level record: its reach is one agent, on the operator's ruling of 2026-10-01, and
  a record no agent's trace holds would be a record of several agents, which is Weaver
  Web's.

**Retention and rotation are deferred with a named settler.** The charter
declines to fix a format's lifecycle before a rollback has run, and this
Spec follows: the file grows until the operator rotates it by ordinary
means, and a rotation policy is elected when there is a measurement of what
accumulates, which is the charter's own grounds read forward.

## 9. The service's own configuration

**Admin has operator-installed configuration of its own, one root per agent, and this
Spec names it rather than leaving it implied.** Admin is one agent's organ, on the
operator's ruling of 2026-10-01, so an invocation reads the configuration of the agent
it names and nothing shared with any other agent. `WEAVER_ADMIN_CONFIG` names the base,
`/etc/weaver/admin` where it is unset, and the agent's root is `<base>/<agent>/`. Under
sudo the variable never arrives, sudo's environment reset stripping it and the rule
keeping nothing, so a delegated invocation always reads the default base, and a box that
installs elsewhere is one the sudo rule cannot drive until the rule names the binary's
own default. The name is judged before the path is built, per section 4, so `.`, `..`
and any name carrying `/` never reach the base. **The root existing is the admission**:
no root, or a root that is not a directory, answers `NoSuchAgent`, and the look does not
follow a link at the root itself. **The root must be root's and closed to every other
writer**, owned by uid 0 and neither group- nor world-writable, or the invocation
refuses `BoundaryUnverified` before a value is read, since what the root names runs
under the agent's identity and a root another principal could write would hand that
principal the agent. **Every entry of the root is held closed the same way**: a regular
file, never a link, owned by uid 0 and writable by no group or other, or the invocation
refuses `BoundaryUnverified`, and a stray entry, a subdirectory among them, refuses
every verb, `show` included, rather than being reported and passed over (#62), since the
values name programs this invocation runs as root and a directory's own mode stops
neither a writable file inside it nor a link leading out. **Every directory above the
root is held closed too**, as sshd's StrictModes judges a path. The root is resolved
once to its canonical path. Each directory from its parent up to `/` must be owned by
uid 0 and writable by no group or other, unless its sticky bit is set, which keeps
another principal from renaming an entry it does not own. Otherwise the invocation
refuses `BoundaryUnverified`, naming the directory on stderr. A directory another
principal could write would let it rename the judged root away and stand its own in its
place between the judgment and the reads. Every read then goes through that canonical
root, never a pathname re-resolved after the judgment. **The deploy scripts are bound by
the same judgments before they commit**: `create-agent.sh`, `bootstrap-stack.sh` and
`verify-load.sh` apply this rule (`held_closed`), and any judgment admin gains here is
one they must apply before they provision, publish or run a root, so that no script
leaves a root admin then refuses or runs a program admin would not. **The line those
judgments hold is another principal's choice.** The operator runs every script and holds
root, so a value the operator supplies (the environment, the arguments, the build) is
the operator's own choice and not an
escalation. A defect is a root step acting on a value another principal can choose: an
agent's account, its state member's account, any other local user, or a root-owned path
re-pointed through a directory such a principal can write. Every such value is judged
before the step, by this section's rule, by admin's own answer, or by reading it as the
principal that owns it. Every value below is read from the root before any verb, and a
value that fails to read fails the invocation as `ConfigInvalid` with no field.

**The root holds one file per key.** Required: `worker-binary`, `spu-binary`,
`gate-binary`, `coordination-root`, `territory` and `operator`, `run-tool` and
`control-tool` having retired with the init system they reached on 2026-10-03 (#50), and
the boundary file `roles.toml` with the trace door on the operator's approval of
2026-12-17 (below). Required where the declaration elects the shell (#29):
`shell-binary`, the stack's statically linked busybox, its applet list beside it
(section 4). Required where it elects `run_python` or `write_file`: `shell-con-binary`;
and where it elects `run_python`, `python-interpreter` (below,
`weaver-gate-shell-con-contract` section 9). Optional: `headroom-bytes`, `library-path`,
per section 6, `load-bound-seconds`, per section 2, `install-bound-bytes`, the most
bytes one install in a series may carry (section 4.1), a decimal integer from 262144 to
67108864 with no sign and no leading zero, 67108864 where no file stands, on the
operator's ruling of 2026-12-25, which the machine's operator writes to lower an agent's
bound and no script of this repository writes. No value of it raises the bound (section
4.1). **`install-state` alone judges it, and for a series alone**, as `check-model`
alone judges `models-root` below: the root's read keeps the file's text, and an empty
file, a file that does not read or a value out of the rules refuses a series
`ConfigInvalid` naming `install-bound-bytes`, while every other verb and the one-frame
forms read on. And `models-root`, the models root `check-model` reads beneath (section
4, the model's check at pairing, step 2), `/mnt/weaver/models` where no file stands, an
absolute path in printable ASCII ending in no space, spelled one way (no trailing `/`,
no empty, `.` or `..` component) and not `/` itself, the shape
`deploy/admin-service.sh`'s `models_root_refusal` judges before the scripts write it,
which `deploy/create-agent.sh` copies from the stack record's `models-root` or writes as
that default. **It is neither, nor lies inside, nor holds a guarded tree**, since
`check-model` reads beneath it as root: `/etc`, `/usr`, `/boot`, `/proc`, `/sys`,
`/dev`, `/run`, `/root`, `/var/lib/weaver`, `/var/lib/weaver-agent` and the state mount
`/mnt/weaver/state`, and the configuration's own admin base, agents' directory (the
territory's grandparent) and coordination root, each but `/`; the scripts judge the
fixed list with the admin base and the agents' directory they install, each as it
resolves. **`check-model` alone judges it**, on the planning seat's ruling of
2026-12-12: the root's read keeps the file's text, an empty file, a file that does not
read or a value out of the rules refuses `check-model` `ConfigInvalid` naming no field,
and every other verb, an unload and a forced unload among them, reads on, since no other
verb reads beneath it. And `required-at-load`, the disks that the agent waits for, which
`deploy/create-agent.sh` writes, and `driver-folder`, the folder where the card's driver
is looked for, `/proc/driver/nvidia` where no file stands, which no script of this
repository writes for an agent that is to be kept (both in
`weaver-admin-Spec-vm-environment` section 1). And `gate-con-binary`,
`gate-con-config` and `gate-con-key`, all
three or none, per section 4 (gate-con's enrollment), read by `gate-request` and
`gate-adopt` alone, the `state-store-socket` key having retired with the service engine.
**A root holding a key of an older layout refuses by its name**, for every verb, the
force included, on the operator's ruling of 2026-10-08 on #1 that an agent of an older
layout is recreated and never migrated: `declaration-directory` (the layout of before
2026-10-07), and `agent.toml`, `run-tool`, `control-tool`, `unit-properties`, `log-path`
and `log-directory` (the layout of before #50) each refuse `ConfigInvalid` naming the
key, whatever stands at the name, a file, a directory or a link, judged before the
root's other entries so the generic refusal never hides it (#107), and the diagnostic
says to recreate the agent with `deploy/create-agent.sh` after its take-down by
`deploy/HowToDeployANewAgent.md` section 7. **Every path a key names is absolute**,
`worker-binary`, `spu-binary`, `gate-binary`, `coordination-root`, `territory`,
`library-path` and the three `gate-con-` keys alike, and a relative value fails the read
naming the key, so no read resolves against the directory a caller ran sudo from and two
invocations of one root always name the same files. **The whole agent lives in its
territory, and the declaration with it**, on the operator's ruling of 2026-10-07 on #1,
which retires the operator's `~/.weaveragent/<agent>/` of the 2026-10-02 election:
`territory` names it, absolute, `/var/lib/weaver-agent/<agent>/weaver-<agent>/` as the
deploy scripts lay it out in the agent's root-held folder beside its home (the
operator's ruling of 2026-11-16 on the layout, #578), root-owned, and it holds
`agent.toml`, which this crate parses per `weaver-types-Spec` section 2 and the operator
edits with `sudoedit`, and into which `lay-schema` alone of the verbs writes, appending
`[state-schema]` once, per section 4; `schema.toml`, the agent's schema file, which
`lay-schema` alone writes, once, and the inventory reads, per section 4, and which no
one edits; `prompts/`, the copies of the prompts `install-state` entered, which this
crate alone writes and `read-prompt` reads, per section 4; `conversations`, each
channel's current conversation, which `set-conversation` alone writes and the acts that
may change the routes empty, per section 4; `save-points.kept`, how many save points
stay and which are marked, which `keep-save-points` alone writes, per section 4;
`admin.log` and `worker.log`, and
`shell-con.log` where shell-con is elected, per section 8; `save-points/`, holding the
published save points and `save-points.manifest`, which this crate alone writes, per
section 6; the trace, per section 5; and the member's room `state/`, per section 6. One
ownership: root reads and writes root's files in root's directory, so no other
principal's choice reaches what a root step reads. **The access group reads and never
writes**: `weaver-<agent>-admin`, the connector's, groups the files beneath the
territory, whose own group is the state group, and reads the logs and the published save
points, and the operator joins it to read without sudo; the state member is never in it;
a declaration, a draft or a manifest the group could write refuses, since the connector
must not be able to rewrite the declaration. **Removing the manifest is root's act**,
and doing so makes every published save point unloadable, a file no line names being not
loadable, until a `restore` names one, which appends the line that makes it loadable
again; the recovery is the verb and never a hand edit of a root-owned file. **Nothing
replaces or writes one**: a manifest that is not root's own, by uid, gid, mode, link
count or kind, refuses at the inventory and at every publication, per section 6, so a
planted line never names a loadable file. A `validate`, `load` or `restore` of a
territory holding no `agent.toml` answers `NoSuchAgent`, as a root holding none did.
**`operator` names the operator's uid**, on the operator's ruling of 2026-10-02 on this
act's first question: a root-owned key `create-agent.sh` writes once, the box's own
fact, set by root, about whose data defines the agent, and independent of who invokes a
verb. **On a single-purpose appliance root is the operator, and the key is 0** (the
operator's ruling of 2026-11-16, #576): `create-agent.sh --root-operator` writes it, and
this crate parses it as any other uid. The coordination name changed hands with the
operator socket on 2026-08-05: the operator places it, the coordinator loop binds it,
and admin dials it, so one value reaches two crates and the root is where they agree.
These values are not the agent config and no seam carries them, which is why the root
takes no contract of its own. **The file and its values part company at the start step,
and the distinction is worth holding.** This crate is the only program of the agent that
reads the root. The deploy scripts read keys of it as the operator, `deploy/turn.py`
reads them as the uid that dials the gate, and no organ reads it. Three of the values do
not stay in it: the coordination socket's name and the two organ binary paths reach the
worker in section 6's argument vector, at the start step's exec rather than over any
seam. What is fixed here is that these values exist, that they are the operator's to
place, and that none of them is discovered at runtime by searching.

**Nothing in one agent's root is read for another.** The box-wide values, the binaries,
the coordination root, the library path, the headroom and the load bound, are copied into each root by the
deployment scripts from a stack record of their own that this crate never reads, so an
agent's configuration is that agent's even where two roots carry the same values. The
installed program files may stand once on disk and be named by every root, while the
configuration and the processes are each agent's own. **The operations log is one per
agent**, at `admin.log` in the agent's territory, per section 8. Managing
several agents, listing them or holding a map across them, is not this crate's and
belongs to WeaverWeb or a separate application, which drives each agent through its own
admin.

**The organ binaries are in the root and not in the agent's declaration, and the
placement is the ruling rather than a convenience.** Which program runs under an agent's
identity is part of the authority this crate is delegated, so it is placed where the
admission is, in the root the operator holds, and never in a file the declaration's
author edits. The charter's own test settles it from the other side:
`weaver-coordinator-Spec` section 2 has the organ binaries supplied to the composition root
as a deployment fact, not a discovery, and the declaration is the agent's elections
rather than the deployment's. **`spu-binary` is this agent's SPU**, each root naming its
own installed Rust binary. The Python implementation retires on the operator's ruling of
2026-10-20 (#180). A per-agent path remains a deployment fact, so an agent may use a
separately installed Rust SPU. **The names the root's binaries carry differ pairwise**:
the worker's, the state member's, the gate's and the SPU's, and a root naming two of
them under one file name fails the invocation as an unreadable configuration fails it,
before the start step runs. They are held distinct rather than keyed around because the
stack below is keyed by file name and `weaver-analysis` carries it into a run's code
identity by those names. No new refusal names any of them, the configuration's failure
having no lifecycle case to be.

**The territory is judged before any value in it is read, on its descriptor**, for every
verb but a `force-unload`, which goes on without it (section 3), on the operator's
ruling of 2026-10-07 on #1, which retires the 2026-10-02 split of the declaration into
the operator's home: the keys that name the programs this crate starts or hands the
worker to start, `worker-binary`, `spu-binary` and `gate-binary`, stay in the root,
root-owned and judged as above, and the declaration stands in the territory, root's as
the root is, so there is no directory another principal could choose and no file another
principal could write among what a root step reads. The value of `territory` must
already be its canonical path, a value reached through a link above it refusing
`BoundaryUnverified`, since the directory is opened by the value and the logs are made
at the canonical path, and the look does not follow a link at the directory itself.
**The territory is held as a descriptor for the verb's life**: opened once at the
judgment with no link followed, judged on that descriptor a directory owned by uid 0,
mode `0710` exactly and grouped to the state group `weaver-<agent>-state`, judged by
name, on the operator's ruling of 2026-10-08 on #1, which supersedes that day's earlier
`0711`: passage by name and no listing for the state group alone, which the member holds
as its primary group and the operator and the box's weaver-admin account join, and
nothing for the
agent's own uid, which holds neither the state group nor the access group, so section
4's denial of the territory to the agent's uid holds; and carrying no access-control
entry beyond its mode. **The wall is each file's own mode, and no access-control entry
beyond it** (#99 area 2, H5): an entry granting the member read would hide under the
mask, which still shows the mode, so the declaration, the logs and each published save
point are judged on their descriptors for one, and one refuses: the member's room is the
member's `0700`, the logs and `save-points/` are the access group's and closed to other,
`prompts/` is `root:weaver-<agent>-admin 0750` and each copy in it `0640`, and
`agent.toml` and `schema.toml` are each `root:weaver-<agent>-admin 0640`, read through
the access group alone, which the member does not hold (the custody audit's G11);
`save-points/` beneath it is opened through that descriptor and judged the same way at
mode `0750` and the access group; and every read and every write after goes through
those descriptors and never through the path again: `agent.toml` opened beneath the
territory's, and section 6's published copy made, renamed and synced, the manifest
opened and appended, and a file judged for a load or at a restore, each against
`save-points/`. **The member's room is derived from the territory the root names**, and
the territory is the agent whole, so the room never stands outside what the territory's
custody, group and archive cover. A declaration that still names `trace-sink` refuses
`ConfigInvalid` naming `trace-sink` (`weaver-types-Spec` section 2), the trace being no
file on the agent's machine (section 5). **The two entries this crate reads for an
agent's elections are held closed**, and are read only by the verbs that need them,
`validate`, `load`, `restore` and `install-state`, which take the inventory, and
`check-model` and `lay-schema`, which take the parse (the #94 survey's S8), never by the
verbs that end or read a run, so a declaration saved invalid while a run stands never
strands it: `agent.toml` is opened with no link followed and without blocking, and
judged on its descriptor a regular file, owned by uid 0, grouped to the access group and
mode `0640` exactly with no access-control entry beyond it, so the access group reads it
and never rewrites it and no other uid reads it; a declaration at any other owner, group
or mode refuses `BoundaryUnverified`, the provisioning being wrong rather than the
declaration. `schema.toml` is opened and judged the same way, of one link, and refuses
the same way, and `lay-schema` alone writes it, through a temporary and a rename that
replaces nothing (section 4, the schema, laid). `lay-schema` also writes `agent.toml`
once, the declaration's bytes with `[state-schema]` appended, through a temporary set to
the owner, group and mode the declaration was judged at and renamed over it, so admin is
the one writer of the key and the laid file both. Of the territory's other entries this
crate reads `save-points/` and the member's room only as sections 4 and 6 say, creates
and appends to `admin.log` and `worker.log` without following a link, per section 8, and
writes and reads `prompts/` only as section 4's `install-state` and `read-prompt` say,
judged as `save-points/` is. A `system-prompt.md` an earlier layout laid is read by no
verb. **Every directory above it is held closed as the root's ancestors are**, each
owned by uid 0 and writable by no group or other unless its sticky bit is set. Any
failure refuses `BoundaryUnverified`, naming the path on stderr, before a value is read,
and a territory that does not exist, is not a directory or holds no `save-points/`
refuses the same way, the operator's provisioning being incomplete rather than the agent
absent. The deploy scripts are bound by this judgment as by the root's, per the line
above. **The operator is one person in the operator role**, on the operator's ruling of
2026-10-02 on #59, named in three places that never disagree. On the box it is the uid
the root's `operator` key names, the cause the record carries for the operator's acts
and the one the connector's rule acts for. Under #50 it is the person the connector acts
for when it runs the agent's granted command lines. In WeaverWeb it is that person's
authenticated identity. WeaverWeb authenticates the person and never chooses the box's
operator uid, which is the box's to name and never taken from a server ("the box
decides", toddwbucy/WeaverTools#6).

**Admin reads the declaration as root and the agent never reads it.** What crosses to
the agent's processes is what the parse yields and the enter carries, never a path into
the territory's files and never a handle to them, the same discipline the record's
intake keeps (section 5). The laid schema crosses the same way: the bytes the inventory
read, in a sealed memfd, never the file's path or a handle to it (section 4). The system
prompt is state and never crosses here: a load reads no prompt, `install-state` enters
it from its standard input through a `Seeding` run (section 4), and each load seats the
prefix the state member holds, on the operator's rulings of 2026-10-06 and 2026-12-02.

**An optional value is absent only where nothing stands at its path.** Every optional
value of this section, `headroom-bytes`, `library-path`, `load-bound-seconds`,
`install-bound-bytes` and
`models-root`, reads
as absent only where the path itself names nothing (`models-root`'s failures meet
`check-model` alone, above, and an empty `models-root` refuses there rather than read as
absent, and `install-bound-bytes`' meet a series alone the same way), which is
asked of the link and never of its target. A dangling link, a directory, bytes that are
not UTF-8, or a read the kernel refuses is the operator's file failing to read, and
fails the invocation before any verb rather than standing a default the operator did not
choose. A required value fails either way, and its message says whether it was absent or
did not read. Every reader of these files outside this crate holds the same line, the
determinism matrix's among them.

**What the SPU binary is, this crate does not judge.** It passes the path the agent's
root names on section 6's vector, and the worker forks it at enter as
it forks any SPU, under the agent's identity, per section 6. That the file is an SPU
honoring `weaver-coordinator-spu-contract` and `weaver-coordinator-spu-decode-contract` is the
operator's placement to make true, and an implementation that does not is found at the
SPU's admission, where every SPU's failures are found.

**Which SPU served is recorded in the field that already records the stack, widened to
the binaries this crate hands the worker.** The enter carries the digests of the organ
binaries this crate starts, keyed by the binary's name, per
`weaver-admin-coordinator-contract` section 3, and the coordinator loop copies them into
the load event's `stack`, per `weaver-trace-Spec` section 3. Until this act that meant
the worker and the state member, the two this crate starts itself, and left out the SPU
and the gate, which the worker forks from the paths section 6 hands it. The set now
takes those two as well, digested from the same paths the vector carries, so each
agent's record names the SPU that served it by the file's name and sha256, and two
agents served by two implementations carry two different entries. The map is keyed by
name already, so no type changes, and a record written before this act lacks the two
entries, which reads as those facts being unrecorded. The load's `ready` line in section
8's log names the SPU's path beside it.

**Two agents on one card is the SPU's question and is already answered.** Admission
judges each assigned device by one inequality, the shard's need plus the headroom
against what the device has free, per `weaver-spu-Spec` section 3, which says the device
is not the SPU's to arbitrate beyond it and that an occupant may be a second agent the
operator wants there. So a second agent's Rust SPU is admitted where the card has room,
and refused, never evicting, where it has not. Nothing here changes that.

**Two organ binaries are placed and one is derived, and the difference is the ruling
rather than an inconsistency.** The SPU's and the gate's paths are placed because every
agent needs them, so an installation that lacks either has no agents at all and should
say so at its own configuration rather than at a load. **The state member's binary is
found beside the worker's instead**, on the ruling of 2026-09-04, because the member
stands only where a declaration elects it, and **the classify arm's binary follows that
ruling for the same reason** as of 2026-09-07: admin joins `weaver-spu-classify` to the
directory holding the worker binary the operator placed. The classify arm is not chosen
per agent, its binary being a sibling of the worker's and not of any SPU's.

**That is a derivation and not a search**, which is the property this section
protects. One placed value fixes one directory, and a sibling of a placed
binary is as much the operator's placement as the binary itself. Nothing is
looked for on a path this crate composes from anything but the operator's own
file, and a second copy elsewhere on the box is never reached.

**Where a declared arm finds no binary the load is refused, and not here.**
Admin puts the flag on section 6's vector where the file stands and omits it
where it does not. The coordinator loop refuses a declaration electing an arm whose
binary never arrived, `ConfigInvalid` naming the member, which is the organ
judging what it can stand where admin has judged what it holds. **Two
refusals for one fact would be the duplication G5 refuses**, and the one
that survives is the organ's, because only the organ knows whether the
declaration elected the arm.

**The worker's composition root receives what it needs and reads none of this
file.** An earlier wording of this section had that root reading these values
alongside admin, which no longer describes anything: the values reach it as the
argument vector of section 6, admin being the party that already holds both the
validated name and the operator's file. The correction matters beyond
tidiness, because a worker reading this file would take a dependency on a shape
section 11 holds open and would put a second reader on values only one party
places.

**No boundary file names a reader of the trace**, on the operator's approval of
2026-12-17. `roles.toml` named the trace door's one reader, and it retires with the
door: the record reaches Weaver Web through the service, which every agent's trace goes
to, and Weaver Web decides what is kept and who reads it. The root holds no
`roles.toml`, and a load reads none. **The constitution is unchanged**: what shapes what
happens inside the agent is the declaration and the facts the `load` event names, and it
is the tuple. The `load` event carries no boundary digest, and `admin.log` lines carry
none (section 8).

**The gate's access rule is constitution, and no kept agent depends on it**, on the
operator's ruling of 2026-11-10. The rule sits in the declaration, so a changed rule is
a reload in code and a changed constitution in the record: the next load names a new
declaration digest, the latest save point restores, and nothing refuses. #70 item 1
carries #61's proposal to move the allow-list into the root as boundary, beside this
file. Until it lands, an agent born before it is scratch, and no agent intended to be
kept carries a box uid in its digest.

**The agent's access group is provisioned, and the walk requires it.**
`weaver-<agent>-admin` is the group that reads the declaration, the kept prompts, the
logs and the published save points, and the start step refuses `BoundaryUnverified` by
name where it is missing, on the same ground the member's account is required: a
process this crate starts under an account the box does not carry is a start that fails
opaquely. **No relay account and no trace group are provisioned** for an agent: the
record leaves through the service (section 5).

**shell-con's keys, account and folder**, where `tool-set` elects `run_python` or
`write_file` (`weaver-gate-shell-con-contract` sections 6, 8 and 9). A key of the root
is then required, `shell-con-binary`, the program this crate starts, and where
`tool-set` elects `run_python` a second, `python-interpreter`, the pinned interpreter's
one file, whose tree the stack's scripts lay root's. Each is absolute and judged as
`gate-binary` is, root-owned and written by root alone. **An agent with `write_file`
alone needs no tree**: what follows of the interpreter, its manifest included, is asked
only where `run_python` is elected. `python-interpreter` is
`<prefix>/lib/weaver-shell-con-python/bin/python3.10` exactly, where `shell-con-binary`
is `<prefix>/bin/weaver-shell-con`, both compared as canonical paths, since shell-con
reads its own as the kernel's `/proc/self/exe`. The inventory refuses `ConfigInvalid`
naming `python-interpreter` where the two are not of that shape, and shell-con refuses
`vector` otherwise (`weaver-shell-con-Spec` section 3). The inventory reads the tree's
manifest, `<prefix>/lib/weaver-shell-con-python.manifest`, judged as `gate-binary` is,
and its sha256 is the grant's `python.tree_sha256` (`weaver-types-Spec` section 2); a
manifest it cannot read refuses `BoundaryUnverified`, naming the interpreter. The
inventory resolves the account `weaver-<agent>-shellcon` and judges its shape: not uid
0; no login shell, its shell one of `/usr/sbin/nologin`, `/sbin/nologin`,
`/usr/bin/false` and `/bin/false`, judged by the whole path; a primary group of its own,
the group of its own name and not gid 0, as the member's primary group is judged; and
**ids of its own**, its uid neither the agent's nor the member's and its gid neither the
agent's own group's nor the member's. An equal uid would pass the gate's peer check as
shell-con or own the member's room, and an equal gid would let shell-con write what the
agent's group holds, `shell-con/cgroup.kill` among it (section 6.1). A missing account,
or one out of that shape, refuses `BoundaryUnverified` by name, as a missing member
account does.

**The store** is `shell-con/` in the territory, neither the socket's folder in the run
directory nor shell-con's cgroup (section 6), beside the member's room `state/` and
never beneath it (`weaver-gate-shell-con-contract` section 6). The folder is saved
there, and the folder itself lives in memory (section 6). The inventory opens the store
beneath the territory's descriptor with no link followed, and judges it on that
descriptor: a directory owned by shell-con's account, mode `0700`, carrying no
access-control entry, and a store out of that shape refuses the load
`BoundaryUnverified`, naming it. **It holds nothing beside `files/` and `lists/`, which
shell-con makes in it**: where it holds anything else the load refuses the same way,
naming the entry. An earlier build kept the folder itself there, and no old layout is
carried on. Nothing is removed. No quota of a drive bounds the store: shell-con counts
what it holds against `store-bytes` (`weaver-types-Spec` section 2). The store is laid
by `deploy/create-agent.sh`, and no verb of this crate makes, repairs or empties it.

**An agent of the earlier layout refuses by name.** Where `tool-set` elects `run_python`
or `write_file` and the territory holds a folder `runner/`, the inventory refuses
`BoundaryUnverified` before it judges a key, naming the folder and saying that the agent
is made anew. An agent that elects neither needs nothing of this. The root's keys
`runner-binary` and `runner-interpreter` are read by nothing and are no refusal, and
`deploy/create-agent.sh` refuses `--runner` naming `--shell-con`.

## 10. What is enforced, and by which instrument

Per apex section 11, with the threat walks stated first and each test a walk
made executable.

**The first walk: the agent drives its own lifecycle.** The adversary is an
elected tool running as the agent uid, and the targets are the two ways a
lifecycle verb could be reached. Running the binary is one, and it is refused
because the invocation performs nothing unless it holds root, per section 2.
Dialing the coordination socket is the other, and it is refused at the
coordinator loop's accept, whose credential check expects root and holds the record for
it, per `weaver-coordinator-Spec` section 2.3. The test on this crate's side: the
binary run as a non-root uid refuses before touching any agent, watched to fail
when the root check is removed. The walk lost two mechanisms with the recut,
the operator socket's predicate and the coordination directory's 0700, and it
is stronger for the exchange: both were fences in front of a check that could
not tell the worker from a tool, and what stands now is a check that can. **The walk's reverse, the agent aiming a verb elsewhere, is refused at the dial**
(#98, #140, section 7): the socket's name stands in the agent's directory, so this
crate judges the listener before a byte is sent, its uid and its process. The tests:
a listener under another uid, refused `WrongPeer` without the dial's retries, watched
to fail when the comparison is removed; and two forked children of the suite's own
uid listening at the name, the one holding a run lock's description accepted and the
one holding none refused `WrongPeer` naming its pid, watched to fail when the holder
check is removed and when the holder scan is broken.

**The second walk: the agent reaches its territory by path.** The adversary is
the same tool surface, the attack a path traversal to the territory's files, the
declaration, the logs and the published save points among them. The record is not
there: it leaves through the service (section 5). The mechanism is the operator's
provisioning, verified by the inventory: the territory denies the agent uid the search
bit, so the kernel refuses the lookup before any mode on a file is consulted. The test:
an inventory run against a territory that grants the agent traversal refuses the load,
watched to fail when the check is removed.
The test reaches this one check of section 4's list and none of the others,
which is why that list carries two records rather than one.

**The third walk: admin's own subprocess inherits a descriptor.** The adversary is
whatever the start step execs becoming an unintended holder of the record's intake, a
connection, or the log. The mechanism is atomic close-on-exec at every creating call in
this crate, no descriptor existing between creation and flag, and every deliberate gift
placed at its child's fixed number from a copy above every number a child places. **Each
child has its own allowlist**, on #73's first item, the deliberate gifts of section 6
and nothing else:
- **the worker**: its standard streams, input at `/dev/null` and output and
  error at `worker.log`, and the run lock's description at 9. The record's intake
  reaches it in the enter directive, never at the exec (section 6).
- **the state member**: its standard streams, its own end of the first door
  at 3, the run lock's description at 9 and, under a restore, the save point
  at 4.
- **shell-con**, where it is elected (section 6, `weaver-gate-shell-con-contract`
  section 8.1): standard input at `/dev/null`, standard output the readiness pipe the
  start step holds, standard error at `shell-con.log` (section 8), and nothing else. It
  holds no run lock, no door and no intake, and of the territory only that one
  append descriptor, so a shell-con that dies leaves its reason behind.

The test spawns each child on its real path, enumerates its descriptors and
requires exactly its allowlist, watched to fail when a gift's placement is
dropped or any single atomic flag is downgraded to a later `fcntl`. The
worker's and the member's run inside a user namespace, as root over the
invoking user's subordinate ids.

**The fourth walk: a stranger speaks on the coordination channel.** The
adversary is a process running as the agent's uid, or as any uid on the host
that is not root, dialing the worker's socket. The mechanism is the coordinator loop's
credential check at accept, root or refused, and both the mechanism and its test
belong to the crate that performs them, per `weaver-coordinator-Spec` section 2.3, so
this crate cites the walk and declares no record for it.

**The check separates root from everything else and does not separate this crate
from other root processes, which is stated rather than implied.** `SO_PEERCRED`
yields a uid, so what the coordinator loop can know is that its peer holds root, not
that its peer is `weaver-admin`. Any root process on the host may therefore dial an
agent's coordination socket and direct its lifecycle. **That is not an
additional exposure and the reason is worth naming**: a root process already may
`ptrace` the worker, read and write its memory, replace the binary the start
step runs, or kill it, so a channel that admitted root adds nothing to what root
held before it. The boundary this program draws is between the agent and root,
and it is drawn where the agent cannot cross it. A check that separated admin
from other root processes would need a credential the operating system does not
supply at a socket and would defend against a party the trust model already
trusts, per `weaver-admin-PRD` section 2's statement that the program secures
the agent against reaching its own record and secures nothing against the
operator. What this crate owes the walk is the dial itself
being the only route it takes: no second connection is opened, none is kept
across verbs, and the connection closes when the verb answers, so a descriptor
to a running agent's supervisor exists only for the life of one invocation.

**Enforced by the compiler.**

- The floor's three wire enums are exhaustive, so every directive, answer,
  and refusal case reaches this crate's matches loudly. `weaver-types-Spec`
  section 4.2 argues and asserts that property and this crate consumes it.
- Descriptors are owned types end to end, a leak being a move the borrow
  checker sees. That is the ownership half of the custody section 1 opens,
  and the atomic close-on-exec half is section 6's behaviour and the third
  walk's test, so this bullet claims the compiler for ownership only.
- The inventory is one function with two callers, so `validate` and `load`
  cannot drift, the one-code-path rule as a call graph. Where the verb stops
  is not a call-graph property, so section 3 leaves that half to review.

**The lifecycle's table-shaped decisions are enforced by a decision function and its
table**, on the operator's agreement of 2026-10-09 recorded on #1, owed by the
lifecycle act's code. Two of 3.0's tables are this crate's decisions:
- **The conclusion** (3.0, the conclusion's outcomes) is one pure function from what the
  conclusion knows (the `Left` answered: forced or not, `no_state` or not, a save point reported or none
  and why none, the reported `event_run` against the marker's run, the publication's
  outcome, and the marker as read) to what it does: the marker to write or leave, the
  reset the next load will record, and the answer to print. It is an exhaustive `match`
  with no wildcard arm, so a new `Left` kind does not compile until it has a row: a
  compile-time pin.
- **The operator's verbs** (3.0, the transitions: the operator's verbs) are one pure
  function from the state as observed and the verb to the act and the answer, under
  the same pin.

Each is paired with a table-driven test transcribed row for row from its table in 3.0,
which fails when any row's expected marker, reset, act or printed answer changes, so a
row edited in the code and not in this Spec, or the reverse, is caught at the next run.
**The I/O paths take the decision's result and do not decide**: the publication, the
marker's write, the dial and the escalation are given what the function returned, and
are tested by integration cases over those paths, not one per row.

**Enforced by compile-fail tests, because the property is an absence.** The
floor already pins the load-bearing absence this crate depends on,
`PeerIdentity` deriving no `Deserialize`, so a credential cannot be
constructed from bytes a peer sent, per `weaver-types-Spec` section 3. This
crate adds none of its own: it is the path-holding party by charter, so the
no-path pins live on the worker's side of the seams and are declared by the
crates that hold that side, and a pin invented here would pin nothing the
charter claims.

**Enforced by the manifest.** The internal dependency is exactly
`weaver-types` with the `config` feature, read against the graph's one
floor-link under gate H2, and no direct `weaver-traits` line exists, which
is the charter's declared non-link as a checkable absence. No async runtime,
no bus crate, and no logging crate in the resolved tree, by the build-time
`cargo tree` assertion the floor Specs share. Two binaries and no library surface,
read from Cargo's target inventory by `two_binaries_and_no_library_surface`. The watch requires the two named binaries and permits integration
test targets alone beside them, as section 1 states. Explicit
and convention-discovered targets pass through the same check.

**Which invariant each claim serves, and why most serve none.** Twelve of the
forty-three carry a `grounds` edge and those twelve carry thirteen edges, one
record grounding in two invariants. **All three records the boundary act of
2026-08-28 added ground in none**, and the paragraph accounts for each rather
than one. Section 6's runtime
directory mode is an election about a boundary this crate provisions, and its access
rule reachability is a consistency rule between two locks - neither is a claim an
invariant reaches. The third, the gid set the denial walk reads, is the same shape: it
corrects the credential set of a walk this crate already performs, and the walk it
corrects grounds in no axiom either. A `grounds` edge to that walk was drafted and
removed - the notation runs from an assertion to an **axiom**, per Document Format
section on edges, and an assertion-to-assertion edge would have been a new relation
smuggled in under an existing name.

**The thirteen are named rather than numbered**, an ordinal in document order being the
thing that goes stale next. Seven run to `axiom-floor-is-vocabulary-behavior-is-socket`,
one to `axiom-contract-is-a-complete-interface`, one to `axiom-organ-and-submodule`, and
four to `axiom-harness-integrates-by-the-loop`. **The test applied is whether the axiom
is the reason the claim exists, or whether the claim is a precondition of the axiom's
own stated reason,** per Document Format section 4. Remove the socket invariant and this
crate has no reason to publish no library and no reason to hold one internal dependency,
no reason for the verbs to sit behind a principal check, no envelope has to arrive whole
or a truncation to count as a fault, and the dial's bound has nothing to bound, so those
six ground in it. **The atomic close-on-exec of section 6 grounds in it by the second
relation rather than the first**, on the argument that clause states. Remove it and the
log is still NDJSON, the FIFO still opens nonblocking, the inventory still repairs
nothing, and the identity is still built from the validated name, so those ground in
nothing. **Thirty-one claims grounding in no invariant is the expected result and not
a gap**, per Document Format section 4: most of what this Spec elects is a rendering, a
mode, an ordering, or a route, and representation is what the invariants are not about.

**`axiom-join-key-travels-with-the-work` takes nothing from this crate,** and the reason
is that invariant's own scope rather than an oversight in this pass. A lifecycle
directive belongs to no turn and carries no turn key, and every message this crate sends
is one, so there is no seam here at which the key travels. The record whose intake this
crate opens is written by the coordinator loop, and admin authors no event in it.

The one edge to the contract invariant is the invocation's answer agreeing with
its exit status, which the recut left standing where the operator surface's two
edges retired with the socket. A contract is a complete interface, so an
interface that could answer one thing and exit another would be two interfaces
disagreeing, and the agreement is what makes the invocation's boundary
readable by a shell and a tool alike. The coordination channel's boundary
election is `weaver-types-Spec`'s record and grounds there. What lands here is
the conduct at it, one write read as one message and a truncation read as a
fault, and both of those ground in the socket invariant instead.

The organ invariant keeps one edge and it is the device check's, the device
having one authority and that authority not being this crate, which is the
domain partition apex section 5.4 draws.

**The four edges to the integration invariant are this crate's charter position stated
from the other side.** Admin authorizes and does not execute, and the reason it does not
is that integrating is the loop's: the stop answer is relayed unchanged because what a
stop found is a fact about a run the coordinator loop conducts, the devices a binding
assigns are unchecked because forming a view of them would be this crate reasoning about
a domain it cannot see, the operations log stops at supervision because conduct is
recorded in the trace the coordinator loop authors, and the run lock is read as a run's
presence and never as a state because telling a run at rest from a run serving is known
to the party that conducts it and not to the one that started the worker. The ten owings
below are the same rule at the document level.

**One edge moved and one was added beside an existing one.** Both of the organ
invariant's edges were placed in the labelling pass, before the apex held a
fifth invariant, and apex section 5.4 was the nearest section then saying
anything about domains. That section settles what an organ is and apex section
5.5 settles what an organ is answerable for, and a claim about declining another
domain's question turns on the second. So the stop relay carries the new edge
alone, nothing in the classification of organs being a reason to relay an answer
rather than to read it, and the device check carries both, the single authority
it defers to being 5.4's partition and the declining being 5.5's bound.

One call in the pass is worth a reviewer's eye, and the recut vindicated the
reading behind it. The retired directory mode grounded in nothing, because what
the socket invariant turns on is that a peer is known rather than that a
stranger cannot resolve a name, and the inversion made that reading structural:
the socket is now reachable by design and the check is the whole of the
refusal. The descriptor route grounds in nothing on the apex's own terms, since
which party creates a channel and how a descriptor travels belong to the
contract governing that seam rather than to the apex, so the dial and the
ancillary payload elect a route the invariant left open.

**The sharpest decline against the integration invariant is the published
state.** Waiting on a ready aggregate reads at first like this crate deferring
to the coordinator loop's domain, and it takes no edge. The aggregate is a value this
crate's contract delivers, keying on it is what a contract's vocabulary is for,
and the record written is admin's own and sits wholly inside admin's domain.
Apex section 5.5 binds what crosses between domains and does not reach what an
organ does inside one, so an ordering held inside a verb grounds in nothing.
The same reading leaves the load's step ordering and the inventory's one
function unedged, each a sequence this crate holds rather than a reconciliation
between two domains. **The residency read is not among them**, being the fourth
of the edges the lead above enumerates and argues, and an earlier form of this
sentence listed it as unedged while its own record carried the edge.

**Where the assertion records sit, and which of these this crate declares.**
The records are at the clauses that argue the claims, across sections 1
through 8, rather than gathered here, per Document Format section 6: this
section sorts by instrument and the arguments are elsewhere, so a block here
would sit apart from the prose that earns it. Forty-three records in all,
twelve tagged for review, twenty-five for perturbation, four for the
manifest, and two for a compile pin, the restore's judgment joining on
2026-09-06 and the member's own account bringing four on 2026-09-15, all four
watched since the spawn's drop moved from review to perturbation on 2026-09-26,
its instrument driving the spawn inside a user namespace, and the start step of
2026-10-03 retiring two review records and one perturbation record with the unit and
bringing three perturbation records of its own, and the service engine's
retirement of 2026-10-02 taking `admin-store-gate-asks-as-the-member` with the
store probe it watched. The residency record
moved from review to
perturbation on 2026-08-06, when the code act gave it a test, and the library
surface from review to the manifest on 2026-09-15, its test having read the
absence the clause said nothing mechanical read. **Three of the
perturbation records arrived without this count moving**, with the boundary
act of 2026-08-28:
`admin-access-rule-reaches-the-socket`,
`admin-runtime-directory-mode-is-stated`, and
`admin-boundary-reads-every-gid-the-worker-holds`. The fourth arrival,
`admin-granted-permission-refused-at-inventory`, is this recount's own act,
counted with the record it adds. Whether the three uncounted arrivals name
their removals was not audited in this recount and is owed beside the two
below. **Two of the twenty-five perturbation records name no removal anywhere
in this document**:
`admin-unload-answers-after-confirmed-stop` and
`admin-kind-mismatch-refused-at-inventory`. A perturbation tag without a
named removal says a test exists and not what breaks it, which is the tag's whole
content, so each is owed the sentence its neighbours carry. Found while checking
whether this file's convention was universal, on the occasion of a record that
follows it. The elections take nodes
because gate H1 would otherwise leave the largest decisions in this Spec
untraceable, and two review tags come from the sorting rather than from an
election: the verb's starting no process and the existence checks no
test reaches are the review halves of splits this section's own bullets take,
and a divided half counts with the bullet it divided out of, per Document
Format section 3.

**Twelve records left with the recut, one of the twelve by moving, and seven
arrived, which took the count from thirty-six to thirty-one.** Measured across
the recut's span by diffing the file's own assertion identifiers rather than by
counting the lists below. **The inversion is why the older reading came out one
short on each side.** `admin-unit-declares-one-open` became
`admin-unit-declares-no-open`, and an earlier form of this paragraph called that
neither a retirement nor an addition. It is both: the identifier changed, so the
graph lost a node and gained one, and a census that counts nodes counts two
movements there. The lists below name eleven departures, ten retired and one
moved, and six arrivals, so each is short by the inversion's one side.

**Thirty-one was this span's endpoint and thirty-two arrived at the next act**,
`admin-run-reference-distinguishes` with the run's identity. Three records took the
count to thirty-four: that one, then `admin-kind-mismatch-refused-at-inventory` on
2026-08-24 and `admin-preload-name-follows-the-kind` on 2026-08-25. Six more reach
forty, the boundary act's three of 2026-08-28 that the tag census names, then
`admin-granted-permission-refused-at-inventory` on 2026-08-31,
`admin-restore-cut-judged-at-the-inventory` on 2026-09-06, and
`admin-missing-home-refuses-and-builds-nothing` on 2026-09-07. Four more reach
forty-four, which, less the store gate's retirement, are the forty-three counted above, all on 2026-09-15 with the member's own
account: `admin-member-account-required-at-inventory`,
`admin-member-territory-is-the-members-own`, `admin-store-gate-asks-as-the-member`,
and `admin-member-spawn-drops-to-its-account`, the third of them retiring with the
service engine on 2026-10-02. Each is named so this figure is
checkable against the file the way every other figure here is. An earlier form of
this lead stated no endpoint at all, and stating one is what exposed that the lists did
not reach it. Retired: the operator surface's six, its stream election, its accept-time
refusal, its refusal-by-closure, its serial answering, its bounded request line, and its
bare wire shapes, each dying with the socket rather than relocating. The coordination
channel's bind ordering, its directory's mode, its listener's closure after one accept,
and the one exchange in flight per agent, the last four retiring with the acts and the
map they described. Moved: the credential check, to `weaver-coordinator-Spec` section 2.3,
where the accept now happens. Added: the root check and the answer-and-status agreement
of section 2, the dial's bound of section 7, the residency read from the init system of
section 3, the state ask that follows a failed dial, of section 6, and the unload's wait
on a confirmed stop, of section 3. **The twelfth departure and the seventh arrival are
the one event the lead above argues**, the unit's declared open inverting to a declared
absence. **A rebuild reads this movement as the recut's delta and not as this Spec's**,
thirteen records having been added since by acts of their own and one retired, so a
census taken against this paragraph alone lands twelve short of section 10's
forty-three.

**A claim this Spec cites and another Spec argues is declared by that Spec,** not here,
because the assertion belongs where its argument and its test live and a node declared
twice is the one-name-two-nodes defect the format forbids for identifiers. Ten are such
owings and carry no record in this document, the count holding across the recut because
one left and one arrived. Two are cited in this section: the exhaustive wire enums and
the missing `Deserialize` on `PeerIdentity`, both `weaver-types-Spec`'s, the no-path
pins on the worker's side having left this list with the seam clause that cited them.
Eight more are cited where the sections use them. Four are `weaver-types-Spec`'s: the
parse's totality of section 4, the boundary election of section 7, and the envelope
bound that election carries, which that Spec declares as its own record beside the
election rather than inside it. The denial ordering left the list with the predicate
that applied it. Four are `weaver-coordinator-Spec`'s: the OS-surface election of that
Spec's section 2.4, cited in section 1, its bind of the coordination socket and its
credential check at accept, both of section 2.3 and cited in sections 6 and 7, and its
refusal of a directive arriving out of order, cited in section 7. The shape behind the
list is the crate's own: admin authorizes and does not execute, so what a run does after
the enter directive is asserted where the run happens.

**Requiring a perturbation-verified test, beyond the walks.**

- The root check: the binary run as a non-root uid refuses before touching any
  agent, confirmed by watching a verb proceed when the check is removed.
- A root holding a key of an older layout refuses naming it, per section 9, for every
  verb and the force, whether the key stands as a file, a directory or a dangling link,
  confirmed by watching a root holding one load when the judgment is removed, and the
  directory and the link refuse unnamed when the entries are judged first
  (`a_root_holding_a_retired_key_refuses_by_its_name`).
- A territory file carrying an access-control entry beyond its mode refuses, per section
  9 (#99 area 2, H5): the declaration and a log
  (`a_declaration_or_a_log_carrying_an_access_entry_refuses`), the trace
  (`a_trace_carrying_an_access_entry_refuses`) and a published save point
  (`a_published_file_carrying_an_access_entry_is_refused`), each confirmed by watching it
  read when its look is removed.
- A manifest whose creation does not finish is unmade, per section 6 (#99, W1),
  confirmed by watching a failed chown leave an empty manifest when the unlink is
  removed (`a_manifest_whose_creation_fails_is_unmade_and_the_next_append_succeeds`).
- The territory is root's and closed, per section 9 as of 2026-10-08: a directory of
  any mode but `0710`, the earlier `0711` among them, one under any group but the state
  group, one named through a link above it, one
  whose `save-points/` carries an access-control entry, one not root's, one holding
  no `save-points/` or one of any mode but `0750`, a declaration that is a link or of any owner, group or mode but root, the access
group and `0640`, and an ancestor
  another principal can write each refuse `BoundaryUnverified` before a value is read,
  confirmed by watching each pass and its declaration parse when its arm of the
  judgment is removed. A territory itself carrying an access-control entry and an
  `operator` key absent or naming no uid refuse by the same judgment, and no test pins
  either yet; nor does any test yet pin that the enter's `operator` is the root's
  `operator` key and never the caller's uid.
- The answer and the exit status agree: a refusal exits non-zero and an answer
  exits zero, confirmed by watching a refusal exit zero when the status is
  taken from the wrong branch.
- The dial's bound: a dial against a name nothing binds refuses within the
  bound rather than waiting, confirmed by watching the invocation hang when the
  ceiling is removed from the retry loop.
- The intake's refusal: a load with no service standing refuses
  `DescriptorsUnusable` naming the service, confirmed by watching the load start a
  worker with no sink when the refusal is removed.
- The rollback's account: a load failed at each step leaves exactly what
  charter section 5 names and the log records what was undone. The marker's part is
  two cases, split by whether `load` is on the trace (K1; section 6, the marker-write
  rule). Before it, the marker stays as the load found it: pinned by
  `the_rollback_before_load_leaves_the_marker_as_found`, its perturbation skipping the
  marker in `roll_back`. After it, the marker stands `Open` on the run: pinned by
  `the_rollback_after_load_leaves_the_marker_open`, its perturbation restoring the
  marker found, and the next load recording no reset over a run that authored `load`.
  No test yet pins the log's account of the rollback.
- Truncation is a fault: an over-bound envelope on the coordination channel
  produces the fault and no directive, confirmed by watching a silently
  shortened answer decode when the `MSG_TRUNC` check is removed.
- The member's own account: an inventory run against a box carrying no
  `weaver-<name>-state` account refuses every election but `none`, confirmed
  by watching the same declaration pass the inventory when the arm is removed,
  a load then standing a member under this crate's identity; and an account
  whose primary group is not the state group, or is gid 0, refuses too.
- The room is the member's: a prepared room is `0700` and owned by
  the member's account, and a room widened between loads is closed again,
  confirmed by watching the mode read `0750` when the group-owned preparation
  is restored.
- The member's spawn drops to its account: `stand_state_member` run as root
  inside a user namespace stands a member whose every uid and every gid are its
  account's, whose supplementary set is its own group alone, the access group not
  among it, and which holds no new privileges, confirmed by watching the member run as
  uid 0 when `become_member` is removed from the spawn's pre-exec, carry root's group
  when `drop_to` is handed it beside the member's, and read `NoNewPrivs` 0
  when `become_member` does not set it.
- One write is one read: two envelopes are written back to back on the
  coordination channel and both writes complete before either read, and two
  reads return exactly one envelope each, confirmed by watching the first
  read return both when the socket is created as `SOCK_STREAM`. **Two
  messages are what make the watch reachable.** The truncation bullet above
  cannot see that substitution at all, `MSG_TRUNC` handling being untouched
  by it, and a single small envelope crosses a stream socket whole, so a
  one-message test would pass under the substitution and pin nothing, which
  is the never-failing perturbation apex section 11 counts as worse than no
  test. This is the boundary half of the pair test `weaver-types-Spec`
  section 5 owes the pair-creating crates, argued at section 7, and it
  discharges this crate's side of that owing alone.

**The walk at the start step, opened 2026-10-03 on #50.** The adversaries are a
process of the agent's reaching for the run lock or the trace, a caller reaching for a
verb or an argument the sudo rule did not grant, and an organ outliving the worker it
belongs to. The tests the code act owes are each
perturbation-verified:

- **The worker runs as the agent and holds no group root left it**, watched by a
  stand-in worker recording its credentials after the start step's exec. The
  perturbation skips the supplementary narrowing, and the worker holds root's groups.
- **A concurrent invocation refuses while one is in flight**, pinned today at the lock
  alone by `an_exclusive_invocation_lock_refuses_every_other_take`, whose perturbation
  takes the exclusive lock shared and a second take succeeds. No test yet drives an
  `unload` against a `load` still admitting its model.
- **A load meeting a live worker refuses**, watched by a `load` of an agent whose worker
  answers `Idle`: it answers `AgentRunning` and starts nothing. The perturbation skips
  the run lock's take, and a second worker starts.
- **Each child's ignored signals are reset before its exec**, watched by the unload's
  escalation sending `SIGTERM` to a worker that does not exit after left: the worker
  ends. The perturbation drops the reset, the worker inherits the invocation's ignored
  `SIGTERM`, and only `SIGKILL` ends it.
- **`show` answers a transition in flight**, watched by a `show` during a load still
  admitting its model: it answers `InTransition` at once. The perturbation dials
  instead, and the answer times out.
- **A reserved suffix refuses**, watched by an agent named `x-relay`: refused at the
  name check. The perturbation drops the suffix check, and the agent's accounts collide
  with agent `x`'s.
- **A name beside the config bases refuses**, watched by `adminx` and `stack`, refused
  at the name check and by `deploy/create-agent.sh` before any call. The perturbation
  drops either check, and `adminx` would lay a folder decommission reads as a config
  base.
- **The loop folder is judged before it is carried**, watched by `src/loop_folder/tests.rs`:
  no folder is no loop, a row per piece out of its shape, another owner or group, the wire
  file grouped to another of the test uid's groups (skipped, naming why, where it holds
  one), an access-control entry on each of the three pieces (skipped, naming why, where
  setfacl cannot set one), the bound pinned at 256 KiB, the election naming the file with the digest of
  `abc` the standard gives, and a change read at the next judgment alone. Neither
  `loop/`'s owner nor the wire file's has a row of its own: each needs a second uid, and
  the row for another owner ends at the agent's folder, so neither check is reached
  there. Both are unmeasured on the build machine and are root's steps on an agent
  appliance (`tools/identity-run/PROCEDURE.md` section 2).
  `only_a_serving_binding_looks_for_the_loop` in `src/tests.rs` watches the binding's
  guard, and `an_agents_folder_under_an_ancestor_others_can_write_refuses` the folder's
  ancestors, beside a control that refuses `ConfigInvalid` naming `loop`. The
  perturbation drops any one check, and its row is admitted.
- **A serving binding with no loop laid refuses `ConfigInvalid` naming `loop`**, watched
  by `a_serving_binding_with_no_loop_laid_refuses_naming_loop` in `src/tests.rs`: the
  agent's folder absent and the folder with no `loop/` each refuse and carry none, beside
  a control whose laid wire file is carried with its digest. The perturbation carries the
  judgment's absence, and both rows are admitted.
- **The lock stands where the agent cannot replace it**, watched by the agent's uid
  trying to unlink and recreate `run.lock`: refused by the root-owned run directory.
  The perturbation places it in the runtime directory, and a second worker starts.
- **`unload` answers only once the lock is free**, watched by a worker that answers
  left and does not exit: the escalation signals the lock's holders and the answer
  waits on the release. The perturbation answers on the leave alone, and the worker
  still runs.
- **A wedged observation is bounded**, watched by a stand-in worker that accepts
  `Observe` and never answers: `show` refuses `Unanswered` once the observation's bound
  expires, and a following `unload` takes the invocation lock. The perturbation drops
  the observation's bound, `show` never returns, and its shared hold keeps every
  exclusive verb refusing `InvocationInFlight`.
- **A wedged stop is bounded**: the verb refuses `Unanswered` once the stop's bound
  expires and a following `unload` takes the invocation lock. No test pins it yet; the
  instrument owed is a stand-in worker that accepts stop and never answers, its
  perturbation dropping the stop's bound so the verb never returns.
- **A wedged leave is bounded where the leave has a bound**, watched by a stand-in
  worker that accepts leave and never answers: a `force-unload`, and a graceful `unload`
  under a declaration with both bounds, escalates once its leave bound expires and
  answers when the lock is free. The perturbation drops the leave's bound, the verb
  never returns, and every later verb refuses `InvocationInFlight`.
- **An undeclared graceful leave is never escalated**, watched by the same stand-in
  worker under a declaration with no `[lifecycle]` bounds: the graceful `unload` is still
  waiting past the forced unload's total (section 3, the leave has a bound of its own),
  and a joining `force-unload` ends the run. The perturbation imposes that total on the
  graceful leave, and the test fails when the verb
  escalates.
- **Outside the envelope, the conservative answer and no takeover** (3.0, outside the
  envelope; `weaver-agent-PRD` section 6.1), owed by the lifecycle act's code, one case
  per place it is defined, each with a stand-in coordinator loop holding a pending leave
  whose invoking `unload` was killed: an `unload` meeting `InTransition` refuses
  `OutOfOrder` and directs nothing, watched to fail when it directs a `Leave`; a
  `force-unload` whose `Leave{forced}` is refused `OutOfOrder` ends the run by the
  escalation and writes `Forced`, watched to fail when it waits or joins; and in each
  case the next load publishes the room's finished save point as recovered and records
  the reset, watched to fail when it publishes nothing.
- **The force reads the holder's verb** (3.0, the forced unload, joining; I1), owed by
  the lifecycle act's code: `take_invocation_lock` writes `<verb> <pid>` into
  `admin.lock` under the lock, and a force meeting a held lock reads it holding nothing.
  A force beside a load (the verb `load`, its rollback in flight) refuses
  `InvocationInFlight` and sends no `JoinLeave`; beside an `unload` it joins; while the
  record does not yet name the holder it re-reads every 100 ms, acting on the verb once
  it does, and is watched to fail when it refuses on a record the holder has not yet
  written. The perturbation lets the force
  ignore the verb beside a rollback, and the test fails when it joins and concludes over
  K1's marker.
- **(A) A graceful unload with a dead gate or SPU turns forced**, owed by the lifecycle
  act's code: a stand-in gate killed in S2, then a graceful `unload`, records `forced`
  true with no `forced_by`, skips the quiesce and the drain, and still takes the save
  point; the same with a stand-in SPU killed, the wind-down skipped. The perturbation
  lets the graceful unload attempt the drain with the gate dead, and the test fails.
- **(B) An SPU death with a turn in flight closes the turn failed**, owed by the
  lifecycle act's code: a stand-in SPU killed mid-turn closes it `Stopped { reason:
  fault }` with the `fault` recorded and the caller answered an error, and a later
  request is refused `NoResidency` while the run stands. The perturbation leaves the turn open
  awaiting the dead SPU, and the test fails.
- **The escalation ends every holder**, watched by a run left by a killed load whose
  stand-in member
  does not retire on the first door's end: the `unload` signals the worker and the
  member and answers once the lock is free. The perturbation signals the first holder
  the scan finds, and the verb refuses `WorkerWouldNotExit` with the member standing.
- **A reused pid is never signalled**, watched by a holder that exits after the scan
  and a stand-in process given its pid before the signal: the stand-in survives. The
  perturbation drops the descriptor's re-check after `pidfd_open`, and the stand-in is
  killed.
- **The cause is the uid sudo reports**, pinned today at the parse alone by
  `the_cause_is_sudo_uid_parsed_strictly`, whose perturbation answers uid 0 for a value
  that does not parse. No test yet runs a `load` under sudo and reads `SUDO_UID` on its
  `load` event.
- **The intake admits root alone**, watched by the connector's uid opening `intake`:
  refused `purpose_unknown`. The perturbation admits any admitted uid to `intake`, and
  the connector writes into an agent's feed.
- **The agent cannot read its record back**, watched by a stand-in worker that writes
  lines into its intake and reads everything the service sends it: only `hold` and `go`
  arrive. The perturbation echoes each numbered line to the intake, and the worker reads
  its record.
- **The feed numbers and chains every line**, watched by a stand-in worker's lines read
  back on a trace connection: every `n` follows the one before, and every `prev` is the
  sha256 of the line before's bytes. The perturbation skips a number, and the check
  fails.
- **A line is freed only by `taken`**, watched by a trace connection closed after the
  lines are sent and a second one opened `from` the first: every line arrives again. The
  perturbation frees a line once it is sent, and the second connection reads `gone`.
- **A full buffer holds by default**, watched by a stand-in worker writing past the
  buffer less 8 MiB with nothing taken: the worker reads `hold`, then `go` once lines
  are taken down to half. Under `mark_gap` the lines that do not fit are dropped and one
  `gap` line counts them. The perturbation drops lines under `hold`, and the feed loses
  lines with no `gap`.
- **Weaver Web's size holds from the next run, under the ceiling**, watched by a
  `trace_full` setting a size while a stand-in run stands: the answer names the size
  and the ceiling, the standing run's `run` line keeps the old size, and the next run's
  `run` line names the new one, its `hold` mark moving with it. A size above the
  ceiling or below 32 MiB is refused `buffer_refused` and changes nothing. The
  perturbation applies the size at once, and the standing run's marks move under it;
  a second takes the ceiling as no bound, and a size above it is held.
- **The run's `end` follows the worker's death**, watched by killing the stand-in worker
  with `SIGKILL`: the service writes `end` `closed` after its last line. The
  perturbation waits for a clean close, and the run never ends in the feed.
- **A verb finishes when its caller disappears**: a `load` whose caller is killed after
  the start step still loads, and `admin.log` records the outcome. Only a broken
  standard stream is pinned, by `a_broken_standard_output_never_ends_the_verb` and
  `a_broken_standard_error_never_ends_the_verb` in `tests/invocation.rs`; no test yet
  kills the caller or leaves `SIGHUP` at its default.
- **Save points are removed only at a clean unload, the oldest first**, watched by
  `only_a_clean_unload_removes_save_points`: seven ends of a run, and only the graceful
  one whose own save point is published removes. The perturbation leaves the directive
  out of the condition, and a forced unload removes.
- **A marked save point and the next load's stay, and a silent report counts**, watched
  by `src/save_points/kept/tests.rs`: the newest ten stay and the oldest goes first; a
  marked one is neither removed nor counted; the next load's stays at a number of one; a
  report that names no `idle_since` counts for itself, and loads that did nothing count
  once and keep every file. The perturbations remove the newest first, count the marked
  ones, rank each by its oldest line, count two neighbours as one, or count each file.
- **A removal cut short leaves a list that is true**, watched there by files gone with
  their lines standing: the list names each as not loadable, and a load that names none
  takes the newest. The perturbations count the ones that are gone, or drop every line
  whose file is gone.
- **A caller's hangup ends no child**, watched by a load whose terminal hangs up after
  the member is forked: it stands. The perturbation drops its `setsid`, and the hangup
  kills it.
- **A load killed at any point leaves its run locked**, watched by a load sent
  `SIGKILL` after the member is forked and before the worker is: the member holds the
  run lock, the next `load` refuses `AgentRunning`, and an `unload` ends the member and
  answers, two members never standing. The perturbation takes the run lock in the
  worker's child instead of before the first fork, and the next load starts a second
  member beside the first.
- **A load never ends an existing run**, watched by a `load` meeting a worker that
  answers `Unloaded` and by one meeting a worker that answers `Observe` only after the
  observation's bound: the first refuses `AgentRunning`, the second `Unanswered`, and
  each worker still runs. The perturbation lets the load end what holds the lock, and
  a live run dies under a load.
- **`unload` ends a run that never entered**, watched by a load killed between the
  start step and the enter: an `unload` finds the worker answering `Unloaded`, goes
  straight to the escalation, and answers once the lock is free, after which a `load`
  starts. The perturbation directs leave at the unentered worker and refuses on its
  answer, and the agent stays stuck until a person intervenes.

```graph
node: admin-start-step-holds-the-run-lock
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-start-step-holds-the-run-lock

node: admin-intake-admits-root-alone
kind: assertion
tag: perturbation

edge: asserts
from: weaver-admin
to: admin-intake-admits-root-alone
```

## 11. Open elections

Each names what settles it, and none is this Spec's to settle alone.

- **How an agent's lifecycle state is observed. Settled 2026-09-04** by the observation
  exchange of `weaver-admin-coordinator-contract` section 3, per issue #435: the
  coordinator loop answers its state from the run with the load's facts beside it,
  section 3 above says how `show` uses it, and `StateNotObservable` left the floor with
  it. The entry stood as: **How an agent's lifecycle state is observed, and what the
  `State` answer carries meanwhile.** Section 3 reports residency in the manager's own
  three values because that is what the init system can answer, and apex section 6's
  four states are the coordinator loop's to know. The two halves are one election: the
  manager's `active` covers both `Idle` and `Active` and its `failed` has no
  `AgentState` case, so `lifecycle-answer`'s `State` case has no producer for these
  verbs until an observation reaches the party that holds the run. **Settled by:** the
  observation exchange on `weaver-admin-coordinator-contract`, `Observe`, which supplies
  lifecycle state beside the enter, leave, and stop that contract already chartered,
  together with whatever `weaver-types` owes its enumeration once that exchange fixes
  what can be observed. The answer arrives with that contract's next opening rather than
  from a mapping this Spec could invent. - **The session-close cue and the enter
  question.** Charter section 10's two cells, settled by the human's ruling and the
  memory-and-state round respectively, carried here only so this list is complete. -
  **The log's field set and rotation policy.** Satellites of section 8, the fields a
  builder's choice with no cross-crate consequence, the rotation elected against a
  measurement of what accumulates. - **The service configuration's shape.** Section 9's
  file: its format and field list are a builder's choice bounded by what that section
  fixes, and the natural candidate is the same dialect the agent config elected, one
  syntax for everything the operator writes, per the common-syntax direction the
  composability batch recorded on the working list.
  - **`AgentState` and `LoadFacts` field lists.** The floor names the types in
  `lifecycle-answer` and their fields are satellites there, consumed here as drawn.
  `AgentSummary` left with `list` on the operator's ruling of 2026-10-02.
- **The act queue's bound.** Section 8's `acts.ndjson` holds the acts since the last
  load, unbounded, and each enter hands at most 256 records. **Settled by:** a
  measurement of how many acts fall between two loads on a running box, against which a
  bound and what an act past it leaves on the record are elected.
- **A join key between the service's run and this crate's act.** The service's answer
  names its run, and the record names the act's `act`, and neither names the other,
  since the root line carries no caller-chosen argument (section 2). A reader joins the
  two by agent, verb and time. **Settled by:** the operator's ruling, since carrying the
  service's run into the root program is a caller-chosen input to root, whatever its
  path.
- **The value the argument vector does not carry.** Section 6's vector carries the
  socket path, the two placed organ binaries, the SPU's the agent's own, the
  gate's socket in its door, the headroom where the root names it, the derived classify binary where one
  stands, and the derived launcher and grant file where the enter carries a loop, and
  the worker's remaining input is named here rather than routed, because routing it now
  would carry a value nothing reads: the assembled prompt's identity. The state member
  holds the identity the SPU makes resident as the session's prefix, the assembled
  prompt holds a second the loop reads, and whether those are one thing is the assembly
  question. **Settled by:** the assembly and distillation act. Until then the worker
  defaults it, which is why a load stands without it. The tool schemas are not such a
  value: the coordinator loop makes them from the enter's grants (`weaver-types-Spec`
  section 2.2).
- **The sandbox's hardening. Settled 2026-10-03**
  with the agent's departure from systemd (#50): hardening is the operator's to wrap
  around a packaged agent, with systemd, a container or anything else, and is not this
  framework's, per `weaver-admin-PRD` section 7. What the start step itself delivers is
  the floor: the agent's own uid and group, no new privileges across the exec, and a
  runtime directory only the agent and the operator reach. The template and
  `unit-properties` key that carried the rest retire. - **Whether a packaging restricts
  the agent's address families to `AF_UNIX`.** Open with a stated cost rather than
  required, per the ruling of 2026-08-05. It
  is **not** a restatement of the rule that no crate here exposes a network surface:
  that rule binds what these crates link, and this would bind what an agent's tools may
  reach, so an agent whose tools fetch anything would break under it. Settled by an
  operator who knows which tools their agents carry. **For the agent's shell #29 answers it at the shell
  itself**: the shell's child makes no socket of any family, `AF_UNIX` included
  (`weaver-gate-Spec` section 8.1). The question stands for
  the worker and its organs.
- **How the start step speaks to PID1** (section 6.1, the scope step, on the operator's
  rulings of 2026-11-07 and 2026-11-09 on #166). The call is one, `StartTransientUnit`
  with four properties, and its outcome is the start step's own reading of its cgroup,
  never the call's answer, so the election is the client alone. Three stand:
  - **An exec of systemd's own `busctl`, at a fixed path.** It adds no crate to section
    1's argued set, and it is the shorter abstraction this corpus prefers, a subprocess
    CLI over a library. Its path becomes a host requirement beside the `cgroup2` mount,
    and the helper is D2's, forked before the move and reaped before the confirm, its
    `--timeout` the scope bound so that its call ends within it, and the wall clock
    holding the helper itself to the same deadline and the helper's grace past it (6.1,
    the scope bound, #522).
  - **A D-Bus client crate.** A fourth external crate, with an asynchronous runtime
    beneath it, against a dependency set section 1 argues crate by crate.
  - **The D-Bus wire protocol by hand, over a `nix` socket.** No exec and no crate, but
    admin would own a marshalling and authentication codec for one call.

  **Settled 2026-11-10** by the operator's election of the exec of `busctl`, which
  #524 landed.

## 12. SELinux domains and types

**This section states SELinux once for every program of the agent**, on the operator's
approval of 2026-12-29, and other documents cite it. The module of section 12.6 holds
the domains, the types and the labels. What a program does itself at a start (12.3), and
what a later act enforces, are marked where they stand.

**Each of our programs has its own SELinux domain and our folders their own types.**
Account rights stay the first wall. SELinux adds to them and takes nothing's place. Our
domains are permissive: they record what they would refuse and block nothing. Fedora's
own policy stays enforcing. **Specified, not yet built:** later acts enforce one domain
at a time, the shell first, before an image is released.

All agents of one VM share these names. Their accounts keep them apart, as today.

### 12.1 The domains

The domains are these and no more.

| Domain | Program |
| --- | --- |
| `weaver_service_t` | the admin service |
| `weaver_sudo_t` | sudo, as the admin service starts it |
| `weaver_admin_t` | admin, run as root |
| `weaver_agent_t` | the worker |
| `weaver_loop_t` | the loop's launcher, and the operator's loop, in Python, that it becomes |
| `weaver_spu_t` | the model's program and the classifier |
| `weaver_state_t` | the state member |
| `weaver_gate_t` | the gate |
| `weaver_shell_t` | the shell, and each program that shell-con starts for a call |
| `weaver_shellcon_t` | shell-con |
| `weaver_admincon_t` | admin-con |
| `weaver_gatecon_t` | gate-con |
| `weaver_pairing_t` | the pairing |

The last three are the connectors' and the pairing's (`weaver-connectors-PRD`).

### 12.2 The types

The types are these.

| Type | On |
| --- | --- |
| one `_exec_t` for each program | `/opt/weaver/bin` |
| `weaver_conf_t` | `/etc/weaver` |
| `weaver_territory_t` | the agent's folder |
| `weaver_room_t` | the state member's room |
| `weaver_store_t` | the store of the agent's saved files |
| `weaver_home_t` | the agent's home |
| `weaver_log_t` | the logs |
| `weaver_run_t` | the sockets and run folders |
| `weaver_model_t` | the models drive |
| `weaver_cardcache_t` | what a card's driver keeps in memory |

### 12.3 The starts

**Each start below names the domain it wants**, so that a missing rule is refused. Our
programs set `no_new_privs`, and SELinux otherwise starts the child in its parent's
domain, silently, once domains are enforced. The parent writes the name for its next
exec, starts the child, which takes the name with the credentials it is forked with, and
clears it. One function of the floor does the three (`weaver_types::domain`). A refusal
says in plain words which program, from which domain into which, and which rules the
start needs: `allow <parent> <child>:process transition` and `allow <parent>
<child>:process2 nnp_transition`.

**A parent that runs in no domain of ours names nothing**, and its child starts as
before: SELinux is off, the module is not loaded, or the program lies in a folder that
takes no label of ours. The act that enforces a domain says what a start in no domain of
ours is then.

**The loop's launcher runs in the loop's domain from its start**, so its exec of Python
changes no domain and names nothing. The kernel clears a parent-death signal at an exec
that changes the domain, and Python could not arm it again, so the launcher arms it
(`weaver-coordinator-Spec` section 2.2).

| Parent | Children |
| --- | --- |
| admin, run as root | the worker, the state member at a load and at an install, shell-con, the gate-con command |
| the worker | the model's program, the classifier, the gate, the loop's launcher |
| the gate | the shell, whose child enters the domain by itself (below) |
| shell-con | Python, whose child enters the shell's domain by itself (below) |

**The shell's child enters its domain before its exec** (#997). A parent-death signal
does not live through an exec that changes the domain, and busybox cannot arm it again,
so a shell outlived a worker that was killed hard. The gate builds the name before the
fork. The child writes it into its own `/proc/thread-self/attr/current`, then arms the
signal, asks whether the gate still stands, lays its walls, and executes busybox, which
changes no domain. One function of the floor builds the change, and it is there for any
later parent whose program cannot arm the signal. A change that the kernel refuses ends
the child before its exec, and the refusal names the two rules: `allow weaver_gate_t
self:process setcurrent` and `allow weaver_gate_t weaver_shell_t:process dyntransition`.
The gate holds them, for that domain alone.

**A program that shell-con starts for a call enters the same domain in the same way**,
for the same signal, so the policy can hold it away from shell-con's own socket and
files. shell-con's Landlock domain grants nothing beneath `/proc`, so its child asks by
the kernel's call `lsm_set_self_attr` (`weaver-shell-con-Spec` section 6).
`weaver_shellcon_t` holds the same two rules, for that domain alone.

**What this gives up:** SELinux no longer proves that only busybox enters the shell's
domain, since the gate's own code and shell-con's may enter it. By the policy, the
shell's domain may do four things that the gate's may not: execute busybox, use the
descriptors and the pipes that the gate hands it, search and link the gate's keyring,
and tell the gate that it ended. So a gate that is broken wins nothing by entering it.

Three starts are not in the table, since none sets `no_new_privs`: systemd's of the
admin service, the service's of sudo, and sudo's of admin. The policy alone changes
their domain.

**The admin service starts sudo, and sudo alone starts admin for it** (the operator's
approval of 2026-12-30). The service listens to the connector, so what sudo needs is not
the service's: to become root, to write the audit record, and to have an account judged.
For the last, sudo starts Fedora's `unix_chkpwd`, which runs in Fedora's domain for it.
No domain of ours reads `shadow`. The service itself reads `/etc/passwd`, to look
the connector's account up by name as it starts. A person's own sudo is not touched.

**gate-con's domain has no right to change a file's owner.** The program opens the
network, and root runs it once to make the key. Admin gives that key to its group
(section 4).

**Admin may read the open files of every process in the agent's scope**, those of the
seven domains that stand there, since it finds the holder of the run lock so (section 3).
That takes the capability `sys_ptrace`, by which admin only reads. Refused, a forced end
would answer `LockHolderUnknown` and end nothing.

### 12.4 The labels

The labels follow these rules.

- Every type is declared with Fedora's own macros.
- Unit files and what systemd reads keep Fedora's types.
- The sockets get a run-file type.
- Each log gets the log type where admin opens it: `state.log` in state's room, the other
  three in the territory. The room gets its own type as a load makes it.
- An install runs `restorecon` on its folders once all of it stands, since a move keeps
  the old label. The making of an agent runs it on the agent's folder, and
  on the folder that one stands in, alone: a new disk's top folder holds no label.
- A state drive from another VM gets `restorecon` once at its adoption.
- The appliance's setup runs it on the models drive as it hands that drive to
  admin-con's account, and what is written into a folder takes the folder's label. A
  mount option would do the same for a drive, but a folder bound at the place takes
  none, and a drive whose option names a type the loaded policy lacks does not mount.
- What a card's driver writes into its folder in memory (section 6) takes
  `weaver_cardcache_t` as it is made, by a rule of the module.
- **Specified, not yet built:** any other tmpfs takes its label as a mount option, and
  its new files take it.

### 12.5 People and domains

**Specified, not yet built:** a person exists only in Weaver Web, and a person's ID
grants nothing on the VM. People, roles and grants reach the VM through admin-con alone,
never through gate-con. This table links role, connector, account and domain. The roles
are Weaver Web's, and not those of the sudo rules in section 2.

| Role | Connector | Account | Domain |
| --- | --- | --- | --- |
| admin (setup and connections) | admin-con | `weaver-admincon` | `weaver_admincon_t` |
| operator, to load and stop | admin-con, then the admin service | `weaver-admin` | `weaver_service_t` for the service, `weaver_sudo_t` for its sudo, `weaver_admin_t` for admin as root |
| operator, to talk | gate-con | `weaver-gatecon` | `weaver_gatecon_t` |
| observer, to read | admin-con | `weaver-admincon` | `weaver_admincon_t` |
| nobody (the agent itself) | none | `weaver-<agent>` | `weaver_agent_t` |
| nobody (the agent's shell) | none | the agent's, as the shell runs today | `weaver_shell_t` |

### 12.6 The module

**One module, `weaver`, declares all of it.** Its source is `deploy/selinux/`:
`weaver.te` the types, the domains and the starts, `weaver.fc` the labels, `weaver.if`
empty. It is built with the stack, from Fedora's own macros, on the machine that builds
(`selinux-policy-devel`, `m4` and `make`). The machine that runs the agent needs none of
the three. A carry set holds it as `selinux/weaver.pp`.

**An install loads it once the stack stands, before the admin service starts**, and then
labels every folder of ours that stands. **Root loads its own copy**, made in a folder
that root alone reaches and compared with what was built, or with what the carry set
holds once root has checked it. A module that does not load, or a folder that takes no
label, refuses the install in plain words. An update does the same at every `--install`,
whatever else it finds unchanged, and a refusal there rolls the update back. The
rollback leaves the new module loaded, since it blocks nothing, and labels what it put
back.

**The module must load on the policy that the machine runs.** Built with the macros of a
newer one, it may ask for something that the machine's policy lacks. So the build states
the version of its macros, as `selinux-policy` in the install tuple and in a carry set's
half of it, and it is built with the version that the appliance runs. The refusal of a
module that does not load names both versions.

**The engine's libraries take Fedora's own label for a library**, which its policy gives
`/opt/weaver/lib`. An install puts it right, since a file placed from a temporary folder
keeps that folder's label.

**The labels stand on the default folders**, and on `/mnt/weaver/state` and
`/srv/weaver-state`, where the appliance's setup keeps the agents. An install under another prefix, or an
agent under another agent directory, keeps Fedora's types there. That blocks nothing
while the domains are permissive. The act that enforces a domain says what such a folder
needs.

**A card's device gets its label as it is made.** Fedora's policy names the devices that
it labels so. The card's driver makes three more, `nvidia-uvm-tools`, `nvidia-cap1` and
`nvidia-cap2`, and without a rule they keep the label of every unknown device. The module
names them, with the label that Fedora's own table gives their paths, and grants nobody a
right by it. No domain of ours has a rule for a device with no label of its own.

**Where SELinux is off nothing is loaded and nothing labelled**, and the plan says so.
Where it is on and `semodule` or `restorecon` is missing, an install, an update and
`create-agent.sh` refuse before they change anything and name the package to install.

**The take-down leaves the module loaded** and prints the command that removes it. A
program of ours that still ran, a connector among them, would be left with no valid
domain, and Fedora's enforced policy then blocks it. The next install loads its own
module over the one that stands.

### 12.7 What a machine is asked

**`deploy/selinux-record.py` asks a machine two questions**, as root, for a trial and
never in normal use. No install lays it and no program of ours runs it: a person copies it
to the machine, with `selinux.sh` beside it.

| Asked | Answered by |
| --- | --- |
| Does each program run in its own domain, and does each name have its label? | `check`, which changes nothing |
| What would our domains refuse? | `start`, then a use of the agent, then `stop` |

`check` reads each process that runs a program of ours or belongs to an agent's account.
A start that fell back into its parent's domain is seen there. It then asks `restorecon`,
which changes nothing here, for each name with a label other than the module's. An agent
named to it must be loaded, and a machine where no process of ours runs gets no answer,
so that an empty look is no pass.

**The record.** A permissive domain records each kind of refusal once, and Fedora keeps
some out of the record altogether. `start` turns those rules of Fedora's off, which loads
the policy anew and lets each kind be recorded again. `stop` turns them on again, where
no record is open or our module is gone too. Only a folder that it cannot make keeps the
record open, for another try. It writes the records and a list with one line for each kind that
touches a type of ours.

**A list that is not whole says so.** `start` and `stop` each write a mark into the audit
log. `start` refuses where the mark does not arrive, since the log is then stopped or
full. `stop` marks its list where either mark is missing, where auditd was stopped or
started between them, or where the kernel counts lost records. **It does not see a policy
that someone else rebuilds meanwhile** (`semodule -B`), so nobody does that in a trial.

**An audit log must go on where its disk is full.** Fedora's auditd suspends itself then
and does not wake up. An image sets `admin_space_left_action` and `disk_full_action` in
`/etc/audit/auditd.conf` to `rotate`, so that the oldest file goes.
