# weaver-gate - Spec

**Status:** MERGED. Cut 2026-08-02, sixth of the Spec pass, specced then to the
lifecycle half. It specifies the relay at section 4 and the shell execution and the
shell-con's dial at section 8 as well. Code is written against it under the gates of
Working Process section 6.

**Date filed:** 2026-08-02
**Document ID:** `weaver-gate-Spec`
**Parent:** `weaver-gate-PRD`
**Editorial:** Per the Working Rules.
**Landing PR:** #533

---

## 0. What this document is

Build instructions for `weaver-gate`: the binary's layout, the seam end's
adoption, the hook's mechanics, the predicate at accept, and the elections a
builder would otherwise invent. It is derived from `weaver-gate-PRD` and from
the two contracts this crate is party to, `weaver-coordinator-gate-contract` and
`weaver-gate-world-contract`, together with `weaver-organ-channel`, the drawn
material the first of them draws.

Level discipline. The charter says what the crate needs and why. This document
says how it is represented, and per gate G2 it elects against grounds the
charter and the contracts state rather than developing grounds of its own.
Where this document and the charter disagree the charter yields nothing.

**This document declares its crate's assertion records,** per Document Format
sections 3 and 4 as of the notation of 2026-08-03. The charter stays the source
of this crate's node, its parent edge, its one floor link, and its one declared
seam, and a Spec that restated them would give the mapper two sources for one
record, per Document Format section 1. What this document sources is the claims
code must conform to, declared at the clauses that argue them rather than
gathered in one place, per that format's section 6, and `asserts` runs from the
crate rather than from this document, which is why the document needs no node of
its own. **What this document leans on and does not argue is declared by the
crate that argues it,** and carries no record here. The descriptors' numbers and
the fork discipline that leaves this process two inherited descriptors, the channel
end and the means to place its executions in their containment (#111), are
`weaver-coordinator-Spec`'s, per its sections 2.2 and 8. The floor's three
exhaustive wire enums, `PeerIdentity`'s missing `Deserialize`, the socket-type
election with the boundary and truncation tests it owes the pair-creating
crates, and the one policy function with denial before permission are
`weaver-types-Spec`'s, per its sections 3, 4.2, and 4.3. A node declared twice
is the one-name-two-nodes defect that format forbids, and a reliance stays prose
because a citation is what it is.

**It is written from the merged corpus alone,** per the ruling of 2026-08-01
that keeps the old tree's Specs out of the Spec pass.

**The bound is the charter's own half-chartered line, and the line has
moved.** What is fully specifiable is the raise and the lower, the boundary
predicate, the process facts, and the turn half the charter's act of
2026-08-02 landed and section 4 charters: the turn exchanges, the relay's
interior, the line bound, concurrency against the one-turn loop, and drain on
stop. **What still defers is section 7's register and not a second list
here.** Two lists for one set is the duplication G5 refuses, and it is why
this clause and that one disagreed on three entries until 2026-09-15. Each
entry there is named rather than omitted, per charter section 8: an omission
and a deferral read alike to a later reader and only one of them is a
decision.

## 1. The crate

**One binary.** The gate is its own executable, forked and exec'd by the
coordinator loop during the enter fan-out, per apex section 12, and no other crate
links it. **The bin target does link the lib target beside it,** which is
this crate's own wiring rather than a consumer's reach. What
`tests/manifest.rs` pins is the forward half, that no organ appears in this
crate's own resolved tree at any depth. **The reverse half is review's, and
no instrument in this crate holds it:** a workspace member adding
`weaver-gate` to its dependencies would leave every one of those tests
passing. Buying it wants a reverse walk or a workspace-wide manifest scan,
and it is not bought here.

```graph
node: gate-one-binary
kind: assertion
tag: manifest

edge: asserts
from: weaver-gate
to: gate-one-binary

edge: grounds
from: gate-one-binary
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**Layout.** One module per obligation, with the lib target beside the entry.

    src/lib.rs      the module roots, and the target the bind-shape pins run under
    src/main.rs     entry, the serve loop, and the dispatch, sections 2 to 4
    src/channel.rs  adoption with the two hygiene sets, the framed send and recv
    src/hook.rs     the instruction's resolution, the bind, the predicate, section 3
    src/relay.rs    the pass-through, section 4
    src/tools.rs    the shell execution, section 8, and shell-con's dial, section 8.2
    src/tools/      the submodules of `tools.rs`: the cgroup handles, the shell's
                    confinement, the answer's cut and shell-con's dial

Six files beside the submodules under `src/tools/`. **`channel.rs` is the seam end and
it performs both hygiene sets**, `adopt` clearing the dumpable flag and setting
close-on-exec and electing the parent-death signal before the first read, per section
2, with the framed send and recv and the fault render over descriptor 3 beside them.
`main.rs` calls `adopt` and holds no set of its own: what it holds is the
serve loop of section 4, the dispatch that drives the raise and the lower of
section 3, and the response routing, which is why its line reaches three
sections and why it does not read to wiring and nothing else.

**The lib target exists so the pins can execute.** `lib.rs` is not an API for
a consumer. Section 6's bind-shape pins are compile-fail doctests, cargo
collects doctests from lib targets alone, and a bin-only crate would carry
them as text that never runs. **So the target's presence is a precondition of
an instrument this document claims,** and it is asserted rather than assumed:
fold the modules into the binary and the pins stop being collected while
every other gate still passes, which is the reading that converts unenforced
into documented as enforced.

**The claim is about doctest collection and not about the `[lib]` table**,
and the distance between the two was measured rather than reasoned to. Cargo
auto-discovers `src/lib.rs` whether or not the table is written, so reading
the manifest for `[lib]` fails on a removal that changes nothing. Keeping the
target and setting `doctest = false` stops `cargo test -p weaver-gate` running
the pins with the target still standing, so reading only that a lib target
exists fails the other way. The instrument reads `cargo metadata` and asserts
two things: a target of the lib family, and its `doctest` field true.

**A third way out is the compiler's and not the instrument's.** The pins are
doctests on `hook.rs`, and a `hook` that left the lib's module graph would
carry them out, but `relay.rs` takes `crate::hook::Admitted`, so the removal
is a compile error rather than a silent unenforcement. Making the module
private is not that removal: measured 2026-09-15, a private `hook` with a
re-export builds and the pins are still collected, so an assertion on the
`pub` would fail while the property held.

**Two removals nothing here reaches, stated rather than left to be
discovered.** A doctest deleted from `hook.rs`, and the pins moved to a
module no target compiles. Both want an inventory of the collected doctests,
which a test in this crate cannot take: `cargo test --doc` inside a `cargo
test` waits on the build lock, and a hang is the one failure a watch cannot
report, which is the reasoning section 3 applies to the umask lock. **The
limit is the accepted one and the claim is drawn to it**, this clause saying
collection is possible rather than that the two pins were collected.

This clause is where the reasoning lives and the manifest, `lib.rs` and the
test cite it rather than restating it, per gate G5. **It develops a criterion
the charter does not carry**, and it stays here rather than landing in the
charter under G2 because what it elects is the representation's own
mechanics - which cargo target this crate declares so that an instrument this
document already claims can run - and not a reason the crate needs
something.

```graph
node: gate-lib-target-exists
kind: assertion
tag: manifest

edge: asserts
from: weaver-gate
to: gate-lib-target-exists
```

**Edition and toolchain.** Edition 2024 on the pinned nightly, no nightly
feature used.

**The dependency set is one internal crate and three external ones.**
`weaver-types` is taken **without its `config` feature**: this crate reads no
configuration file, per charter section 3, the gate instruction arriving over
the seam instead, so no parser enters a process whose whole argument is that
it holds little, which is the thinness the feature gate exists for, per
`weaver-types-Spec` section 1. It is the charter's one floor link and the
whole internal set. **`weaver-traits` is not taken.** It joined with the tool
workflow's opening act as the tool contract's executor and left with the tool
boundary ruling of 2026-08-18: the shell is this crate's own verb, dispatched
with no table, so the trait has no consumer here, and
`weaver-coordinator-gate-contract` section 7 draws nothing from it.
`serde_json` encodes and decodes the seam's envelopes and touches no client
byte, because the client's line is octets this crate must not read, per the
opacity rule. `serde` is taken for one visitor: shell-con's answer is read
member by member, so a member given twice refuses, where a map would keep the
last. It is already in the resolved tree through `serde_json` and the floor,
so it adds no crate. `nix` is the OS surface for what the standard library does not
give, on the grounds `weaver-coordinator-Spec` section 2.4 argued. The calls are
`send` and `recv` for the framed exchange over descriptor 3 with `fcntl` for
its close-on-exec, the two `prctl` sets of section 2, `poll` for the serve
loop of section 4, `umask` around the bind for the mode election of section
3, `getsockopt` for the peer credential with `getuid` for the predicate it
feeds, `User::from_uid` for the home the shell starts in, which comes from
the account database because there the uid's home is a fact rather than a
variable the agent's environment may or may not carry, and, for section 8, `waitid` for the reap, `poll` on the channel end in the supervision
wait's slices, `prctl`, `getppid`, and `openat` with `write` in the shell's child before
its exec (the parent-death signal, the check that its parent still stands, and the move
into `tools/`), `fstat` and `fstatfs` at entry on the handle at descriptor 4 (a
directory on the `cgroup2` filesystem), the
write of `tools/cgroup.kill` that ends an execution, and a read of `tools/cgroup.events`
for the wait on its emptying (`weaver-admin-Spec` section 6.1). **Every one of
`tools/cgroup.procs`, `tools/cgroup.kill` and `tools/cgroup.events` is opened by
`openat` beneath the handle at descriptor 4, never by path.** **shell-con's dial adds**
(section 8.2): `socket` and `connect` for an `AF_UNIX` stream to the grant's socket,
`getsockopt` for `SO_PEERCRED` on the client side of that connection, `send`, `recv` and
`poll` for its lines and the wait, `fstat` and `fstatfs` at entry on the handle at
descriptor 5 with `fcntl` for its close-on-exec, and `openat` beneath it, never by
path, for the shell-con cgroup's `cgroup.kill`, which a loss writes, and its
`cgroup.events`, which the wait reads. **The shell's
confinement of #29 adds** (section 8.1): `getrlimit` at the raise and `setrlimit` in the
child, `open` with `O_PATH` (and `O_NOFOLLOW` for the two granted paths) and `fstat` on
those descriptors at the raise, `prctl` for
`PR_SET_NO_NEW_PRIVS` and for the seccomp filter (`PR_SET_SECCOMP`), all `nix`'s or
`libc`'s by name, and **one stated exception to "no raw `libc`"**: the three Landlock
calls (`landlock_create_ruleset`, `landlock_add_rule`, `landlock_restrict_self`) made by
number through `nix`'s re-exported `libc`, since `nix` 0.31 has no Landlock and
`libc` carries their numbers but not `linux/landlock.h`, whose structures this crate
states itself. It adds no dependency, the precedent being `weaver-coordinator-Spec`
section 1's pidfd exception, and the ruleset is built in the parent, wrapped at once
as an owned descriptor, so the child's `pre_exec` makes only the restriction and the
filter's load.
**The bind, the listen and the accept are not among them.**
`UnixListener::bind` is the standard library's and creates and binds and
listens in one call, per section 3, which is the shape the one bind site
pins. The list is closed over this crate's production paths and excludes the
`socketpair` its own unit suite builds fixtures with, a list that omits a
call being a surface this document understates and a builder discovers.

```graph
node: gate-floor-link-types-without-config
kind: assertion
tag: manifest

edge: asserts
from: weaver-gate
to: gate-floor-link-types-without-config

edge: grounds
from: gate-floor-link-types-without-config
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**No async runtime, no logging crate, nothing else.** The lifecycle traffic
is two exchanges and the turn traffic is served by `poll` and a serial loop
per section 4, so nothing here needs an
executor, and this crate writes no account of anything, per charter section
1: a logging crate would be a second author's first step. The absences are
checked by the build-time `cargo tree` assertion the floor Specs share.

```graph
node: gate-no-runtime-no-logging-no-yaml
kind: assertion
tag: manifest

edge: asserts
from: weaver-gate
to: gate-no-runtime-no-logging-no-yaml
```

## 2. The seam end, and the process facts

**The channel end arrives at descriptor 3, inherited rather than
re-decided.** `weaver-coordinator-Spec` section 2.2 elects the number and owes it
to this document, and this document takes it: the exec'd binary finds its
channel end at 3, the first after the standard streams, and wraps it as an
owned handle at entry. **Beside it, at 4, is a further descriptor, the
handle on the agent's `tools/` cgroup** beneath which section 8 opens `tools/`'s files
(`weaver-admin-Spec` section 6.1, #111), required to be a directory on the
`cgroup2` filesystem, since a plain directory holding files of the same names would
let a shell run outside any cgroup while every kill read as contained, and otherwise
every directive refused `BoundaryUnverified`, wrapped the same way and marked
close-on-exec at entry as 3 is, so no shell inherits it: it stays open across the shell's fork, for the child's move,
and closes at its exec. **Where the enter carries shell-con's grant, at 5 is a third,
the handle on shell-con's cgroup** (`weaver-coordinator-Spec` section 2.2,
`weaver-admin-Spec` section 6.1), beneath which section 8.2 writes the shell-con cgroup's
`cgroup.kill` and reads its `cgroup.events` at a loss. It is judged as 4 is, a directory
on the `cgroup2` filesystem by `fstat` and `fstatfs`, since a plain directory would let
a lost shell-con's request run on while the kill read as contained, and otherwise every
directive refuses `BoundaryUnverified`, wrapped the same way. It is marked
close-on-exec at entry, so no shell and nothing the gate forks inherits it. A raise
that carries shell-con's grant with nothing at 5 refuses `BoundaryUnverified`, and a
raise without the grant leaves 5 unused. These are the only descriptors this process
begins with beyond the standard streams, 3 and 4 always and 5 where shell-con is
granted, per the fork discipline of
`weaver-coordinator-gate-contract` section 1, which makes a build in which this
crate holds a trace, coordination, or residency handle broken whether or not
it uses one. That property is the coordinator loop's to enforce at the fork and this
crate's to rely on, and the reliance is stated rather than re-tested here,
the enforcing test living in section 8 of the coordinator loop's Spec. **The wrap is not
a formality.** Descriptors are owned types end to end in this crate, the
listener and the accepted connection of section 3 included, so no raw number
outlives the thing it names and no close happens twice.

```graph
node: gate-descriptors-owned-types
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-gate
to: gate-descriptors-owned-types
```

**Entry performs two hygiene sets and one election, before the first read.**
The dumpable flag is cleared and the channel end is set close-on-exec, both
sets and never checks, per charter section 7 and the set-not-check rule of
`weaver-organ-channel` section 2. **Close-on-exec answers a planned fork and
not only a compromise's exec.** This crate forks and execs a shell at every
invocation of the shell, per section 8, so without the flag
descriptor 3 - the channel to the coordinator loop - is inherited by a child process
running a command the model chose, which is the adversary the whole boundary
is built against handed the interior's own handle. An earlier form of this
clause reasoned from this crate spawning nothing, which was true when it was
written and stopped being true when the shell landed on 2026-08-18. The rule
is unchanged and its reason is now load-bearing rather than precautionary,
and it still costs one call. The election is the parent-death signal, which
the charter leaves
to this Spec: taken, one `prctl` naming `SIGTERM`, with its guarantee stated
at the width the kernel gives it and no wider. The signal fires on the
termination of the thread that forked this process, not of the coordinator
loop's process, verified by both seats against a live kernel with the forking
thread exited and the process fully alive. So the backing is real exactly
while the gate is forked from a thread of the coordinator loop whose lifetime is the
worker's, an obligation owed to `weaver-coordinator-Spec` the way descriptor 3
was owed in the other direction, filed on the working list: that Spec's
everything-on-the-caller's-thread posture already implies it, and the
sentence makes it a stated constraint a later threading change must answer.
It backs the closure observation rather than replacing it, the requirement
standing on closure alone per charter section 4, and it covers the window
where the gate is blocked anywhere other than the channel read, for as long
as that constraint holds. **The backing is review's by election and not by
impossibility,** the third walk's test reaching the closure half alone. A
double of the coordinator loop that forks the gate from a thread of its own
and then ends that thread while its process lives and holds its channel end
open produces the condition the signal keys on, which is the case both seats
compiled on 2026-08-02 to narrow the guarantee in the first place, so the
reach exists and this suite simply does not buy it. The signal's presence, the
width of its guarantee, and the thread-lifetime constraint the backing rests
on are review's on that ground, while the closure requirement they back is the
walk's, which is the same split the bind-site absence takes in section 3.
**The channel end's close-on-exec is review's on that ground and not a
weaker one,** an `fcntl` reading it as cheaply as a `prctl` reads the flag
set beside it: the two hygiene sets differ in the instrument bought, walk 2
taking the flag, and not in the instrument available.

```graph
node: gate-dumpable-flag-cleared
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-dumpable-flag-cleared

edge: grounds
from: gate-dumpable-flag-cleared
to: axiom-floor-is-vocabulary-behavior-is-socket

node: gate-channel-end-close-on-exec
kind: assertion
tag: review

edge: asserts
from: weaver-gate
to: gate-channel-end-close-on-exec

edge: grounds
from: gate-channel-end-close-on-exec
to: axiom-floor-is-vocabulary-behavior-is-socket

node: gate-parent-death-signal-thread-scoped
kind: assertion
tag: review

edge: asserts
from: weaver-gate
to: gate-parent-death-signal-thread-scoped
```

**The exchange service is a serial loop over the channel.** Directives
arrive as `OrganEnvelope` JSON, one message per envelope, on the
`SOCK_SEQPACKET` end the coordinator loop created, and this crate carries the
election's receive obligation as every receiving crate does, per
`weaver-types-Spec` section 4: the buffer is sized to the 64 kibibyte
envelope bound, a read returning with `MSG_TRUNC` set is a channel fault and
never a message, and the same bound is asserted on this crate's sends. A
directive out of order for the channel's state answers `OutOfOrder`, per
`weaver-coordinator-gate-contract` section 3, and the state has four positions,
before-raise, raised, draining and lowered, the last terminal, per the gate state of
the lifecycle state table approved by the operator on 2026-10-09, recorded on #1, whose
text is `weaver-admin-Spec` section 3. Draining is the graceful unload's, between
`Quiesce` and `Lower` (`weaver-admin-Spec` section 3, the graceful unload, steps 2 to
5).

```graph
node: gate-truncation-is-a-fault
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-truncation-is-a-fault

edge: grounds
from: gate-truncation-is-a-fault
to: axiom-floor-is-vocabulary-behavior-is-socket

node: gate-out-of-order-refused
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-out-of-order-refused

edge: grounds
from: gate-out-of-order-refused
to: axiom-contract-is-a-complete-interface

edge: grounds
from: gate-out-of-order-refused
to: axiom-harness-integrates-by-the-loop

node: gate-channel-state-three-positions
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-gate
to: gate-channel-state-three-positions

edge: grounds
from: gate-channel-state-three-positions
to: axiom-contract-is-a-complete-interface
```

**Closure is death, and the response is the charter's.** A read that returns
closure means the interior is gone: this crate closes its listener if one
stands and exits, per charter section 4, never treating closure as an
answer, per the drawn material.

```graph
node: gate-closure-is-death
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-closure-is-death
```

## 3. The hook

**The instruction is resolved, never interpreted beyond its fields.** The
raise directive carries the `gate-instruction` the operator declared and
admin validated, uninterpreted by the coordinator loop, and beside it the socket the
coordinator loop supplies, per `weaver-gate-PRD` section 2. This crate consumes exactly
four things: that socket path to bind, the access rule the predicate judges
against, and **the shell's grant** where the declaration elects the shell (#29):
present or absent, and where present the busybox path and the commands directory admin
authored, section 8.1 building the shell's ruleset from it, and the answer's bound,
which section 8 cuts to, and, where the declaration elects a shell-con tool, **the
shell-con's grant**, section 8.2. An absent shell grant is no shell: an execution naming
`sh` refuses by name with nothing run (section 8). Where the shell's grant is present,
the raise reads the Landlock ABI and refuses `BoundaryUnverified` below 6 (section 8.1,
failing closed). **The socket and the rule arrive as two fields because they have two
authors**, the rule being the operator's election and the path being the program's
deployment fact, and a single field carrying both would put the operator's name on a
value they do not choose. The field list is the floor's satellite, per section 6, and
the demand stated here is what that satellite must carry.

```graph
node: gate-instruction-two-fields-consumed
kind: assertion
tag: review

edge: asserts
from: weaver-gate
to: gate-instruction-two-fields-consumed
```

**The client socket is `SOCK_STREAM`, elected on its contract's framing.**
`weaver-gate-world-contract` section 2 fixes
newline-delimited JSON, one request per line, so the newline is the framing
and a boundary-preserving type would carry a second framing under the
first. A stream is also what a local client's ordinary tooling dials, which
is the audience that contract names. The opposite election from the organ
channels, principled the same way twice now, per `weaver-admin-Spec`
section 2.

```graph
node: gate-client-socket-stream
kind: assertion
tag: review

edge: asserts
from: weaver-gate
to: gate-client-socket-stream

edge: grounds
from: gate-client-socket-stream
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**The bind takes the path as given and refuses what it finds in the way.**
The socket is created with the close-on-exec flag in the creating call and
bound to the instruction's path. A path already occupied refuses the raise
with `BindFailed` and the reason carried, and this crate unlinks nothing:
the path is the operator's artifact, a stale socket left by an unclean
death is the operator's to clear, and a gate that deleted filesystem
entries to make room for itself would hold an authority its charter never
grants. Ready is answered only after both the bind and the listen have
returned, which is what makes ready a fact about the listener, per
`weaver-coordinator-gate-contract` section 2. **`hook.rs` exposes the crate's one
bind site,** taking the instruction's path, and a listener built anywhere
else in this crate is out of bounds. The two named shapes are pinned by the
compile-fail doctests of section 6, because an absence is what a runtime test
structurally cannot demonstrate, **and the general prohibition stays
review's,** a pair of doctests reaching the shapes they name and not the open
set of every way a path becomes a listener. The pinning and the prohibition
are two records for that reason, per section 6.

```graph
node: gate-ready-follows-bind
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-ready-follows-bind

edge: grounds
from: gate-ready-follows-bind
to: axiom-contract-is-a-complete-interface

node: gate-unlinks-nothing
kind: assertion
tag: review

edge: asserts
from: weaver-gate
to: gate-unlinks-nothing

node: gate-one-bind-site
kind: assertion
tag: review

edge: asserts
from: weaver-gate
to: gate-one-bind-site

edge: grounds
from: gate-one-bind-site
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**The socket's mode is the boundary's election, not the umask's.**
`UnixListener::bind` sets no mode, so the file lands at `0777 & ~umask` and
the access control of the agent's front door is decided by whatever umask
the process inherited. The raise holds a umask denying every bit to others
across the bind, so the figure is this crate's and travels with it.

**The election is not a tightening in every direction, and saying so plainly
matters more than the story it replaces.** Against the two boxes measured on
2026-08-28 it narrows - `0777` and `0775` both become `0770`. Against the
common umasks it widens the group's reach:

| umask | before | after |
|---|---|---|
| `0022`, the usual default | `0755` | `0770` |
| `0002` | `0775` | `0770` |
| `0077`, a hardened default | `0700` | `0770` |

Connecting needs the write bit, so at `0022` the group could not connect and
now can, and at `0077` the socket was the owner's alone. **That is the
intent and it is conditional.** The caller the agent's access rule declares, per
`weaver-gate-world-contract` section 1, reaches the socket by membership in the
agent's gate group `weaver-<agent>-gate`, which is what `0770` is for. **The
socket is bound in the gate's door**, `<coordination-root>/weaver.run/<agent>/gate/`,
which admin's start step lays owned by the agent's account and grouped to the gate
group, `2750`, per `weaver-admin-Spec` section 6, so the setgid bit gives the socket
the door's group and not the binder's. The binder runs as the agent's uid and holds
neither the gate group nor root, and its own uid is denied at `accept` by
construction, below. The whole boundary therefore rests on the gate group being one
agent's own, its one member the agent's declared caller. **The box's gate-con account
is a member of the gate group of every agent whose rule names it, and of no agent's
own group**, so each gate group stays one agent's while one account outside every
agent holds them all, and the membership gives it the door and nothing else: neither
the agent's tool home nor its runtime directory. A dev run outside the start step has
no such guarantee and no such boundary.

**The election is made in the creating call and not on the path
afterwards.** A `chmod` after the bind would answer the same question and
open three others. `bind` also listens, so between the two calls the socket
is live at the inherited mode and connections queued there are served. The
`chmod` would go by path, and the adversary this crate's reference walk
names is a tool running as the agent uid, which owns the gate's door:
in that window it can unlink the socket and point the name elsewhere, so
the `chmod` lands on a decoy while the real socket keeps the umask's mode
and the raise reports an election it did not make. And a `chmod` that
failed would return after the pathname exists, leaving a file this crate
unlinks nowhere - so `gate-refused-raise-holds-nothing` would stop holding
and every later raise on that path would answer `Address already in use`
until the next load cleared the door.

**The umask is process-global, so the guard serializes on it.** Two raises
on one process would otherwise interleave their save and restore and the
socket would land at whatever the loser inherited, which is the same defect
one level up. A gate organ raises once and meets no contention, and the lock
costs nothing while removing the case.

**The lock is reentrant within a thread, and that is a property of the
mechanism rather than a convenience.** It serializes threads, and a thread
cannot interleave with itself, so a nested acquire on the holding thread is a
no-op. Without that, a caller holding the umask and raising inside - the
natural shape, since the scoped accessor is offered for exactly the callers
that must set the umask around this crate's use - takes one non-reentrant
mutex twice on one thread and waits on itself forever. **The failure is a
hang and not a refusal**, so no socket stands, nothing is recorded, and the
test harness reports a killed binary rather than a defect. A watch on it
therefore runs the nested raise on its own thread against a timeout, a
deadlock being the one failure a test cannot observe from inside.

```graph
node: gate-umask-lock-is-reentrant-within-a-thread
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-umask-lock-is-reentrant-within-a-thread
```

**The watch is the removal of the umask guard**, not of a mode call: with it
gone the socket binds at shell-con's own umask and the test reports `0777`.
Naming the removal matters because a property and its failure path are not
the same thing, and this act's first form was watched on a call that no
longer exists. **This
is not a hypothetical drift**: on 2026-08-28 one build bound `0777` on one
box and `0775` on another, the two holding different ambient umasks, and
neither figure was anyone's election.

Connecting to a Unix socket requires write permission, so denying the write
bit outside owner and group is what excludes a uid. The read and execute
bits others would hold under a laxer mode buy them nothing on a socket. The
declared caller reaches the socket through membership in the gate group,
which is the provisioning already owed, and no one else reaches it at all.

**Two locks, answering different adversaries.** The mode stops a stranger
from reaching the door, and the credential check below stops one who does. A
boundary resting on the credential alone would still let any local uid
spend this process's accept loop, and one resting on the mode alone would
trust the filesystem with a judgment the rule owns. Neither is redundant,
which is the reasoning `weaver-coordinator-PRD` section 5 applies to the trace
descriptor's two locks.

```graph
node: gate-socket-mode-is-the-boundarys-election
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-socket-mode-is-the-boundarys-election
```

**Every connection is authenticated at accept, before any byte is read.**
The accepting call sets close-on-exec on the connection, the peer's
credential is read with `SO_PEERCRED`, and the identity is judged by the
floor's one predicate against the instruction's rule. **The peer's groups are read
beside it**: the primary gid `SO_PEERCRED` reports, together
with the supplementary groups `SO_PEERGROUPS` reports, each once in ascending order,
into `PeerIdentity`'s `groups` (`weaver-types-Spec` section 3). The gate reads
`SO_PEERGROUPS` into a buffer of 64 groups first, and where the call answers `ERANGE`
with the length it needs, once more into a buffer of that length, at most `NGROUPS_MAX`
(65536) groups; a second `ERANGE` is a failed read (below). The rule is the one the
raise carries,
which the coordinator loop derived from the agent's `routes` at load
(`weaver-coordinator-gate-contract` section 2, `state-management-spec-15` VB-ROUTE). A
peer no route names fails the predicate and is refused by closure before any byte is
read, as every refused peer is. A `getsockopt` for the groups that fails refuses the
peer the same way, since a group the gate could not read must not admit or deny by
guess. Verified on the
admin Spec's pass and relied on here: the credential on an accepted
connection reports the connecting peer's own uid, gid, and pid.

```graph
node: gate-authenticated-at-accept
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-authenticated-at-accept

edge: grounds
from: gate-authenticated-at-accept
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**The agent uid is denied by construction, not by configuration.** This
process runs as the agent uid, so it knows the one uid the boundary exists
to exclude: its own. The deny set the predicate judges is the instruction's
rule with this process's own uid added at raise, unconditionally, so no
operator mistake in the rule can readmit the agent, denial winning over
permission per `weaver-types-Spec` section 3. A peer that fails is refused
by closure before any content is read, per `weaver-gate-world-contract`
section 5, and nothing is written to it, an admitted-looking answer to a
refused peer being a conversation the boundary already declined.

**A rule naming more than 16 gids refuses the raise**, on the planning seat's review
of 2026-12-17 (found in review). A frame's `dialer_groups` holds at most
`GROUP_ROUTES_BOUND`, 16, and the line bound of section 4 holds only while it does.
The declaration's parses refuse such a rule (`weaver-types-Spec` section 3), but they
are one path of several that build a rule, so the raise judges the count itself,
before the bind, and answers `ConfigInvalid` naming
`gate-instruction.access-rule.allowed-gids`. Nothing is held, as after a
`BindFailed`.

```graph
node: gate-agent-uid-denied-by-construction
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-agent-uid-denied-by-construction
```

**The listener closes first and every answer confirms after.** At a graceful unload
the listener closes at `Quiesce`, and at a forced one at `Lower` from the raised
position; either way stopped is answered only after every close has returned, per the
contract, so nothing new can arrive anywhere in the interior once the coordinator loop
proceeds. What happens to an accepted connection at the quiesce and the lower is
section 4's and is chartered rather than deferred, per charter section 13.3.

```graph
node: gate-stopped-follows-close
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-stopped-follows-close

edge: grounds
from: gate-stopped-follows-close
to: axiom-contract-is-a-complete-interface
```

**A refusal leaves nothing held.** A failed bind holds no listener and no
half-bound socket, so the aggregate's rollback has nothing of this crate's
to unwind, per charter section 5, and the refusal is answered rather than
exited on, a party that exited replacing a typed reason with an observed
death.

```graph
node: gate-refused-raise-holds-nothing
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-refused-raise-holds-nothing

edge: grounds
from: gate-refused-raise-holds-nothing
to: axiom-harness-integrates-by-the-loop
```

## 4. The relay, chartered

**This section closes what the cut deferred, the turn half arriving
2026-08-12 as act two of the first-live-turn epic.** What it charters is the
pass-through's mechanics and the client line's shape, against merged rails on
every side: `weaver-coordinator-gate-contract` section 2's exchanges, the world
contract's framing, charter section 13's protocol, and the frame election of
`weaver-types-Spec` section 4.1. `src/relay.rs` is its placement, filled by
the epic's wiring act.

**The service is one `poll` across three kinds of descriptor, serial as the
coordinator loop's own.** Between ready and stopped this crate waits against the
listener, every accepted client connection, and the channel end, and wakes on
the first ready. A listener wake accepts and judges the predicate, per
section 3. A connection wake reads octets. A channel wake reads the envelope,
a response frame to route out, the quiesce or the lower directive; from the
quiesce the listener and the connection reads leave the wait, per the unload
clause below. Service is serial, one
wake handled at a time, and no executor enters: section 1's ground held
because the client traffic was deferred, and it holds now because `poll` and
a serial loop serve it, the same election `weaver-coordinator-Spec` section 2.4
carries for the same wait.

**The loop never blocks on a client, in either direction.** Accepted
connections are nonblocking end to end: a connection wake reads what is
there, and a response drains to its connection under the same poll,
writability being a wake like readability. A response a connection cannot
take yet waits in that connection's outbound buffer and in nothing else, so
a slow client holds its own responses and never the loop, the listener, or
the channel. A connection whose peer is gone fails its write, which is the
lost-delivery case of charter section 13.4, the record's close already
standing.

**One exchange is open per connection, and the cap is the flow control.** A
connection with an exchange open leaves the poll's read set until its
response returns, so a client's further lines wait where waiting is free,
in the socket's own buffer, back-pressure by the transport with nothing
refused and nothing dropped: a second request waits rather than being
refused, per the world contract, and one line in and one line out is the
resting shape realized per connection. One qualification keeps that sentence
honest. Bytes a read already delivered past the first delimiter wait in this
crate's input buffer rather than the socket's, at most one read's worth by
construction since the withdrawal follows the first opened exchange, the
undelimited-bound rule reading the residual like any bytes. When the
response returns, the scan resumes over the residual before the connection
re-enters the read set, so a line the residual already holds is served in
its turn and never skipped. The cap bounds everything the relay
holds. The open-exchange set carries at most one entry per connection, the
outbound buffer at most one response, and the channel send obeys the same
no-blocking rule, an envelope the channel cannot take yet waiting in this
crate and draining under the poll, at most one per connection by the same
cap. Pipelining within a connection would buy a client nothing, the coordinator loop
serving one turn at a time regardless, and its cost would be exactly the
unbounded state and the blockable send this cap refuses.

```graph
node: gate-one-exchange-open-per-connection
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-one-exchange-open-per-connection
```

**A graceful unload quiesces, after interrupting any tool call out, and from the quiesce
the gate accepts no further input** (`weaver-admin-Spec` section 3, the graceful unload,
step 2; I5): where an execution is open the coordinator loop sends `ToolInterrupt`
first, an open execution reading only its own continuation, and `Quiesce` once the
execution has ended. `Quiesce` from the
raised position closes the listener, so no new connection is accepted; closes every
connection owed nothing, whose input was never received as a request; stops reading
every connection that stands; sends every frame still waiting on the channel's
writability; and only then answers `GateQuiesced`, so every request this crate admitted
reaches the coordinator loop ahead of the answer and the coordinator loop refuses each
it had not started through this crate, the connection standing (S4 x dialer request).
`Quiesce` from any other position is out of order. **A `Quiesce` that arrives while an
execution is open is answered `OutOfOrder` and the execution carries on**, an open
execution reading only its own continuation; the coordinator loop interrupts first. A
line still waiting in a connection's residual behind the one it opened was never
received as a request (one line in and one line out, `weaver-gate-world-contract`
section 3), so draining never frames it and it closes with its connection. A
`ToolCancel` or `ToolInterrupt` arriving at the continue position with no execution open
has crossed its answer and is dropped silently, in every position. **Draining reads no
client input and opens no exchange, and still routes the frames it owes**: a response
frame still routes to the connection owed it, so the turn in flight gives its final
output and a request received but not started gets its refusal, each on its own
connection, while no line is read and no exchange opens; a tool execution opens only in
the raised position, the coordinator loop interrupting one out before it quiesces.

**`Lower` from draining answers last**: `GateStopped` is deferred until every response
the coordinator loop sent has been written (`weaver-coordinator-gate-contract` section
2), the relay dropped then, under the lower bound, 10 s
(`LOWER_BOUND_MS`, `weaver-coordinator-Spec` section 6), and this crate answers at most one
second inside it (`LOWER_SETTLE_MARGIN_MS`), timed from hearing the `Lower`, so its answer
reaches a coordinator loop still waiting the full bound. The channel being ordered, a
connection whose exchange is still open when the `Lower` is read will never be answered:
it closes at once, unanswered, the coordinator loop having recorded its request refused.
A connection whose client has not read its answer when that margin's instant passes
closes with its delivery lost, the lost-delivery case of charter section 13.4, and this
crate names it on standard error with the dialer's uid, so the operator can see why the
drain stood. **`Lower` from the raised position is the forced unload's close**
(`weaver-admin-Spec` section 3, the forced unload (sole); I5): the listener and every
accepted connection close at once, whatever they awaited, every frame still waiting on
the channel's writability sent first so the coordinator loop records each refused with
`Unloading`, and stopped is answered after the closes return, the operator having chosen
no time to finish. **A force that joins a quiesce or a drain sends `Lower` too** (the
forced unload (joining); I5): this crate sends every frame it admitted and has not yet
sent to the channel, so the coordinator loop records each refused with `Unloading`,
writes what it owes inside the lower bound, 10 s (`LOWER_BOUND_MS`), closes the listener
and every connection, and answers stopped. Closure of the channel stays only the
escalation, where this crate does not answer `Lower` inside its bound: it then meets
closure and exits per section 2's closure rule.

**A frame carries the dialer beside its octets**, as of the operator's ruling of
2026-10-06 (#1): the `turn-frame` this crate opens inward names the connection's
peer uid, the kernel credential the predicate judged at accept, as its `dialer`, on
every inbound frame and never on a response, per `weaver-coordinator-gate-contract`
section 2, and its groups as `dialer_groups`, which the coordinator loop reads from
the loop seam's version 7 and a coordinator loop below it ignores: those of
the `groups` the predicate judged that the access rule's allowed gids name, in
ascending order, so the coordinator loop picks the route on the same facts the gate
admitted, and the member is bounded by the rule's gids, one per `group` route,
whatever a peer holds; the line's octets are as opaque as before. Every `system` line
is refused, from every dialer, on the operator's ruling of 2026-12-02, the system
prompt entering
state through admin's `seed` verb (`weaver-admin-Spec`).
**A frame is bounded at the delimiter, and the scan
reads nothing.** The world contract fixes the framing as delimiter and octets, never
fields, so this crate scans an accepted connection's bytes for the delimiter and what
stands before it is the line. The scan is carriage rather than reading, a
byte comparison against the delimiter parsing no field, which is the same
distinction the frame election drew for the encoding. Bytes after a
delimiter wait for the next scan, order preserved per connection.

```graph
node: gate-frame-bounded-at-the-delimiter
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-frame-bounded-at-the-delimiter
```

**One line becomes one exchange, and the exchange's identity is the
routing.** A bounded line is encoded per the frame election into
`turn-frame`'s one member, the encoding riding with the type on the floor so
one implementation holds the canonical form for every party, and the frame
crosses as a carry-a-turn exchange this crate opens. The response frame
returns on the exchange, its member decodes to the response line's octets,
and the line goes out the connection its request came in on, delimiter
appended, per the correlation rule of charter section 13.1: the identity is
the channel's own and this crate mints nothing beside it. What this crate
holds is the set of its open exchanges, each the channel's identity paired
with the connection owed the response, made at the open and gone at the
response's write, at the connection's death, or at the lower, whichever
arrives first. That set is the retention rule enforced rather than
contradicted: an entry lives exactly as long as its exchange, and nothing
about the turn survives the response's write.

```graph
node: gate-one-exchange-per-line-by-identity
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-one-exchange-per-line-by-identity
```

**The line takes a bound, and the bound closes the connection.** The organ
envelope is bounded at 64 kibibytes, per `weaver-types-Spec` section 4, and
the frame's encoding inflates its octets by a third, so an unbounded line
would overrun the envelope on this crate's own send. **A client line is
bounded at 48,894 octets before the delimiter, the envelope's exact
capacity**, on the operator's rulings of 2026-11-08 and 2026-12-17. The
derivation: the line rides the envelope encoded, 4 * ceil(N / 3) octets for N
octets, and the envelope's other members (the exchange, the position, the
frame's dialer, its `dialer_groups` and the JSON around them) take at most 341
octets, at an ordinal of `u64::MAX`, a dialer of `u32::MAX` and 16 groups of
`u32::MAX`, the most the routes may name (`state-management-spec-15` VB-ROUTE,
at most 16 `group` routes on the operator's ruling of 2026-12-17). A line of
48,894 octets encodes to 65,192 and renders to 65,533, inside the bound of
65,536. A line of 48,895 encodes to 65,196 and renders to 65,537, past it.
So every line the gate admits reaches the coordinator loop,
and no larger bound can. The ruling gave up the margin the earlier election
of 32 kibibytes kept so that a system prompt's line fit this door; that reason
retired with the seeding line, and the bound stands as the envelope's exact
capacity. **No system prompt passes this door**: on the operator's ruling of
2026-12-02 the prompt enters state through admin's `seed` verb, which reads it
on standard input (`weaver-admin-Spec`), and every `system` line is refused,
so the bound carries the outside world's turns alone. The bound is inclusive:
a line of exactly the bound's
octets followed by its delimiter is legal, and the connection closes when more
than the bound stands undelimited, however many reads delivered it. A
connection past the bound has left the protocol at the framing layer, below
any turn, so the connection closes: there is no line to refuse and no turn to
open, and a truncated relay would be the corpus-wide truncation fault worn as
a feature. The world contract carries the case in its failure enumeration as
of this act.

```graph
node: gate-line-bound-closes-the-connection
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-line-bound-closes-the-connection
```

**The client line's shape is this Spec's to fix, and it is fixed here.** The world
contract delegates the field list to this page, the client being built against the
format while the gate carries it unread: the shapes are stated here because the client
reads this page, never because this crate does. A request is one JSON object with one
required member, `text`, a string, the turn's content from the client's side. Roles are
not the client's to name: the coordinator loop makes the text the turn's user message,
per its Spec section 6.2, so a client cannot claim the system position or any other,
which is the injection this shape exists to refuse. Two optional members, `conversation`
and `person`, and a second form of the line, the report `delivered`, are the world
contract's (`weaver-gate-world-contract` section 2), and this crate reads none of them,
as it reads nothing of a line. An unknown member refuses the turn rather than being
ignored, the no-extension rule the corpus applies to its own records applied at its
mouth. A response is one JSON object whose `kind` names the close: `answered` carrying
`text`, the assistant's canonical content, the record holding the verbatim beside it per
`weaver-trace-PRD` section 3.2. `stopped` carrying `reason`, the stop reason in place of
a response per the world contract. `refused` carrying `reason`, the answer a line earns
when it does not parse as the request this paragraph fixes. The coordinator loop renders
every one of them, per its guarantee in `weaver-coordinator-gate-contract` section 4,
and their Rust representation is the coordinator loop's own.

What the merged contracts fixed before this act still binds: the relay reads
no content, and a line that does not parse is refused by the coordinator loop with
the refusal returning by the path the line took, the gate carrying both
directions unread. The claim binds the suite as much as the
build, which is why section 6 has no test that parses a client line, and it
is review's at both ends: no instrument distinguishes octets forwarded from
octets read.

```graph
node: gate-client-content-unread
kind: assertion
tag: review

edge: asserts
from: weaver-gate
to: gate-client-content-unread

edge: grounds
from: gate-client-content-unread
to: axiom-harness-integrates-by-the-loop
```

## 5. The failure vocabulary

```rust
pub enum ChannelFault {
    Truncated { bound: usize },
    Undecodable,
    Closed,
}
```

**Three faults, the split of the coordinator loop's Spec adopted.** A refusal is a typed
answer on an exchange, every refusal this crate issues is a
`lifecycle-refusal` drawn from the floor, `BindFailed` above all, and a
channel fault is a failure below the exchange layer. `Closed` is the one
this crate does not survive: the exit path of section 2 is its handling,
and the other two are answered as faults of the exchange in flight.
**The split is what keeps the contract's refusal set closed,** which is the
grounding the block below carries: a refusal is drawn from the floor's
enumeration and named by the contract, so a failure that is not one of
those is classified below the exchange layer rather than admitted as a new
refusal the other party never agreed to read.

```graph
node: gate-fault-below-the-exchange-layer
kind: assertion
tag: review

edge: asserts
from: weaver-gate
to: gate-fault-below-the-exchange-layer

edge: grounds
from: gate-fault-below-the-exchange-layer
to: axiom-contract-is-a-complete-interface
```

## 6. What is enforced, and by which instrument

Per apex section 11, the walks first.

**The reference walk: an elected tool dials the agent's own mouth.** The
adversary is the agent's tool surface running as the agent uid, the attack
a dial of the named socket the instruction declares, the prompt-yourself
loop the charter names. The mechanism is the predicate at accept with the
agent's own uid denied by construction, per section 3. The test is the one
`weaver-types-Spec` section 3 owed this document, landed: a connection
from the agent uid is refused at accept, before any content is read,
confirmed by watching content reach the coordinator loop when the predicate is
weakened. **The walk carries two records,** the peer authenticated at accept
and the agent uid denied by construction, both section 3's: a boundary that
authenticated the dialer and then admitted it would satisfy the first and
fail the walk, so the two are not one claim stated twice.

**The second walk: a same-uid process attaches to the gate.** The adversary
is the same tool surface, the attack a `ptrace` or `/proc/[pid]/fd` reach
into the one process of the worker's family that faces outward. The
mechanism is the dumpable flag cleared at entry, a set and not a check.
The test confirms the flag is clear after entry, watched to fail when the
set is removed.

**The third walk: the boundary outlives its interior.** The adversary is
timing, a client conversing with a gate whose coordinator loop is gone. The
mechanisms are the closure observation, exit on a closed channel, and the
elected parent-death signal backing it. The test closes the coordinator loop end of
a standing pair, the double staying alive, and confirms the gate exits and
the listener is gone, watched to fail when the closure handling is removed.
**The double has to live for the watch to mean anything.** Killing it as a
process ends the forking thread too, and the signal then exits the gate
whether or not the closure handling stands, which is a perturbation that can
never be seen to fail. **The test reaches the closure half and no further,**
the signal's backing being reachable by a double that forks from a thread
and exits it while its process lives, and simply not bought here. So this
walk's perturbation record is the closure mechanism and the signal's backing
is review's by election, at the section 2 clause that elects it, two records
rather than one for the reason the bind-site absence divides below.

**Enforced by the compiler.**

- The floor's three wire enums are exhaustive, so every directive, answer,
  and refusal case reaches this crate's matches loudly.
- Descriptors are owned types end to end.
- The channel state's four positions are a type, so a directive against a
  lowered hook is refused by a match arm rather than a flag check.

**Enforced by compile-fail tests.** One absence is this crate's own to pin:
`hook.rs` exposes one bind site taking the instruction's path, and a
doctest constructing a listener from a bare `&str` or `PathBuf` anywhere
else in the crate fails to compile, the two named shapes with the general
prohibition staying review's, per the floor Specs' split. **The split is two
assertions rather than one,** the pinned shapes here and the prohibition
itself at the section 3 clause that argues it: a single record tagged for the
mechanical half would claim the doctests for the whole, which is the
overclaim this corpus refuses in prose and has no reason to admit in a graph.
The load-bearing absence this crate relies on, `PeerIdentity` deriving no
`Deserialize`, is the floor's pin, per `weaver-types-Spec` section 3.

**Enforced by the manifest.** Four claims, all of them section 1's. One `[[bin]]` and no
organ anywhere in the resolved tree, which is the linkage half of the socket invariant
read off the manifest. The internal dependency is exactly `weaver-types` without the
`config` feature, read against the graph's floor links under gate H2, `weaver-traits`
having left with the tool boundary ruling of 2026-08-18. No async runtime, no logging
crate, and no config-format implementation, YAML or TOML, in the resolved tree, by the
build-time `cargo tree` assertion the floor Specs share. And the package has a lib
target **carrying `doctest = true`**, both read from `cargo metadata`, which is the
precondition of the compile-fail bullet above rather than a fact about the crate's
shape. The two are one instrument because either removal has the same effect: with no
target, and equally with the target kept and its doctests disabled, cargo collects no
doctest and the two pinned bind shapes go unenforced with this section still claiming
them.

**Which invariant each claim serves, and why twenty-two serve none.** Seventeen
`grounds` edges run from sixteen of the thirty-eight, nine to
`axiom-floor-is-vocabulary-behavior-is-socket`, five to
`axiom-contract-is-a-complete-interface`, and three to
`axiom-harness-integrates-by-the-loop`, with one claim carrying two edges because two
invariants each give it a reason. **The test applied is whether the axiom is the reason
the claim exists, or the claim a precondition of the axiom's own stated reason.** Remove
the socket invariant and this crate has no reason to authenticate at accept, no reason
to elect a socket type for the world seam, no reason to carry a truncation obligation,
and no reason to confine socket creation to one site, so those ground in it. Remove it
and the descriptors are still owned types and the parent-death signal is still elected,
so those ground in nothing. **Two claims this act first refused are grounded on the
operator's rulings of this date.** The dumpable flag holds a premise the socket
invariant argues from rather than a rule it states, which is the second grounding
relation Document Format section 4 now names. The channel state grounds in the contract
invariant because
`weaver-coordinator-gate-contract` section 3 states the ordering outright, that
lower is last and terminal and that turn exchanges are valid only between a
completed raise and a lower, so the claim was never the internal
representation that invariant excludes. **Nineteen claims grounding
in no invariant is the expected result and not a gap**, per Document Format
section 4: most of what this document elects is a representation, a
placement, or a hygiene set the charter's walks argue, and representation is
what the invariants are not about.

**The other two axioms take nothing from this crate.** The join key binds a
request belonging to an existing turn, and every exchange this document
specifies is a lifecycle directive belonging to none and carrying none, per
apex section 5.2. The turn exchanges that will carry a key are the token
workflow's and defer with the relay, so that edge lands when they are specced
rather than now. The organ test is a classification the charter passes, and
the one claim it would reach here, that this process holds a channel with the
coordinator loop and no other organ's handle, is `weaver-coordinator-Spec`'s to
enforce at the fork and carries no record in this document, per section 0.

**Three groups among the sixteen are worth stating rather than leaving to be
read.** Two of the four manifest claims ground in the socket invariant
because those two are the linkage facts that invariant defines: the gate is
a separate executable whose own resolved tree draws no organ, because its
behavior is reached over a socket - **the reverse half, that no workspace
crate links the gate, is review's per section 1**, a forward tree walk being
unable to establish it - and its one internal dependency is a floor link because the
floor is the two crates every domain draws from and no domain contains. The
other two ground in nothing and belong with the representations below, the
absent runtime being a thinness claim and the lib target being the
scaffolding an instrument stands on. The bind site's two
records ground there for a reason both halves share, the pinned shapes and
the general prohibition being halves of a divided claim: a listener built
anywhere but the one site is a socket the accept predicate never guards,
which is the exception that invariant states it does not admit. Four of the
five contract edges are the ordering half and the error half of a complete
interface, ready and stopped being answers the coordinator loop builds against
without asking what this crate does, out of order being an ordering
guarantee refused rather than queued, and the fault split being what keeps
the refusal vocabulary drawn from the floor rather than invented here.

**The three loop edges are the places this crate hands work back to the
integrator rather than settling it here.** Apex section 5.5 makes the coordinator loop
answerable for correctness and for timing across domains and leaves each organ
answerable inside its own, so a claim grounds in it when the claim is this crate
declining what the loop is answerable for. A directive out of order arrived in an
order this crate did not choose, and a gate that queued it would be reconciling a
timing failure across domains, which that invariant assigns to the loop by
construction. **That record carries two edges and both are real.** Apex section
5.3 requires the contract to state the ordering it relies on, which is why the
refusal is specifiable at all, and apex section 5.5 makes the loop answerable for
that ordering still holding when this crate's ordering meets the SPU's in one
fan-out. A refused raise holding nothing is what lets the fan-out's rollback stay
the loop's work, a half-bound listener left behind being state the coordinator
loop cannot see and would have to be told about, which is the organ-to-organ
arrangement that invariant exists to prevent. The relay carrying both directions
unread draws the same line at the world seam: a gate that read a client's line
would be deciding something about the turn, which is the coordinator loop's
domain, and the refusal of an unparseable line returning from the coordinator
loop by the path the line took is that decision staying where it belongs.

**What the loop invariant did not reach, and why the line falls there.** Ready
follows the bind and stopped follows the close are this crate's own sequencing
inside its own domain, presented at its edge as guarantees the contract states,
and apex section 5.5 says nothing about what happens inside a domain. The channel
state's four positions are the representation that makes the refusal mechanical
rather than the refusal itself, and grounding a representation in an invariant
about what crosses would read the scope limit backwards. The one claim that
invariant's presents-nothing-to-any-peer clause would reach here, that this
process holds a channel with the coordinator loop and no other organ's handle, is the
same claim the organ axiom would reach and is `weaver-coordinator-Spec`'s to enforce
at the fork, carrying no record in this document, per section 0.

**Two calls the labelling first refused, and why.** The agent uid denied by
construction is this crate's centerpiece and it grounds in nothing. The
socket invariant protects the second party knowing who the first is, which
the credential at accept discharges in full, and what the boundary then does
with that knowledge is the charter's reference walk rather than the
invariant's. **The two hygiene sets do not go the same way, and the sentence this act
first wrote here answered for the wrong seam.** This process holds two seams of
different kinds. The world socket is named and its identity property does stand
or fall with the credential. The channel end at descriptor 3 is an unnamed pair
with no credential at all, authenticated by possession, and the socket invariant
rests that case on a premise rather than a rule: no third party can reach a
socket that has no address. A same-uid process reaches it through this process's
own descriptor table unless the flag is cleared, so clearing it holds the premise
true and grounds on the second relation. The channel end's close-on-exec is review's by
election, per section 6, and grounds on the same footing, an exec'd image holding the
end being a third party in possession of a socket with no address.

**Where the assertion records sit, and which of these bullets another crate
declares.** The records are at the clauses that argue the claims rather than
gathered here, per Document Format section 6: this section sorts by
instrument and the arguments are elsewhere, so a block here would sit apart
from the prose that earns it. One record is the exception and sits at the end
of this section, the doctest pinning of the two bind-site shapes, whose
argument is nowhere else and whose general prohibition is section 3's.

**Thirty-eight records in all, and the split is where they are declared,
which a reader can count.** Four in section 1, eight in section 2, eleven in
section 3, five in section 4, one in section 5, eight in section 8, and this
section's one. **Every one of the thirty-eight is sorted above** under the
instrument that holds it, and the instruments divide them four to the
manifest, two to the compiler, one to compile-fail, twenty-two to a
perturbation-verified test, and nine to review. The three walks carry five of
those across two instruments, four perturbations and the parent-death
signal's backing, which is why the walks are not a sixth column. **The
earlier form of this sentence gave the
split as an unmeasurable one** - so many from this section's sorting and the
rest from the elections outside it - and no reading of the section reproduced
the figure it gave, which is how it stood wrong from the day it was written
without any act noticing. The records the tool boundary ruling landed in
section 8 and the two the mode election landed in section 3 were sorted here
nowhere at all, which is the substance behind the arithmetic. **A split
stated as a count of declarations is one the next act can check by counting
declarations**, and it is also why the scope clause above no longer says
sections 1 through 5, six records sitting outside them.

**Two of the bullets above are claims another crate argues,** and carry no
record here: the floor's three exhaustive wire enums and `PeerIdentity`'s
missing `Deserialize`, both `weaver-types-Spec`'s. An assertion belongs where
its argument and its instrument live, and a node declared twice is the defect
that format forbids.

**Requiring a perturbation-verified test, beyond the walks.**

- Ready follows the bind: the answer is sent only after bind and listen
  return, confirmed by watching a client's dial succeed against an
  unconfirmed raise when the ordering is reversed.
- Stopped follows the close: confirmed by watching a dial succeed after a
  stopped answer when the ordering is reversed.
- A refused raise holds nothing: after a `BindFailed`, no listener exists
  and no socket file was created by this crate, confirmed by watching a
  leaked listener appear when the cleanup-on-refusal is removed.
- Truncation is a fault: an over-bound envelope produces `Truncated` and
  no directive, confirmed by watching a silently shortened directive
  decode when the `MSG_TRUNC` check is removed.
- The unload's interrupt and the first outcome (`weaver-admin-Spec` section 3, S4 x
  tool return), owed by the lifecycle act's code: an execution open when
  `ToolInterrupt` arrives is ended by the cancel's path and answered `Killed { by:
  unload }`, or, where it cannot be contained, left unanswered as section 8 says, and
  `Quiesce` is read only once that execution has ended. A result this
  crate sent before the interrupt reached it stands, the interrupt dropped as a late
  cancel is, and no `Killed` follows it. Confirmed by watching the test fail when the
  crossed result is answered `Killed { by: unload }` after it, and when `Quiesce` is
  read while the execution is still open.
- A directive out of order is refused and not queued: a lower arriving
  before any raise answers `OutOfOrder` with no listener standing after
  it, and a directive of any kind arriving after a lower answers the
  same, the lowered position being terminal. The compiler bullet above
  pins that the refusal reaches a match arm rather than a flag check,
  and this pins what the arm then does, an arm being free to queue or to
  answer the wrong refusal while compiling exactly as well. Confirmed
  twice, once per case, by watching an early lower drive the channel to
  the terminal position when the before-raise arm stops refusing it,
  after which a legitimate raise is refused and no listener ever stood,
  and by watching a lowered channel accept a second raise when the
  terminal arm is collapsed into the raised one. One watch would leave
  whichever case it misses claimed and unenforced, which is the reading
  this bullet exists to refuse. The refusal is owed to each organ by
  `weaver-types-Spec` section 5, which states it and enforces it nowhere,
  and this discharges the gate's side of that owing alone.
- Framing is at the delimiter: two lines arriving in one write open two
  exchanges in order, confirmed by watching them fuse into one when the
  scan is removed, and the scan compares bytes against the delimiter and
  parses nothing, which review holds.
- One line is one exchange and the identity routes: two clients speaking at
  once each receive their own response on their own connection, confirmed
  by watching a response cross connections when the exchange identity stops
  carrying the routing.
- One exchange is open per connection: a second line arriving while one is
  open waits unread in the socket, confirmed by watching two exchanges
  stand for one connection when the read-set withdrawal is removed.
- The line bound closes the connection, inclusively: a line of exactly the
  bound's octets followed by its delimiter opens its exchange, a connection
  fed one octet more with no delimiter is closed with no exchange opened,
  and both are confirmed by watching an over-bound line reach the channel
  when the bound check is removed and a bound-exact line die when the check
  reads exclusive.
- The umask lock is reentrant within a thread: the raise holds a umask
  across the bind, so a caller that sets one around this crate's use takes a
  non-reentrant mutex twice on one thread and hangs. The watch runs the
  nested raise on its own thread against a timeout, per section 3, a
  deadlock being the one failure a test cannot observe from inside.
- The socket mode is the boundary's election: `0o770` is elected in the
  creating call rather than inherited, confirmed by watching the umask guard
  removed and the socket bind at shell-con's own umask, per section 3.
- The shell execution's seven watches are section 8's and are argued there:
  the shell held as this crate's own verb, the one clock, the kill of `tools/`, the drain riding the
  run, the cancel bringing the clock forward, the late cancel dropped, and
  the exit heard within a slice, each with the removal that makes it fail
  named at the clause. The answer's cut has its own watches there. They are named here
  because this sorting reaches every record and not only the records that predate the
  tool boundary ruling of 2026-08-18, and the argument stays where the instrument is
  rather than being restated, per gate G5.
- shell-con's execution's watches are section 8.2's and are argued there: the grant
  naming the tool, the raise judging the grant and descriptor 5, the arguments, the
  peer's uid, each kind crossing as shell-con's own object, one cancel line for
  `run_python` alone, the inclusive answer bound, and the loss contained before its
  answer and latched for the load, each with the removal that makes it fail named at
  the clause.
- The unparseable-line refusal is the coordinator loop's, per its Spec section 6.2 as
  of the turn-half act: no test here parses a client line, and a test that
  did would be the opacity rule breached by the suite, which review checks
  for.

**Held by review, each by an election argued at its own clause.** The
channel end's close-on-exec and the parent-death signal's backing, both
section 2's and both discussed above. The instruction's two consumed
fields, the client socket's type, this crate unlinking nothing, and the
general bind-site prohibition, all section 3's. The relay reading no client
content, section 4's. The fault sitting below the exchange layer, section
5's. The execution's four contents, section 8's, where the tag records that
no watch was bought for the enumeration - **if the compiler held it the tag
would be `compile-pin`**, and which of the two it is belongs with the audit
named below. **Nine in all, and the tag means the instrument was not bought
and never that none exists**, per apex section 11.
**The walk behind that reading is over file-level `conforms:` headers alone**
and finds all nine cited from `src/`. It under-reads in two ways and the
clearance is weaker than it sounds by both. It does not reach the
`#[cfg(test)]` suites of `channel.rs`, `relay.rs` and `tools.rs`, which stand in
files of their own, and it
does not reach a citation written at an item or at a statement, which the
Document Format's section 4 admits beside the file header. So it is not a
clearance against the inverse overclaim and is not offered as one:
`gate-execution-four-contents` is cited from `tools.rs`, whose unit suite
holds a test per content. **Auditing the nine is not `act-34`'s**, that act
having landed the format rule in Document Format section 5 and taken no
retag, and all nine of these sit outside the rule's scope in any case,
cited from `src/` file headers rather than at a test. The audit is named as
owed in issue #569's `act-34` entry and falls to the next act that opens
this document.

```graph
node: gate-bind-shapes-pinned-by-doctest
kind: assertion
tag: compile-fail

edge: asserts
from: weaver-gate
to: gate-bind-shapes-pinned-by-doctest

edge: grounds
from: gate-bind-shapes-pinned-by-doctest
to: axiom-floor-is-vocabulary-behavior-is-socket
```

## 7. Open elections

Each names what settles it, and none is this Spec's to settle alone.

- **The `gate-instruction` field list, closed.** `weaver-types` defines it with
  the access rule alone, and the socket path crosses beside it in the raise
  directive, which the coordinator loop supplies (section 3).
- **The token workflow's half arrived, 2026-08-12, and this entry is the
  register of what still defers.** The turn exchanges, the relay's
  interior, the line bound, concurrency against the one-turn loop, and
  drain on stop are chartered at section 4 and charter section 13.
  **Charter section 8 defers three:** streaming responses with the partial
  output they carry, the connection the hook holds open while the interior
  generates, and the backpressure that rides them. No act is named for them:
  each arrives when a client needs it, as an extension to the world contract's
  section 3. **Cancellation of an execution no
  longer defers**: it landed at section 8 and at the contract's section 2
  on the operator's ruling of 2026-09-22, after the W1c characterization of
  #646 measured a stop waiting the whole invocation out, and the charter
  carries it at section 13.5. Until that act the charter named it in its
  section 0 list alone, in neither section 8 nor section 10, a gap this
  entry carried so it would not read as an omission here. Cancellation of a
  generation was never this crate's, landing at the decode seam per
  `weaver-coordinator-Spec` section 6.1. Recorded as narrowed rather than
  deleted, this list naming what settled each entry.
- **The tool-uid ruling.** Charter section 7's pending candidate, settled
  by the architecture seat's ratification or the tool workflow's threat
  measurement, and nothing here builds against the separate-uid arm.
- **The satellite types.** `ChannelFault`'s spelling against the identical
  enum of the coordinator loop's Spec, one shared shape in two crates being tolerable
  where a shared crate would be a dependency taken for a name, and the
  channel-state enum's name. Choices with no cross-crate consequence,
  listed so what this Spec leaves to a builder is complete.

## 8. The shell execution

Landed by the tool boundary ruling of 2026-08-18, against the amended
`weaver-coordinator-gate-contract` section 2 and the charter's amended election.
This crate holds the shell as its own verb rather than as a table's member,
and beside it shell-con's two tools, which it dials rather than forks (section
8.2, `weaver-gate-shell-con-contract`): the execution exchange resolves against
those three names directly, and any other name refuses by name, never a
nearest match. **That refusal says what the declaration elects**, from the two grants
the raise carried: `sh` where the shell's is present, then each of `run_python` and
`write_file` that shell-con's grant names, or that it elects no tool. It is one text for
every such name, `sh` with no grant among them, and it names no tool the grants do not
hold. **The shell is offered only where the declaration elects it**
(#29, the operator's rulings of 2026-10-15): the raise instruction carries the
shell's grant where `tool-set` names `sh`, and with no grant this crate holds no
shell, an execution naming it refusing by name with nothing run (`weaver-types-Spec`
section 2, section 3 of this document). **The tool's wire name is `sh`** (the
operator's ruling of 2026-10-16 on #29), renaming the earlier `bash`: the program the
call reaches is busybox's POSIX `sh` (ash), never bash, so the name says what the
model gets.

**Specified, not yet built:** on the operator's approval of 2026-12-29 the shell leaves
this crate. Its tool is then `bash`, and shell-con runs it (`weaver-shell-con-amendment`
SHC-8 and SHC-9). This section and section 8.1 hold until that part lands.

**The invocation forks the shell into the agent's `tools/` cgroup and
supervises it to the caller's clock** (#111, `weaver-admin-Spec` section 6.1
stating the mechanism). **The shell's child moves itself into `tools/` before its
exec**: it is spawned as before (the standard library's `Command`, its own process
group, its environment cleared), and in its `pre_exec`, before the walls and the exec, it
does four things in this order:

1. It opens `cgroup.procs` by `openat` beneath the handle on `tools/` at descriptor 4
   (received beside its channel end, `weaver-coordinator-Spec` section 2.2) and writes
   `0`. This comes first, since the write is the gate's right and not the shell's.
2. It changes its own SELinux domain into the shell's, where the gate runs in ours
   (`weaver-admin-Spec` section 12.3).
3. It sets its parent-death signal to `SIGKILL`.
4. It checks that the gate is still its parent. One that died before the arming sent no
   signal.

Each call is async-signal-safe and allocates nothing: the path and the domain's name are
built before the fork, and none needs raw `libc`. So the child runs only
this crate's own code until the move succeeds, and the command and everything it forks
start in `tools/`, a new session or a double fork included. **No instant leaves a
command outside while the gate may already have killed `tools/`**: the spawn returns
only once the child has exec'd, the standard library reporting an exec or `pre_exec`
failure through its own close-on-exec pipe, so the gate's supervision, and every kill
it makes, begins after the move. **A gate that dies takes the shell with it at any
moment**, by the parent-death signal (#997). The exec of busybox changes no domain, so
the kernel leaves the signal armed. `a_shell_dies_with_its_gate` holds this. What the
shell started itself has no such signal: the worker, which reads the gate's death, kills
`tools/` whole (`weaver-admin-Spec` section 6.1). **A child whose move or whose change
fails ends before its exec**, the spawn answering that failure, and the gate answers `Errored` with nothing run, never a
containment failure: nothing reached `tools/`. The move needs write on
`tools/cgroup.procs` and on the common ancestor's, `worker/cgroup.procs`, both among the
three files the agent's account holds (`weaver-admin-Spec` section 6.1). The caller's timeout crossed the exchange,
already validated against the declared maximum at the refusal layer, and it is
the one kill clock. **Every end of an execution kills `tools/` whole**: the
shell's exit, the clock, a cancel, an interrupt and the channel's closure each
write `tools/cgroup.kill` and wait for `tools/` to empty, within the kill's
bound, then signal the shell's leader by its pid and reap it within the same bound,
before the answer goes: the leader may have moved itself out of `tools/` (the agent's
account can write `worker/cgroup.procs`), where the kill does not reach it, and an
unbounded reap would hold this crate on it (Codex on #167). A leader not reaped within
the bound is an execution not contained. A shell leaves descendants holding the pipes'
write ends, and a kill that reached only the leader, or only its process
group, would hold the answer open on a straggler's schedule, or leave a
command that left its group running past its execution's end. **This crate
never answers an execution it cannot contain**: a failed write of
`tools/cgroup.kill`, or a `tools/` not empty within the bound, ends this crate
with the execution unanswered, so the coordinator loop meets the gate's death and
closes the execution itself, as `weaver-admin-Spec` section 6.1 says. **Nor does it wait
past the containment bound to deliver the answer of a call that ran**: where the channel
takes no answer by then, this crate writes one `bounded_nondelivery` line to standard
error, naming the exchange and what was undelivered, and exits as failed. A call
refused before its clock starts holds no such bound, and its answer waits for the
channel. Once a shell-con call's clock has started, its answer holds the bound even where
nothing was sent to shell-con.

**The shell starts in the uid's home with `HOME`, `PATH` and `TMPDIR` and no other variable.**
This crate runs with the agent's environment, per `weaver-coordinator-Spec` section 2.2
and the operator's ruling of 2026-10-01, and that ruling reaches the organs and
not the commands a tool runs, so the invocation clears the environment and sets
`HOME`, `PATH` to the agent's commands directory and `TMPDIR` to home's `.tmp`
(section 8.1). `PATH` is a convenience and no control: the wall is section 8.1's Landlock ruleset, which holds
whatever path a command names. Whether a command should see the agent's environment
is a ruling of its own.

**Both pipes drain concurrently with the run, bounded, and the drain
continues past the bound.** A pipe left unread to the exit fills at the
kernel's buffer and blocks the child's writes, converting a chatty command
into a false kill. The capture keeps the first 32 KiB of each pipe and discards the
rest, and a stream that lost bytes is marked in the answer (the cut, below).

**The answer is cut to the declaration's `tool-answer-bytes`** (the operator's approvals
of 2026-12-24 and 2026-12-25), which the shell's grant carries as `answer_bytes`. The
number counts the answer as the JSON string it crosses as
(`weaver-coordinator-gate-contract` section 2), and a JSON string escapes
what it holds: a quote, a backslash, and each of the five control characters JSON names
(backspace, tab, line feed, form feed, carriage return) take two bytes there, any other
control character six, and a byte that is not valid UTF-8 is
replaced by U+FFFD, which takes three. So this crate measures the text as the message
renders it, after the replacement, and cuts what does not fit:

1. **The room** is the grant's number less the string's two quotes, and for a killed
   partial less 100 more, the coordinator loop's own words before it
   (`TOOL_ANSWER_LEAD`, `weaver-coordinator-gate-contract` section 2). A result's exit
   account takes its line of the room first, so no command loses its status to its
   output. **No room passes the message's**, 65,536 bytes less 184, the longest message
   with an empty text: the exchange with a 20-digit ordinal, the longest position, and
   the `Killed` outcome with the longest cause's word, `flow_failure`, because an
   unload's kill may be renamed a flow failure after the cut. The build refuses a range
   whose top would pass it.
2. **Text that fits is laid out whole**: stdout, then stderr on a line that begins
   `stderr: `, the lines joined by one line feed.
3. **Text that does not fit is cut on whole characters.** The markers below are costed
   first, each with the longest count the capture bound allows. Of the room that is left
   each stream is sure of half, and takes what the other does not use.
4. **Stdout keeps its start and stderr keeps its end**, an error's last line being the
   one that matters. The end is the end of what the drain captured: the drain keeps a
   pipe's first 32 KiB, so the end of a longer stderr is gone before the cut. At the
   least number, 1,024, with both streams full and every marker written, stderr keeps
   at least its last 370 rendered bytes, which hold a traceback's last line.
5. **A stream that lost bytes says so on a line of its own.** After stdout's kept start:
   `[stdout cut: N bytes dropped]`. Before the `stderr: ` line:
   `[stderr cut: N bytes dropped before this]`. `N` counts the captured bytes the cut
   dropped, in the command's own bytes, a replaced byte counting as itself. Where the
   drain discarded past its bound, those bytes were never counted, so stdout's line
   reads `[stdout cut: more than N bytes dropped]`, or
   `[stdout cut: more bytes dropped after this]` where the cut dropped nothing more,
   and stderr is followed by the line `[stderr cut: more bytes dropped after this]`.

**A marker is told from the command's output only by where it stands.** A command may
itself print a line that reads as a marker, or one that begins `stderr: `, as it could
before the cut, and this crate writes its output as captured, so the text alone does
not prove a cut: this crate's own lines are stdout's marker, the line after the last
of stdout's kept text; stderr's `before this` marker, the line before the `stderr: `
line this crate writes; and stderr's `after this` line, the last line of the output,
before a result's exit account.

A killed partial is cut the same way. **The cut text is judged once more before it is
answered**, against the room of step 1 it was cut to, as shell-con's rebuilt object is
(section 8.2). The costing above holds every capture within the room, so nothing reaches
this judgment today: it is the wall against a later defect in the cut, which would
otherwise give the model more than the declared number. A result past its room answers
`Errored`, saying the command ran and its output was dropped, and a kill keeps its cause,
with one line that says the same in the partial's place.

**A refusal, an error and that line are this crate's own words, and keep to the least
number, 1,024, whatever is declared**, the coordinator loop's 100 bytes among them: a
refusal that quotes the call's name quotes at most 256 bytes of it, by the floor's
`echoed` (`weaver-types-Spec` section 4), and where the quoted characters' escapes would
still pass it, the text keeps its start and ends `... [cut: N bytes dropped]`. The
refusal of a name not held opens with the name, so one of many control characters loses
the list of what the declaration elects to that cut, and no other name does. **No answer
is a channel fault for its size**, every room being inside the message's.

**The answer is one of the contract's four contents and the account's
speaker is the tag's meaning**, an execution this crate cannot contain getting no
answer at all (above). A nonzero exit is a result, the shell's own
answer accounted in content. A refusal is this crate's voice and nothing
ran. An error is the machinery's. A kill carries no account from the tool by
construction, with any drained partial riding as an attachment and never as
a result.

**The supervisor hears the seam while it waits, and a cancel is the caller's
clock brought forward, per the contract's section 2 as amended 2026-09-22.**
The supervision wait is a loop of bounded slices, each an unreaped exit
check and then a sleep of at most the slice or the clock's remainder,
whichever is shorter, and the change is to the sleep alone: it becomes a
`poll` on the channel end bounded the same way, so a cancel wakes the slice
early and an exit is seen at the next check as it is today. The exit does
not wake the poll, a child's death making no descriptor of this crate's
readable, which is why the slice stays and does not stretch to the clock: a
supervisor that polled the channel for the whole remainder would hold a
command that exited in its first millisecond until the caller's clock ran
out. On a cancel `tools/` is
killed at once by the same path every ending takes, the drain finishes
bounded as it does at the clock, and the answer is a kill naming the cancel
as its cause, the partial riding as it rides at the clock. **An interrupt is
the unload's cancel** (`weaver-admin-Spec` section 3, S4 x tool return): the
coordinator loop sends `ToolInterrupt` where an unload, graceful or forced, meets a
tool call out, and it ends the execution by the cancel's path, the answer a
kill naming the unload, `Killed { by: unload }`, so the record reads the call
as never finished and re-runnable at the reload. An interrupted execution this
crate cannot contain is not answered, and the coordinator loop closes it
`Killed { by: fault }` as at any gate's death, never re-run automatically. **The first outcome wins**: a result the gate sent before the interrupt reached it stands, recorded completed with its result, delivered to the turn as in S3 and never re-runnable, the interrupt crossing it dropped as a cancel is. Only a call the interrupt actually ended is `Killed { by: unload }` and re-runnable. Nothing the
contract permits arrives on the channel during an execution but the cancel,
the interrupt and closure, executions being serial and the coordinator loop blocked in
its wait, so an envelope there is one of the two or it is the closure the
charter already requires this crate to exit on, and closure breaks the same loop, which
kills `tools/` before the exit as every ending does. The cancel adds no
clock: the kill still fires by the caller's number, the exchange completing within
the contract's completion rule (`weaver-coordinator-gate-contract` section 2,
`weaver-admin-Spec` section 6.1), and a supervisor that never reads the cancel still
kills by it, then answers or exits unanswered where it cannot contain the execution.

**A cancel or an interrupt that arrives past the answer is dropped, never refused.** The
exchange it names closed from this side when the answer was sent, and the
two directions crossing is the channel's ordinary case, so the envelope is
read and discarded and the next open is served as if nothing arrived. A
refusal in its place would put an envelope on the channel the coordinator loop has no
exchange to correlate, which is the stray answer the contract's ordering rule
exists to prevent. The out-of-order refusal stays what it is for every other
misplaced envelope, and the cancel and the interrupt are the two
continue-position envelopes this crate reads.

```graph
node: gate-shell-the-one-held-tool
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-shell-the-one-held-tool

node: gate-execution-one-clock
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-execution-one-clock

node: gate-execution-group-kill
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-execution-group-kill

node: gate-execution-drain-rides-the-run
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-execution-drain-rides-the-run

node: gate-execution-four-contents
kind: assertion
tag: review

edge: asserts
from: weaver-gate
to: gate-execution-four-contents

node: gate-execution-cancel-brings-the-clock-forward
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-execution-cancel-brings-the-clock-forward

node: gate-cancel-past-the-answer-is-dropped
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-cancel-past-the-answer-is-dropped

node: gate-execution-exit-heard-within-a-slice
kind: assertion
tag: perturbation

edge: asserts
from: weaver-gate
to: gate-execution-exit-heard-within-a-slice
```

The perturbation obligations are apex section 11's: the unheld-name watch
fails when the refusal arm is removed, the clock watch fails when the kill
branch is removed, the group-kill watch fails when the kill of `tools/` is
removed and a straggler holds the pipes, and fails too when the kill is a
process-group signal and the straggler started a new session, and the drain watch fails when the
readers wait for the exit. The cancel watch cancels a sleep far inside a
long clock and fails when the channel end leaves the supervision wait, the
answer then arriving at the clock. The late-cancel watch sends a cancel
after an answer and opens a second execution, and fails when the cancel
takes the out-of-order arm, a refusal then standing where the second answer
is read. The slice watch runs a command that exits at once under a clock of
seconds, sends nothing, and asserts the answer inside a few slices, failing
when the poll's bound stretches to the clock's remainder, the answer then
arriving at the clock with the tool long dead. The chatty-command watch of
the drain claim bounds the same regression loosely, at half the clock, and
the slice watch is the one that names it. The three were authored ahead of
their code on 2026-09-22, the slice claim on the review seat's finding that
a channel poll is deaf to an exit, and stand uncited until the act that buys
them cites them, per Working Process section 6. The four-contents claim is
review's because the enumeration is a shape fact the compiler holds once
the answer type carries the cases.

**The cut's watches** are plain tests over captures the suite builds, so they run with
no shell and no delegated scope, and each answer they make is rendered by the channel's
own encoder in the longest message and sent on a real channel. Those that hold the
cut's arithmetic run at the message's room, the largest there could be, and those of the
grant's number at 1,024, 16,384 and 61,440. Each is confirmed by the removal named:

- **The cost is `serde_json`'s**: every character below `0x80` and multibyte samples
  cost what `serde_json` writes for them, once and inside a second string. It fails
  where a line feed is costed one byte or a control character two.
- **The reserve is the longest message with an empty text, to the byte**, over every
  opener, position, outcome and cause, and a text of exactly the room renders at
  exactly the bound. It fails where the reserve is lowered by one, or sized with
  `unload`'s word in place of `flow_failure`'s.
- **A capture that renders past the message is cut by its cost**: 32 KiB of line feeds,
  of quotes and of a control byte each keep exactly what the room holds. It fails where
  the cut counts raw bytes, as it did.
- **Invalid UTF-8 is measured replaced and counted raw**: lone bytes and cut-short
  sequences. It fails where the raw capture is measured, or the replaced text counted.
- **Both streams full keep a start and an end**, each its half, with the drain's own
  discard marked without a count. It fails where stderr keeps its start, or the joined
  text is cut at one bound.
- **A short stream crosses whole beside a long one.** It fails where each stream has
  half and no more.
- **Text that fits is the two streams alone**, up to exactly the room, and a stream
  the drain cut short is marked though the text fits. It fails where every answer is
  marked, where the markers are costed before the fit is judged, or where the drain's
  mark is dropped.
- **The worst captures answer with their exit account, and a partial cut under
  `unload` sends after the rename.** It fails where the account's room is taken after
  the cut.
- **A long name refuses within the echo bound**, with a grant and with none. It fails
  where the name is quoted whole.
- **The model is given at most the grant's number**: at the three numbers, for a result
  with an exit account and a killed partial, of stdout alone, stderr alone and both,
  over plain text, line feeds, quotes, a control character and multibyte text, the
  answer with the coordinator loop's words before it is within the number, and a cut one
  leaves under 64 bytes of it unused. It fails where the message's room is used, or
  where the coordinator loop's words are left out.
- **A traceback's last line is kept at 1,024** beside a full stdout, in a result and in
  a killed partial. It fails where stderr keeps its start.
- **A text past its room is never answered**: at the three numbers, the judgment after
  the cut is handed a text one byte past the room and one of line feeds, as a result and
  as a killed partial, and what is said in its place keeps to 1,024 whole. It fails
  where either is answered as it stands, where the raw length is judged, or where the
  message's room is.
- **A refusal and an error keep to 1,024**, a name of 256 control characters among them,
  and the refusal that lists all three tools under the longest name. It fails where the
  text is answered as built.
- **A refused name is told what the declaration elects**, for every pair of grants, and
  at a raised gate that holds shell-con and no shell. It fails where the refusal names
  the shell whatever is granted, or leaves shell-con's tools out.

- **The shell's path answers what that judgment says**: a real command run through the
  call, lent a room of 8 bytes in place of the message's, answers `Errored` with the
  dropped output's line, and under the clock a kill with that line for its partial. No
  cut fits so small a room, so the judgment is what answers. Its `tools/` is a plain
  folder holding the cgroup's three files, so the test needs no delegated scope. It
  fails where the call's end answers the cut unjudged.

The shell's own instruments, which need a delegated scope, read the drain's markers off
a real run.

### 8.1 The shell's confinement

**The agent's shell is secured like any untrusted user on a controlled box** (#29,
the operator's rulings of 2026-10-15): every primitive an unprivileged process can
apply to itself, or ordinary account administration gives. On the operator's approval of
2026-12-29, SELinux adds a domain of the shell's own to these and takes nothing's place,
account rights staying the first wall. The gate names that domain at each start
(`weaver-admin-Spec` section 12.3). Restricted bash is not used, adding nothing that
holds. **Landlock is the wall for the command list**, and the layers below name each
primitive with the measurement that is its evidence: the `#[ignore]` instruments M1 to
M10 of `tests/landlock.rs`, run on kernel 7.2.8 on 2026-10-15.

**The program is a statically linked busybox** (the operator's answer of
2026-10-15): a pinned busybox built from source with a minimal applet configuration,
installed by the stack's scripts at a root-owned path admin's root names
(`shell-binary`, `weaver-admin-Spec` section 9). **The configuration is the command
list's source of truth**: only the applets compiled in exist to run, and adding a
command is a configuration change and a rebuild. The shell is that binary's `sh`
(ash) applet, the tool's interpreter and not a listed command. **The gate runs it as
the busybox file itself, `argv[0]` `sh`, with `-c` and the call's command**, never
through the commands directory, which holds no entry for it. **The default build is
read-mostly, with no network** (the operator's ruling of 2026-10-16 on #29): `ls`, `cat`,
`head`, `tail`, `wc`, `grep`, `sort`, `uniq`, `cut`, `tr`, `date`, `echo`, `pwd` and
`mktemp`, with the interpreter. `mktemp` is in the set because the shell's temporaries
land under `TMPDIR` (M11). **The configuration carries `CONFIG_BUSYBOX`**, so
`busybox --list` answers the compiled set, which admin's inventory compares with the
applet list (`weaver-admin-Spec` section 4) and M12 asserts equal to the default set
and the interpreter's two names, `sh` and `ash`: the binary's `busybox <applet>` form
reaches every applet compiled in, so one more in the build widens the boundary
whatever the commands directory lists. No applet that reaches the network (`wget`, `nc`) and no other
interpreter is compiled in. **Static is what closes the interpreter route** (M8): a
dynamically linked command needs execute on the ELF interpreter (M2e, M2f), and the
interpreter run as a program loads any readable ELF by `mmap`, which Landlock does not
check, so an unlisted program written into the home runs through it (M8), as does an
ELF program under a library root readable wholesale (M8d). A static binary needs no
interpreter, so none is granted execute (M8b). **The dynamic route is a stated
fallback, not this act's**: it holds only with all of the interpreter the one
executable file outside the binary, reads on the commands' library closure granted
file by file and never on a library root, and the home and every path the agent can
write mounted `noexec` (M8c).

**The child applies the layers to itself in `pre_exec`, after its move into
`tools/` and before its exec**, each a `nix` call or a raw system call by number
through `nix`'s `libc` (section 1's list), on values built before the fork so it
allocates nothing:

| Layer | Primitive | What it holds | Evidence |
|---|---|---|---|
| identity | the agent's own uid, no sudo, in no group of the admin's | what the account may touch at all | the account's provisioning (`weaver-admin-Spec` section 9) |
| privilege | `PR_SET_NO_NEW_PRIVS` | no setuid or file capability can raise the shell, and both filters below require it | the kernel refuses `landlock_restrict_self` and the seccomp filter without it |
| **the wall** | **Landlock**, ABI 6 or later, handling every filesystem right through ABI 5 (`TRUNCATE` and `IOCTL_DEV` among them): execute and read on **the one busybox file** (a file rule), read on the commands directory, every right but execute beneath the agent's home (`TRUNCATE` included, since a plain `>` over an existing file opens it truncating), read and write on `/dev/null`, read on `/dev/zero` and `/dev/urandom`, and nothing else on the filesystem, `RESOLVE_UNIX` (ABI 9) handled with no grant where the kernel offers it, a second layer under the filter's refusal of every socket, `CONNECT_TCP` and `BIND_TCP` handled with no grant, the same second layer for TCP, and signal and abstract-socket scoping | which programs can start, what they read and write, which processes they signal, and, behind the filter, that no TCP connect or bind succeeds | M1 (ABI 10), M10 (execute on one file runs it through a symlinked directory, and denies an identical copy elsewhere, the interpreter, and a copy written into home), M12 (the real static busybox: its compiled set exactly the default set and `sh` and `ash`, a build carrying `wget` or `nc` failing it, an applet by its link, `busybox <applet>`, and `sh -c` with a pipe, the busybox file run with `argv[0]` `sh` beside a commands directory holding no `sh`, run, an applet not compiled in and a program outside the build do not), M3 (a symlink judged at its target), M4 (`find -exec`, `awk`'s `system()` and the shell start only listed programs), M5 (TCP connect denied with no port allowed), M5b (`bind` refused `EACCES` on every port, port 0 included, so `listen` is never reached, and succeeding with `BIND_TCP` unhandled), M6 (signal and abstract-socket scoping), M7 (writes beneath home alone), M11 (`2>/dev/null`, `>` over a home file, which needs `TRUNCATE` there and none on `/dev/null`, and `mktemp` under `TMPDIR`) |
| sockets | a seccomp filter: the architecture word checked (`AUDIT_ARCH_X86_64`, any other refused whole), every x32 system call refused (a number with bit 30 set, x32 sharing that word), `io_uring_setup` refused (its `IORING_OP_SOCKET` makes a socket without `socket`), and `socket` and `socketpair` refused for every family | which sockets exist at all: **none**. The shell has no network (#29): no compiled applet reaches it and ash opens no socket. **`AF_UNIX` is refused with the rest** (Codex on #175): below Landlock ABI 9 nothing bounds a pathname socket's `connect`, so the shell could reach any socket file its uid can open, and the refusal holds at the floor of 6. A shell's pipelines and redirects use `pipe`, never a socket, and keep working | M9 (the filter: `socket` of every family tried and `socketpair` refused, `io_uring_setup` refused, an x32 call refused), M9c (the shell's pipeline and redirects run under the filter) |
| file attributes | the same seccomp filter: `file_setattr` refused, and `ioctl` refused where its command, read by its low 32 bits, is `FS_IOC_FSSETXATTR`, `FS_IOC_SETFLAGS` or `FS_IOC32_SETFLAGS`. The kernel takes the command as an `unsigned int`, so a high word the caller sets is dropped and does not carry the call past the filter | which of the attributes `chattr` sets the shell changes on its own files, the inode flags, the project id and its inherit flag: **none**. The agent owns its home in the initial user namespace, where a file's owner may change its project id and its project-inherit flag, so without the refusal its shell could move its writes out of the project quota on its home (`create-agent.sh --home-quota`, #585, #587). The cost: no command sets any of them, reading them is still allowed, and a file's mode, times and extended attributes are not among them and stay the shell's to change. The filter is the shell's alone: the gate and the worker run under the same uid unfiltered, and neither changes a file's attributes | `the_filter_refuses_every_attribute_change` (each write back of a file's own attributes refused `EACCES` under the layers, the bit-32 command among them, the reads answering as without the layers, and the control answering the kernel's word on tmpfs and zfs. No prjquota ext4 was at hand to measure, and the refusal comes before any filesystem is asked), `the_filter_decides_each_call_as_section_8_1_states` (the program read by its own instructions) |
| containment | the agent's `tools/` cgroup | every process of an execution killed at its end | `weaver-admin-Spec` section 6.1's instruments (#111) |
| resources | rlimits on the child, each soft and hard alike: `RLIMIT_FSIZE` `SHELL_RLIMIT_FSIZE` (64 MiB), `RLIMIT_NOFILE` `SHELL_RLIMIT_NOFILE` (64), `RLIMIT_AS` `SHELL_RLIMIT_AS` (512 MiB) and `RLIMIT_CORE` `SHELL_RLIMIT_CORE` (0). The values are the operator's ruling of 2026-10-16 on #29 | file, descriptor and memory runaway, and no core of the shell's memory. The hard limit equal to the soft one, so no command raises its own | M14 (the interpreter and every default applet run under them, `cat /dev/zero` into a home file stops at 64 MiB killed by `SIGXFSZ`, the shell reads each limit as set, soft and hard, and a raise of each past its hard one is refused) |
| convenience | `PATH` set to the commands directory, `TMPDIR` to home's `.tmp` | nothing: not a control, `TMPDIR` keeping temporaries off a `/tmp` the wall does not grant | M11 |

**Every refusal of the seccomp filter answers `EACCES`**, one answer for the whole
filter (#587, the Planner's ruling of 2026-11-17). On the shell's layers the attribute
calls do not answer it themselves: they answer `EPERM` for a caller who does not own the
file or lacks a capability, and `EOPNOTSUPP` or `ENOTTY` where the filesystem keeps no
such attribute. So a refusal reads as the filter's, to an operator and to a test,
whatever filesystem the home sits on. A security module that denies the `ioctl` would
answer `EACCES` as well, and the shell's layers use none (this section's opening).

**Which layer is the wall**: Landlock. Every other row narrows what the wall leaves or
bounds what runs inside it, and none is relied on for the command list. **The full path
to the busybox file, invoked with any compiled-in applet's name, runs that applet**, and
the busybox binary's own `busybox <applet>` form does the same, so the compiled-in set
is the command list whatever `PATH` says or a command names. The interpreter does the
same: the pinned configuration carries `FEATURE_SH_STANDALONE`, so ash runs any
compiled-in applet by its name without a `PATH` lookup, and the boundary is the
compiled set's equality with the list, never `PATH`. `RLIMIT_NPROC` is not used,
counting every process of the agent's uid, the worker's organs among them. **Bounding the
number of a shell's processes is an open question**: it belongs to `pids.max` on `tools/`,
and no controller is enabled on the agent's cgroups (`weaver-admin-Spec` section 6.1),
so `pids` is not delegated there today, though the box's own hierarchy offers it. Electing
it means enabling `pids` in `worker/`'s `cgroup.subtree_control`, which meets the agent's
own move into `worker/` (C1's first exception) and must place it first.

**TCP for the shell is an open question, with its bar named.** This act elects no
network, on the operator's ruling of no network by default and minimal access. A later act
may elect TCP together with a TCP-capable applet, and it brings back three things: an
elected-port field in the declaration and the grant, the filter admitting `AF_INET` and
`AF_INET6` as `SOCK_STREAM` with protocol 0 or `IPPROTO_TCP` only, since Landlock's TCP
rights do not bound an MPTCP or an SCTP stream socket (M9b), and an end-to-end connect
through the production busybox, an elected port reached and every other refused, before
the election is offered. M5 (connect bounded by an allowed port), M5b (bind refused
everywhere), M9b (the protocol pin required) and M9c (a pathname `connect` bounded only
with `RESOLVE_UNIX` handled) stand as that act's evidence.

**Every layer fails closed.** At the raise, where the instruction grants the shell, this
crate reads the Landlock ABI and refuses the raise `BoundaryUnverified` below 6, and the
same where the ABI query itself fails, Landlock absent from the kernel or disabled at
boot answering it as one below 6, so the load rolls back and no shell is ever offered
unconfined. **The raise refuses the same way** where the gate's uid has no home in the
account database, or a home that is not an absolute directory below `/` owned by that
uid and not a link (a home of `/` would grant every right but execute on the whole
filesystem), where the granted binary is not a regular file or `commands/` is not a
directory of root's, each judged by `fstat` on the `O_PATH` descriptor the rule then
uses, opened without following a link (a directory in the binary's place would grant
execute beneath it), where a ruled rlimit is above the gate's own hard limit (the child
cannot raise a hard limit, so every spawn would fail), and where home's `.tmp` cannot be
made or stands as anything but a directory. In the child, a `setrlimit`, a `prctl`, a seccomp load or a
`landlock_restrict_self` that fails ends the child before its exec, the spawn failing,
and the execution is answered `Errored` with nothing run, as a move that fails is. **Both
filters need no-new-privs**, and the kernel refuses each without it (M13:
`landlock_restrict_self` `EPERM`, the seccomp load `EACCES`), so that `prctl` comes
first. **Nothing runs unconfined on a kernel that lacks a primitive.**

**The grant's bound on a subverted worker is the uid.** The coordinator loop carries the
grant to the raise uninterpreted, so a worker subverted could forward a grant wider than
admin built, another path. This crate runs as the agent's uid, as the worker does,
and every layer narrows what that uid reaches and none widens it, so a forged grant
reaches nothing the uid did not already, which a subverted worker holds in any case.

`TMPDIR` is home's `.tmp`, which this crate makes, as the agent's uid, at the raise where
the shell is granted, so a command's temporaries land inside the wall rather than on a
`/tmp` it does not grant (M11).

**The commands directory** is the agent's `commands/` in its run directory on tmpfs
(`weaver-admin-Spec` section 6): root-owned `0755`, one symlink per listed applet to the
busybox file, no entry for the interpreter, rebuilt by admin's start step at every load
and removed at the run end. It is `PATH` and a listing, and the wall does not depend on
it.

### 8.2 shell-con's execution

**This crate holds shell-con's two tools, `run_python` and `write_file`, and executes
neither itself** (`weaver-gate-shell-con-contract` sections 1 and 2): it dials shell-con,
a registered service admin's start step stands under shell-con's own account, once for
each call, and carries the answer back on the execution exchange of
`weaver-coordinator-gate-contract` section 2. **The two are offered only where the
declaration elects them**: the raise instruction carries shell-con's grant where
`tool-set` names `run_python` or `write_file` (`weaver-types-Spec` section 2), and a
call of either with no grant refuses by name with nothing sent, as the shell does with
no grant. Each is offered where `tool-set` names it, and a name `tool-set` leaves out
refuses by name though the other is granted: **the grant names which**, its `tools`
member, which admin authors from `tool-set` (the operator's approval of 2026-12-21,
`weaver-types-Spec` section 2), so this crate refuses by its own knowledge.
**The raise judges the grant before the bind**: a `tools` that is not one or two of the
shell-con's two names, each once, refuses `ConfigInvalid` naming `tool-set`, and a grant
with nothing at descriptor 5 refuses `BoundaryUnverified` (section 2), each with nothing
held.

**The grant names ten facts, each authored by admin** (contract section 9): shell-con
tools `tool-set` elects, above; shell-con's socket, `shell-con.sock` in `shell-con/` in the
agent's run directory (contract section 1); shell-con's uid, `weaver-<agent>-shellcon`'s;
the pinned interpreter's path and its tree's manifest sha256, which this crate does not
use; the capture bound (contract section 4), from which this crate derives the
answer bound; the declaration's `tool-answer-bytes`, which the cut below fits an answer
to; and three the coordinator loop reads and this crate does not use, the declared
clock maximum, which clocks shell-con's calls, and the code and file bounds, which the
schemas state (`weaver-types-Spec` section 2.2).
This crate reads no admin root, so the ten reach it here or nowhere, as the shell's
paths do.

**The call's arguments** (the operator's approval of 2026-12-21). `run_python`
takes `{"code": "<program>"}` alone. `write_file` takes `{"path": "<relative path>",
"content": "<UTF-8 text>"}`, and this crate carries the content's bytes as the
request's `base64`. Arguments that are not one JSON object, a member missing, a member
not named here, or a member that is not a string refuse in this crate's voice with
nothing sent, as the shell's missing command does. The path's grammar is shell-con's
to judge (`path_refused`). Binary content waits for a need. **A clock of 0, or one past
shell-con's ceiling of 3600 seconds** (`weaver-types-Spec` section 2), refuses the same
way, so the wait below is bounded; the declared maximum is shell-con's to judge
(`timeout_refused`).

**The dial, per call** (contract section 1):

1. This crate makes the call's `id`, the execution exchange's ordinal as 16 lowercase
   hexadecimal characters, unique within the load, and connects to the grant's socket.
   A shell-con lost earlier in the load is not dialled (the loss, below). No socket, or a
   connect refused, answers the call `Errored` `shell_con_unreachable`, and nothing ran.
   **The connect is bounded**: non-blocking, retried while shell-con's backlog is
   full, until the call's clock plus the answer's 20 seconds, past which the call
   answers `shell_con_unreachable` with nothing sent, so a shell-con that never accepts is
   no hung call and no loss. **Each retry reads the channel**: a cancel or an
   interrupt heard before the connect stands ends the call at once, `Killed` by the
   coordinator loop's own cause with no partial, nothing sent and nothing run, for
   either tool, through the same drain as any answer.
2. It reads the peer's credentials by `SO_PEERCRED` before it writes a byte. A peer
   whose uid is not the grant's answers the call `Errored` `shell_con_untrusted`, the
   connection closed with nothing sent. The uid names shell-con because shell-con
   listens only after its drop, only root and shell-con's uid can make an entry in
   `shell-con/`, and a request's code is granted nothing beneath it (contract section 1).
3. It writes the one request line, `run_python` or `write_file` with the call's
   `timeout_ms`, and reads one answer line. A cancel or the unload's interrupt
   (`ToolInterrupt`) inside the call is sent as the one cancel line, `by` `cancel` or
   `unload`, for a `run_python` alone; a cancel for a `write_file` is not sent
   (contract section 5). **An interrupt `by` `flow_failure` is sent `unload`**, the
   line naming only the two, and the call is answered `Killed` with the coordinator
   loop's own cause, `flow_failure` where the coordinator loop named it, before the
   cancel line or after it, shell-con's `killed` object riding in `partial` as sent
   (the operator's approval of 2026-12-21), or cut as any answer is (the cut, below).
   **The wait and the channel are read on every pass** of the read,
   a pass that read bytes skipping only the poll, and only the bytes a pass read are
   searched for the newline, so a shell-con that streams holds neither the clock nor a
   cancel off, and the read stays linear toward the bound.

**The answers carried** (contract section 3). shell-con's `result`, `refused`,
`errored` and `killed` cross as the exchange's `Result`, `Refused`, `Errored` and
`Killed` with shell-con's words and members as it sent them wherever the object fits
the grant's number, this crate then reading the line's shape and never its content.
The one exception is an object too long for it, which this crate shortens (the cut,
below). `killed`'s `by` is the clock, the cancel or the
unload, as the shell's is. **No answer is a `Result` unless shell-con said `result`.**
**Each carries shell-con's inner object as its own JSON text** (the operator's approval
of 2026-12-21): `Result`'s `content`, `Refused`'s `reason`, `Errored`'s
`detail` and `Killed`'s `partial` are that object's bytes as the line carried them,
never re-encoded, where they fit. The shape read is one member naming the kind; an
object repeating the call's `id`, or for a `refused` an `id` of `null`; no key repeated
in either object; no member named `stderr_dropped_before`, `path_dropped` or
`detail_dropped`, which are this crate's alone to write (the cut, below); a `word` for
`refused` and `errored`; and for `killed` a `by` of `clock`, or the word of the cancel
line this crate sent, so a `killed` by `cancel` or `unload` with no line sent is out of
shape. **A `refused` may carry `null`** because shell-con refuses a line it could not
read an id from, and its `busy`, `stopping`, `request_too_large` and `request_late`
carry none (contract section 3); each call holds its own connection, so the refusal is
this call's, and a healthy shell-con that refuses is no loss. **A repeated key is out of
shape** because a map keeping the last would let a second `id` or `by` pass the read.
Any other shape is a loss. **This crate's own three words take the same shape**,
`{"id":"<the call's id>", "word":"shell_con_lost","detail":"<text>"}` and likewise
`shell_con_unreachable` and `shell_con_untrusted`, so the record reads every shell-con
word one way. The object always fits the least bound once its `detail` is shortened (the
cut, below). One that did not would still answer the call by its word, with a `null`
`id` and a fixed `detail`, and never end this crate. Its refusals before any dial stay
prose, as the shell's do.

**The answer bound**: four times the capture bound and 64 KiB, one answer line as this
crate reads it (contract section 4). A line past it, or out of the contract's shape, is
a loss.

**The cut to the grant's number** (the operator's approvals of 2026-12-24 and
2026-12-25). The answer line may hold megabytes, and the model is given at most
`tool-answer-bytes` of it, the grant's `answer_bytes`, counted as the JSON string the
object rides in, escaped (`weaver-coordinator-gate-contract` section 2). Its room is section
8's, measured as the message renders the object's text: the number less the string's two
quotes, and for every kind but a `result` less the coordinator loop's 100 bytes. **An
object that fits crosses byte for byte and is never rebuilt.** Most that do not are a
`result` or a `killed` whose captured streams are too long, and this crate rebuilds
each: its members in shell-con's order, each value shell-con's own text, but the two
streams' members and the `_dropped` counts of the streams cut, and with the one member
step 7 adds. The rebuilt object has no space between its members and its two streams in
`serde_json`'s own escapes, so an object too long only by shell-con's spacing between
its members, or by escapes in a stream that JSON does not require, fits once rebuilt,
with no stream cut and no count changed. Every other member's value stays shell-con's
text, its own spacing and escapes with it.

1. The object is costed with each stream empty and each stream's count as shell-con
   sent it. What is left of the room is the streams'.
2. Each stream is sure of half of it, and takes what the other does not use.
3. **A stream that is cut pays from its own share for what its cut adds to the
   object**: the digits its count gains (step 6) and, for stderr, the member of step 7
   with its digits. A stream keeps the most whole units (step 5) that fit its share so
   charged, so no room is held for a count beyond the digits it is written with. The
   rebuilt object therefore never renders past the room, and where a stream is cut the
   room left unused is less than one more unit of a stream that was cut. A stderr that
   is cut at all gives up the member's 27 bytes and its digits beside what it loses.
4. **Stdout keeps its start and stderr keeps its end**, an error's last line being the
   one that matters. The end is the end of what shell-con captured: shell-con keeps
   the first bytes of a stream up to the capture bound (contract section 3), so the end
   of a longer stderr is gone before the answer is written. At the least number, 1,024,
   with both streams full, stderr keeps at least its last 300 rendered bytes, which hold
   a traceback's last line.
5. A plain stream is cut on a whole character, each charged what it takes escaped
   inside the object and again inside the message: a quote or a backslash four bytes, a
   tab, a line feed or a carriage return three, any other character its UTF-8 length.
   No other control character stands in a plain stream shell-con writes (contract
   section 3), and one that did would be charged its own doubled escape, seven bytes at
   most.
   A `_base64` stream is cut on whole groups of four characters, a start of them for
   stdout and an end of them for stderr, so what is kept is still standard base64. A
   stream keeps its member's kind.
6. **The bytes cut are added to the stream's `_dropped`**, counted in the program's own
   bytes, a `_base64` stream's as decoded, and the sum saturates. Kept and dropped
   together therefore still count what the program wrote. A stream that is not cut
   keeps its count as shell-con sent it.
7. **A stderr that is cut carries `stderr_dropped_before`**, which this crate writes
   right after `stderr_dropped`: the bytes it cut, counted as step 6 counts them, all
   of which went before the kept text. `stderr_dropped` stays the total, so the
   difference is what shell-con discarded past its capture bound, after the text
   (contract section 3). A stderr that crosses whole carries no such member, and
   stdout never does: what stdout loses, by shell-con or by this crate, follows its
   kept start.

**An object with no stream has its one long text shortened** (contract section 3), at a
number too near its low end to hold it: a `write_file`'s `result` its `path`, of at most
1,024 bytes, which keeps its end, the file's own name; and a `refused` or an `errored`
its `detail`, of at most 1,024 bytes, which keeps its start. The text is cut on a whole
character, costed as step 5 costs a plain stream's, and the member after it,
`path_dropped` or `detail_dropped`, counts the bytes gone. A text that fits once the
object is written compactly is not cut and gains no count. **This crate's own three
words are shortened the same way, and keep to 1,024 whatever is declared**, as its
prose refusals do (section 8).

**An object past the room that cannot be shortened is out of shape, a loss** whose
reason names the room: a `result` or a `killed` with neither a stream nor a `path`; a
`refused` or an `errored` with no `detail`; a `path` or a `detail` that is not a string;
a stream carried by both its members, or not as a string, or as a `_base64` that is not
whole groups of standard base64; a stream that must be cut whose `_dropped` is absent or
is not a non-negative integer; and members other than the streams that pass the room by
themselves, or that leave a stream's share too small for any cut of it, which costs at
least what step 3 charges. A stream is sure of its half and no more than the other
leaves, so the other does not yield its half to make such a share larger. **This crate's
own refusal or loss that quotes the caller's or shell-con's text quotes at most 256
bytes of it**, by the floor's `echoed` (`weaver-types-Spec` section 4): a member the
tool does not take, and a key shell-con's object repeats.

**The loss** (contract section 7). shell-con is lost when it closes the connection
before its answer, sends a line past the answer bound or out of shape, or sends nothing
until 20 seconds past the call's clock, or past the cancel where one was sent first
(contract section 5). The request it held may still run, so this crate answers nothing
until everything shell-con started is gone:

1. It writes `cgroup.kill` of shell-con's whole cgroup, beneath the handle on that
   cgroup at descriptor 5 (section 2), which the worker hands it at its fork
   (`weaver-coordinator-Spec` section 2.2,
   `weaver-admin-Spec` section 6.1). The agent's group, `weaver-<agent>`, holds that
   one file, and shell-con's account does not.
2. It waits for the cgroup's `cgroup.events` to read `populated 0`, within 10 seconds,
   so the call completes by its deadline, the clock plus the containment bound.
3. It answers the call `Errored` `shell_con_lost`. The outcome is indeterminate, and the
   call is never re-run automatically.
4. It answers every later call of the load `Errored` `shell_con_unreachable`, and writes
   one line naming the loss to the worker's log. shell-con is not stood again within
   the load.

**Where it cannot contain the loss**, its write of `cgroup.kill` failing or the cgroup
not empty within the 10 seconds, it exits with the call unanswered, as for a shell it
cannot contain (section 8). The coordinator loop closes the call
`Killed { by: fault }`, and the worker's kill and wait reach shell-con's cgroup as
they reach `tools/` (`weaver-admin-Spec` section 6.1).

**The deadline holds by construction** (contract section 5): shell-con's own ending
takes at most 15 of the 20 seconds, this crate's kill at a loss at most 10 more, so an
answered call completes by the clock plus the 30-second containment bound, and a gate
that cannot contain exits by it.

**The watches** are plain tests against a stand-in shell-con: a listener the suite binds,
which answers as each test scripts it, and a plain folder holding `cgroup.kill` and
`cgroup.events` as shell-con's cgroup. shell-con's tools spawn nothing in this crate,
so none needs a delegated scope. Each is confirmed by the removal named:

- **The grant names the tool**: a tool its `tools` leaves out refuses with nothing
  dialled. It fails where the check is dropped and the stand-in is dialled.
- **The raise judges the grant**: a `tools` out of shape refuses `ConfigInvalid`
  naming `tool-set`, and nothing at 5 `BoundaryUnverified`, each with no listener
  bound. It fails where either check is dropped. Something at 5 that is not a cgroup
  refuses every directive, and fails where entry stops adopting 5.
- **The arguments**: each shape out of the two refuses with nothing dialled, and the
  request lines carry the call, `write_file`'s content as standard base64. It fails
  where the stray-member check is dropped and the stand-in is dialled.
- **The peer's uid**: a peer of another uid answers `shell_con_untrusted`, and the
  stand-in reads no byte. It fails where the comparison is dropped.
- **Each kind crosses as shell-con's own object**: the four kinds' text arrives
  byte for byte, their members' order kept. It fails where the object is re-encoded.
- **An object that fits is never rebuilt**: one with shell-con's own spacing and
  escapes, and one of exactly the room, cross byte for byte, and one byte more costs
  one byte of its stream. It fails where every object is rebuilt, or the fit is
  judged with `<`.
- **An object too long only by its writing loses nothing**: spaced between its
  members, or with a stream escape JSON does not require, and compact at the room or
  1 to 40 bytes short of it, it
  crosses compact with no stream byte cut and no count changed. It fails where room
  is held back for digits no count has, or a stream that exactly fills its room is
  cut.
- **A cut drops no more than it must**: an object 1 to 12,345 bytes past the room
  loses exactly the fewest characters or groups whose loss covers that and what the
  cut adds, for a stdout and a stderr of one-byte characters, quotes, and a `_base64`
  stream, with a count shell-con held of one, two and six digits. On every cut the
  suite makes, the room left unused is less than one unit of a stream that was cut,
  and a sweep of 40 alignments of mixed text holds it. These fail where a count is
  held at more digits than the cut writes.
- **A stream is cut to nothing before the answer is lost**: other members that leave
  a stream exactly what step 3 charges cross with the stream empty, to the byte, and
  one byte less is a loss. It fails where the cut is charged nothing for what it adds.
- **A share too small for any cut of its stream is a loss**: with 50 bytes for the
  two streams, a stdout that fills its half leaves a 40-byte stderr neither its whole
  nor a cut, and with 100 the same answer crosses, stderr whole. It fails where stdout
  is given only what a stderr that fits alone leaves.
- **A stderr cut at its start counts what went before**: plain and `_base64` of each
  padding, in a `result` and a `killed`, the member stands right after
  `stderr_dropped` and holds the bytes cut, the total less it is shell-con's own
  count, and it stays exact where the total saturates. A stderr that crosses whole
  beside a stdout that is cut, and one in an object rebuilt only for its spacing,
  carry none. These fail where the member is left out, holds the total, counts a
  `_base64` stream's characters, or is written for every stderr.
- **A count of this crate's shell-con wrote is a loss**, each of the three, in each
  kind, fitting the message or not, and through the dial it is contained and latched. It
  fails where the object is carried as any other member is.
- **A cut object keeps its invariants**, asserted on every cut the suite makes: it
  renders within the bound in the longest message and is sent on a real channel;
  each stream keeps its member's kind; stdout keeps a start and stderr an end; kept
  and dropped together are unchanged; a plain stream is still UTF-8 and a `_base64`
  one still decodes strictly; and the object is shell-con's own, member for member
  in its order, but for the streams, their counts and step 7's member. The cases are
  all quotes, all line feeds and all backslashes, each kept to the exact count step 3
  allows;
  multibyte text set off so the cut cannot fall on a boundary by luck; `_base64`
  streams of each padding; one plain beside one `_base64`; a short stream beside a
  long one, each way; a count shell-con already held, and one that saturates; and
  16 MiB in each stream. These fail where a character is charged its raw bytes or a
  single escape, where the cut falls inside a character or a group, where stderr
  keeps its start, where each stream has half and no more, and where the cut's count
  replaces shell-con's.
- **The rebuilt object is judged by its type.** No room makes this cut pass the room, so
  no test can drive the judgment through the call. The cut answers a type whose one
  constructor is the judgment, so a cut handed on unjudged does not compile.
- **A killed partial cut under `unload` sends after the flow failure's rename**: one
  of exactly the room fills the longest message to the byte once renamed. It fails
  where the reserve is sized with `unload`'s own word.
- **The model is given at most the grant's number**, and the object stays whole: at
  1,024, 16,384 and 61,440, for a `result` and a `killed`, of stdout alone, stderr alone
  and both, over the same texts as section 8's watch and a `_base64` stream, the answer
  parses, is within the number with the coordinator loop's words before it, and its kept
  and dropped bytes sum to what the program wrote. It fails where the message's room is
  used, or where the coordinator loop's words are left out.
- **A traceback's last line is kept at 1,024** beside a full stdout, in a `result` and a
  `killed`. It fails where stderr keeps its start.
- **An answer with no stream is shortened and is no loss**: a `write_file`'s `result`
  with a 1,024-byte path, a `refused` and an `errored` with a 1,024-byte `detail`, plain
  and of quotes, at 1,024, and each crosses byte for byte at 16,384. The counts are
  exact. It fails where such an object is a loss, where the path keeps its start, or
  where a count is left out.
- **An object that cannot be cut is a loss naming the room**, each case above, and
  through the dial it is contained and latched. A count the cut does not need may
  be absent. These fail where the object is carried uncut, and where both counts
  are demanded of every cut.
- **A quoted name is held to the echo bound**: a long stray member and a long
  repeated key. It fails where either is quoted whole.
- **One cancel line, for `run_python` alone**: a cancel and both interrupts each
  send one line, the interrupt's `unload`, and are answered with the coordinator loop's
  own cause. A cancel for `write_file` sends none. Each fails where the line is dropped
  or sent for both tools, and the interrupt's where `flow_failure` is answered
  `unload`. An unload, then a flow failure while shell-con answers, names the flow
  failure, and fails where the loop's raise is dropped. A flow failure heard after
  the answer is read, before it is sent, names it too, held in that window by a
  test hook, and fails where the answer ignores the drain's cause. A `killed` by
  `cancel` or `unload` with no line sent is a loss, and fails where the check reads
  the coordinator loop's cause instead of the line.
- **The answer bound is inclusive**: a line of exactly the bound is carried, cut to
  the grant's number, and one past it is a loss. It fails where the comparison reads
  `>=`.
- **The loss is contained before its answer, and latched**: each way shell-con is
  lost writes `cgroup.kill` before `shell_con_lost`, and the load's next call answers
  `shell_con_unreachable` with nothing dialled. A cgroup that does not empty leaves the
  call unanswered. These fail where the answer precedes the kill, where the latch is
  dropped, or where an uncontained loss is answered.
- **A `refused` with `id` `null` is carried**, each of shell-con's five such words,
  with nothing killed or latched, while `result`, `errored` and `killed` with `null`
  are losses. It fails where the `null` arm is dropped.
- **A repeated key is a loss**: the kind twice, refused as two members, and `id` or
  `by` twice in either order. It fails where the object's repeat is ignored, on the
  cases whose acceptable value comes first.
- **The read is linear and hears the channel**: a 16 MiB answer is carried within the
  clock and its wait, cut to the grant's number, and fails where each chunk rescans the
  buffer. A stand-in streaming whitespace is cancelled and answers, and fails where a
  pass that read bytes skips the channel.
- **The connect is bounded**: a shell-con whose backlog is full answers
  `shell_con_unreachable` within the wait, with nothing killed or latched, and fails
  where the connect blocks. A cancel, an unload or a flow failure heard while it
  retries ends the call `Killed` by that cause with no partial, and fails where the
  retry does not read the channel.
- **A raise with the grant and its cgroup at 5 installs the dial**: through the
  binary, the raise answers `GateReady` and a `run_python` answers
  `shell_con_unreachable` in shell-con's shape. It fails where the install is
  dropped.
