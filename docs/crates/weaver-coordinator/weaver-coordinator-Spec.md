# weaver-coordinator - Spec

**Status:** MERGED. Cut 2026-08-02, fourth of the Spec pass and the first above the
floor. Code is written against it under the gates of Working Process section 6.

**Date filed:** 2026-08-02
**Document ID:** `weaver-coordinator-Spec`
**Parent:** `weaver-coordinator-PRD`
**Editorial:** Per the Working Rules.
**Landing PR:** #619

---

## 0. What this document is

Build instructions for `weaver-coordinator`: the module layout, the item signatures,
the channel mechanics this crate holds, the descriptor custody as code, and the
elections a builder would otherwise invent. It is derived from
`weaver-coordinator-PRD` and from the contracts this crate is party to, which that
charter's section 4 counts at nine: `weaver-admin-coordinator-contract`,
`weaver-coordinator-gate-contract`, `weaver-coordinator-spu-contract`,
`weaver-coordinator-spu-decode-contract`, `weaver-coordinator-spu-classify-contract`,
`weaver-coordinator-state-contract`, `weaver-coordinator-trace-contract`,
`weaver-coordinator-diagnostic-contract`, and `weaver-coordinator-loop-contract`, together with
`weaver-organ-channel`, the drawn material the three organ-channel contracts share.
**This document derives from all nine.**

Level discipline. The charter says what the crate needs and why. This document
says how it is represented, and per gate G2 it elects against grounds the charter
and the contracts state rather than developing grounds of its own. Where this
document and the charter disagree the charter yields nothing.

**This document declares its crate's assertion records, less five claims stated and
declared elsewhere, and no other record,** per Document Format sections 3 and 4 as of
the notation of 2026-08-03, which retired the no-records sentence this paragraph
replaces. The exception is the five replay claims this crate asserts and
`weaver-diagnostic-Spec` both states and declares, at its sections 3.3 and 4 and
sorted at its section 7. This document states none of the five, so it declares neither
their nodes nor their edges, and declaring them here would be the duplicate the format
forbids while dropping them silently would leave part of this crate's assertion set
with nothing recording where it went. **The rule admitting a second `asserts` edge is
owed to `WeaverTools-Document-Format`**, whose section 4 states no cardinality for
that edge, and issue #631 carries the debt. The disposition is argued at that Spec's
section 7 rather than here. The charter stays the source of this crate's node, its
parent edge, its two floor links, its declared seams, and its artifact edges, and a
Spec that restated any of them would give the mapper two sources for one record, per
that format's section 1. What this document sources is the claims code must conform
to, declared at the clauses that argue them rather than gathered in one place, per
that format's section 6, and `asserts` runs from the crate rather than from this
document, which is why the document needs no node of its own.

**A claim this Spec leans on and another Spec argues carries no record here,** and
there are ten of them. Four are `weaver-types-Spec`'s: the `SOCK_SEQPACKET`
election of its section 4, the 64 kibibyte envelope bound that election carries,
the three exhaustive wire enums of its section 4.2, and loop 0's JSON encoding of
its section 4.3. Two are `weaver-traits-Spec`'s: the tool trait's absent safety
classification of its section 5, leaned on in section 6, and the provider trait's
dyn-compatibility of its section 6, leaned on in section 5. Three are
`weaver-trace-Spec`'s: the identity newtypes whose conversion that Spec's section
1 places at this crate's submit call, the envelope index its section 4 holds for
the assembly read, and the recorder reporting pressure rather than authoring it,
its section 6. One is `weaver-gate-Spec`'s, the parent-death signal's
thread-scoped guarantee of its section 2, leaned on in section 1. A node declared
twice is the one-name-two-nodes defect that format forbids, and a reliance stays
prose because a citation is what it is.

**It is written from the merged corpus alone,** per the ruling of 2026-08-01 that
keeps the old tree's Specs out of the Spec pass. Where a question of fact about
the old tree mattered, the fact is cited as a fact and decides nothing.

**What this Spec could settle at its cut was bounded by what was chartered, and
the bound was not a gap.** The token workflow and the tool workflow were
unchartered then, so the decode exchanges, the turn ingress traffic, the
per-model assembly layer, and tool dispatch deferred here with their settlers
named, the same half-chartered discipline the SPU and gate charters ran on. What
was fully specifiable first was the lifecycle interior of loop 0, trace
authorship, and the descriptor custody that protects the record, which is the
spine of the deliverable rather than its leftovers.

## 1. The crate

**Layout.** One module per obligation, re-exported at the root.

    src/lib.rs         re-exports, and nothing else
    src/channel.rs     organ-channel I/O and descriptor custody, section 2
    src/spawn.rs       the organ fork's six calls, section 2.2
    src/lifecycle.rs   the harness type, the run state, the fan-out, section 3
    src/lifecycle/consults.rs  the further models' SPUs, section 3
    src/authorship.rs  trace authorship, section 4
    src/assembly.rs    prompt assembly's deterministic floor, section 5
    src/tools.rs       the granted tool result, section 6
    src/tools_cgroup.rs  the worker's part of the agent's cgroup, section 2.2
    src/engine.rs      loop 1's seat, the extension seam, sections 6 and 6.1
    src/contexts.rs    the session's contexts as the harness keeps them, section 6
    src/seat.rs        the seat a loop composes against, section 2.5
    src/loop_arm.rs    the run's standing loop, section 2.5
    src/loop_relay.rs  the relay over the loop's pair, section 2.5
    src/state.rs       the state seam's ask end, section 6
    src/state_change.rs  a loop's change of a declared table's row, section 6
    src/filtered.rs    what the operator's rules landed, section 4
    src/flow.rs        the service's two flow lines, section 4
    src/lifecycle_table.rs  the in-run event and organ-death tables, section 8
    src/open_evidence.rs  the check of the SPU's open evidence
    src/replay.rs      the diagnostic replay loop, section 6.2
    src/lifecycle/feed.rs  the feeding of a run that plays on, section 6.1
    src/failure.rs     the failure vocabulary, section 7
    src/record.rs      the run's record, one shape over two mechanisms, section 9

    src/bin/worker/main.rs    the composition root, framework, section 6
    src/bin/weaver-loop-launch/  the loop's launcher, section 2.5
    dev_ste_driver/    the external STE driver's policy, built by a test

The library holds the framework and the `worker` bin target holds the composition root.
No loop is compiled into it (section 2.5). The `weaver-loop-launch` bin target is the
loop's launcher, which lays the loop runner's walls and executes the interpreter
(section 2.5). It links nothing of the library. The Python worker, its loop scripts, the
`pyworker` feature and the pyo3 dependency retire on the operator's ruling of 2026-10-20
(#180). The manifest instrument checks declared dependencies, including optional ones,
and the bin inventory, which is exactly `weaver-loop-launch` and `worker`. No pyo3
dependency or second worker target is carried.

**The label seam's ask end has no module of its own.** Section 6 says where it
stands.

**The dev boundary is visible in the filesystem, per the architecture seat's
directive of 2026-08-13.** A directory the developer is meant to edit carries
the `dev_` prefix, underscore because Rust's module names take no hyphen, and
no directory without the prefix is theirs to touch. `dev_ste_driver/` carries
it: it holds the external STE driver's policy, which `tests/ste_conversion.rs`
compiles and the library does not. No loop body stands in this crate, the loop
being a file in the agent's loop folder. Everything outside the `dev_`
directories is framework. The convention is general: a later builder-editable
surface takes the same prefix at its own directory, named when its act charters
it. **The blade holds at the bin boundary.** A bin target compiles as its own
crate linking this library, so the crate-private constructor stays unreachable
from the `worker` bin and the `E0624` pin of section 8 keeps its subject, where
a module inside the library would see private items and the blade would die
silently.

**Loops are Python**, on the operator's ruling of 2026-11-29: "Loops are Python. The
compiled-loop fallback is dropped for this release." A serving run composes with the
wire file admin finds laid in the agent's loop folder. The loop runner runs it on the
interpreter the grant names, under the launcher's walls, and the relay answers it
through the granted seat (section 2.5).
- **No default loop.** No loop ships with the stack, and an agent is laid with none
  until a release decides a default (the operator's ruling of 2026-12-08). The operator
  builds an agent's first loop in Weaver Web, which lays it through admin's
  `install-loop` (`weaver-admin-Spec` section 4). A serving run with no loop laid is
  refused, never served by a loop compiled into the worker.
- **Compiling a loop to Rust** is a candidate for a second major release.
- There is no `WEAVER_PY_LOOP` override or `--loop-file` argument, and the declaration
  parser refuses `loop-file` by name.
The compiled worker's argument parser continues to refuse unknown flags. Which worker
binary admin starts stays a provisioning fact.

```graph
node: harness-dev-boundary-in-the-filesystem
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-dev-boundary-in-the-filesystem
```

**Edition and toolchain.** Edition 2024 on the pinned nightly, no nightly
feature used.

**The dependency set is four internal crates and four external ones, and each is
argued.** **It became four when `weaver-diagnostic` was built**, that crate being the
mechanism this crate authors a diagnostic-trace through per the ruling of 2026-08-24,
and a mechanism this crate authors through is linked rather than dialed, which is the
ground `weaver-trace` already stands on. The count here is the manifest's and the
manifest holds four, so the record below reads against what `Cargo.toml` carries and
that file and the corpus's ruling now say the same thing. `weaver-traits` and
`weaver-types` are the floor links the charter declares, the first for the message
model the authoring path licenses, the second for
the wire vocabulary of loop 0 and the identity types the envelope carries.
`weaver-types` is taken **without its `config` feature**: this crate reads no field from
the agent config's file, so it links no parser. The SPU instruction and the gate
instruction are config sections this crate does consume, arriving over the coordination
seam inside the enter directive, already validated, which is the file read staying
admin's, and the readout election rides the first uninterpreted to the admit. The
tool set reaches this crate as two grants beside the gate instruction, the shell's (#29)
and shell-con's (`weaver-types-Spec` section 2), already validated: this crate offers
the schema of each tool the two elect and opens that tool's executions (sections 5 and
6), and where both are absent it offers none. The
permission mode is retired. **The featureless link rests on a placement owed to
`weaver-types-Spec`.** `SpuInstruction` and `GateInstruction` are config fields and wire
types at once, that Spec defines them in the module its `config` feature gates while
ruling the wire types unconditional, and this crate can construct a directive with the
feature off only if the two types sit on the unconditional side. The owed edit is filed
on the working list rather than made here, a correction to a merged document landing
after this branch rather than beside it. `weaver-trace` is the seam tagged `link`, the
recorder this crate authors through under a serving binding, and `weaver-diagnostic`
is the recorder it authors through under a diagnostic one, per apex section 6 as
ruled 2026-08-24, and it stands in the set on the same ground, the member being
built and the manifest declaring it.
**Its contract landed 2026-08-27 and its edge with it.** `weaver-trace`'s link is
recorded as a seam tagged `link` via `weaver-coordinator-trace-contract`, and the
diagnostic member's is recorded the same way via
`weaver-coordinator-diagnostic-contract`, declared in `weaver-coordinator-PRD` section 4
where the asking side carries it. **The graph and the manifest are both at four**,
having parted on purpose while the member was unbuilt: an edge is declared by a
document and a dependency by a manifest, so the act that wrote the papers moved the
first and the act that wrote the crate moved the second, and the second has landed.
**This section's list reads against the manifest**, which is the instrument that
checks it, and `tests/manifest.rs` asserts the four-crate set and cites this
section for it, so a list at three was the list being behind rather than the tree
being ahead. `serde_json` encodes and decodes the loop 0 envelopes, whose JSON
election is `weaver-types-Spec` section 4.3's. `serde` carries the loop relay's
strict read of the loop's frames, since a derive or `serde_json`'s value takes what
`weaver-coordinator-loop-contract` section 2 makes a break. `sha2` takes the sha256
digests this crate checks named files against and records. `nix` is the OS surface,
elected in section 2.4 where the grounds and the record live. **The set and the feature
are two records rather than one.** Gate H2 reads the internal edges against
the graph and reads no feature list, and the featureless take is a `Cargo.toml` fact of
its own, so a single record would hand one instrument's read to a claim it does not
cover. **The set grounds in the socket invariant and the feature grounds in nothing.**
Apex section 5.1 is the reason the two organs appear nowhere in this list: a crate this
one asks to do something is reached over a socket, so the internal set is the floor plus
the two recorders this crate authors through, each linked because the call crosses no
process line, which is what apex section 5.1's rule turns on. The coordinator loop does
ask each to record, which is why the record is a `seam` tagged `link` rather than a
`floor-link`. Which features a floor link is taken with is a build election that
would read the same under any invariant.

```graph
node: harness-internal-dependency-set
kind: assertion
tag: manifest

edge: asserts
from: weaver-coordinator
to: harness-internal-dependency-set

edge: grounds
from: harness-internal-dependency-set
to: axiom-floor-is-vocabulary-behavior-is-socket

node: harness-types-without-config
kind: assertion
tag: manifest

edge: asserts
from: weaver-coordinator
to: harness-types-without-config
```

**No async runtime, no logging, no HTTP.** The old tree's harness carried tokio
with every feature, `async-trait`, `tracing` with two subscriber crates, and an
outbound HTTP client, and none of it crosses, per apex section 7: nothing in
loop 0 or the trace seam awaits anything, the lifecycle interior is serial by
charter, and the executor question belongs to the token workflow with a latency
measurement in hand, per `weaver-traits-Spec` section 6. A logging crate would
be a second account beside the one the program exists to produce. The absence
is checked by the same build-time `cargo tree` assertion the floor Specs share.

```graph
node: harness-no-runtime-no-logging-no-http
kind: assertion
tag: manifest

edge: asserts
from: weaver-coordinator
to: harness-no-runtime-no-logging-no-http
```

**This crate's serving work runs on one thread.** The threads it spawns are
readers: the sink's flow reader (section 4) and one reader for each organ's last
words (section 2.2). The stream writer's thread belongs to `weaver-trace`, per
that Spec's section 5. Everything else this crate does runs on the caller's
thread, and the other threads are why the fork sites of section 2 state their
safety bound rather than assuming a single-threaded process. **The organ forks
run on a thread whose lifetime is the worker's, and the sentence is a
constraint rather than a description.** The gate's parent-death backing fires
on the forking thread's termination rather than the process's, per
`weaver-gate-Spec` section 2 as verified by both seats, so a later threading
change that moved the enter fan-out onto a short-lived thread would kill the
gate spuriously while the interior it guards is healthy. Today the posture
above satisfies the constraint by construction, and this sentence is what a
change to that posture must answer. **Both are review's by election and not by
impossibility.** A test enumerating this process's threads reaches the first and
a test comparing the forking thread against the serving one reaches the second,
so what holds them is that this suite buys neither rather than that no instrument
exists. The second is the constraint `weaver-gate-Spec` section 2 filed against
this document on the working list, stated here as a record rather than left as an
implication of the posture above. **The constraint grounds in apex section 5.5 and
the posture does not.** The parent-death backing is a timing guarantee the gate
relies on and cannot hold from inside its own domain, because which thread forks it
is a fact only the coordinator loop has, so keeping that guarantee true while the
interior runs is the loop's work by that section's division of answerability. Which
reader threads this crate spawns is an interior posture no other organ's ordering reads.

```graph
node: harness-spawns-no-thread
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-spawns-no-thread

node: harness-organ-forks-on-worker-lifetime-thread
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-organ-forks-on-worker-lifetime-thread

edge: grounds
from: harness-organ-forks-on-worker-lifetime-thread
to: axiom-harness-integrates-by-the-loop
```

## 2. The channels, and custody as code

This crate is party to seven socket seams and creates the pair behind five of
them. The two it does not create are the coordination seam, a named socket this
crate binds rather than a pair, and the state seam, whose pair admin creates at
the member's spawn and whose near end arrives here inside the enter directive,
per `weaver-coordinator-state-contract`. Party to and creates are different counts
and the charter's section 4 carries both. The mechanics below are one election
carried and the obligations the contracts land here, each with its contract
named.

### 2.1 The socket type, carried

**The pairs this crate creates are `SOCK_SEQPACKET`, carrying the election of
`weaver-types-Spec` section 4 rather than re-deciding it.** That Spec elects the
type for the organ channels and names this document as a landing site: the
boundary property of `weaver-organ-channel` section 2 comes from the socket
type, and of the five pairs this crate creates the residency and gate pairs are
the two that carry the organ envelope. The decode and classify pairs are not
organ channels, per `weaver-spu-PRD` sections 13.2 and 15.2, and neither is the
loop pair, per `weaver-coordinator-loop-contract` section 0, so what reaches them is
the sentence above rather than that Spec's naming. The election arrives
with its obligation. **The receive buffer is sized to the maximum envelope of
64 kibibytes, and a read that returns with `MSG_TRUNC` set is a channel fault
and never a message.** Verified against a live kernel rather than reasoned:
a short read on `SOCK_SEQPACKET` returns the truncated prefix with the flag set
and the remainder discarded, so an unchecked flag turns a long directive into a
silently shortened one, which is the failure the boundary property was elected
to prevent. The same bound governs this crate's sends: no envelope this crate
writes may exceed it, asserted at the write site, because a bound only the
receiver holds is a bound the sender discovers in production. **The election and
its bound are `weaver-types-Spec`'s records and the truncation test is this
crate's,** that Spec owing the test to the pair-creating crates and section 8
naming it, so what lands here is the obligation rather than the decision. **The
obligation grounds where the election does,** in apex section 5.1. Remove the rule
that a seam crossing a process line is a socket and this channel is not a bounded
datagram at all, so a flagged short read is nothing to rule on.

```graph
node: harness-truncation-is-a-fault
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-truncation-is-a-fault

edge: grounds
from: harness-truncation-is-a-fault
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**One write is one message and one message is one envelope.** The wire carries
`OrganEnvelope` as one JSON document per write, per `weaver-types-Spec` section
4.3, and the socket type is what keeps the framing out of this crate, per
`weaver-organ-channel` section 2. **This is the property the type was elected
to buy, and it takes a test of its own.** It is the boundary half of the pair
test `weaver-types-Spec` section 5 owes the pair-creating crates, whose
truncation half stands above: a substitution of `SOCK_STREAM` at the
`socketpair` call leaves every truncation test in this crate passing,
`MSG_TRUNC` handling being untouched by it, while the framing every contract
that draws these channels rests on is gone. So the consequence of the election
was tested here from the pass and the election's own reason was not, filed as
issue 35 and closed in one act across both pair-creating crates because the
property and its watch are the same on either side. Section 8 names the test
with its watch, and the election stays that Spec's record. **It grounds in the
same invariant as the truncation rule above,** framing being what the socket seam
buys and what every contract drawing these channels reads as given.

```graph
node: harness-one-write-is-one-read
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-one-write-is-one-read

edge: grounds
from: harness-one-write-is-one-read
to: axiom-floor-is-vocabulary-behavior-is-socket
```

### 2.2 Creation, and the atomic flag

**The coordination name's mode is elected in the creating call.** `bind` sets
none, so the socket would land at `0777 & ~umask` and this door's permissions
would be whatever umask the worker inherited - `0777` on one box and `0775` on
another from one build, on 2026-08-28. The bind happens under a umask denying
every bit outside the owner, so the name lands at `0700`.

**`0700` here where the gate's socket is `0770`**, per `weaver-gate-Spec` section
3. `accept_root` admits `uid() == 0` and no other, so no group reaches this
door and a mode granting one would describe access it does not offer. The
runtime directory's `0750` narrows who may traverse to the name, and this
narrows who may connect to it. The credential check is the lock that decides and this
is the lock that keeps a stranger from arriving at it, which is the two-locks
reasoning `weaver-coordinator-PRD` section 5 applies to the trace descriptor.

**Elected rather than set on the path afterwards**, for the reason the gate
states: a mode set after the bind leaves the name live at the inherited mode
in between, races a path an unprivileged process may swap, and on failure
leaves a file behind. The umask is process-global, so the guard serializes on
it.

```graph
node: harness-coordination-door-states-its-mode
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-coordination-door-states-its-mode
```

**Both ends of every created pair carry close-on-exec from the creating act,
by `SOCK_CLOEXEC` in the `socketpair` call rather than by a later `fcntl`.**
This crate creates five pairs across a serving run, the residency and decode
pairs in one act before the SPU fork, the classify pair before the classify fork,
the gate pair before the gate fork, and the loop pair before the launcher's fork
(section 2.5), and the rule is the same at each. Each further model the declaration names
has a residency and a decode pair of its own, created as the decoder's are (section 3).
It creates
four where the agent declares no classifier, that submodule being optional by
presence per `weaver-spu-PRD` section 15.3, and the rule does not change with
the count.
`weaver-coordinator-spu-contract` section 1 requires the coordinator loop's own end
flagged from the pair's creation. **An unflagged end would cross every later exec**:
this process forks its organs, the gate among them, and the gate forks a shell per tool
call (`weaver-gate-Spec` section 8), so an end of the residency seam left unflagged
would reach the gate's image and from it every shell, handing the tool surface a release
directive. The atomic form is elected because the alternative's safety rests on an
ordering no type enforces: every fork this process makes is an organ's, from the serving
thread, and its other threads (the trace's writer, the last words' readers) fork nothing,
so a separate `fcntl` on the creating thread closes the window today, and only so long as
no fork ever lands between the creation and the flag. The flag set in the creating call
needs no such argument.
Verified: `socketpair` with `SOCK_CLOEXEC` yields both descriptors flagged with
no interval between them. **The atomicity grounds in apex section 5.1's second
authentication case.** A pair with no name is authenticated by possession of the
descriptor and by nothing else, so an end that crosses an exec is a credential
handed to whatever runs next, and the window a later `fcntl` opens is exactly
where it is handed over.

```graph
node: harness-atomic-cloexec-at-creation
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-atomic-cloexec-at-creation

edge: grounds
from: harness-atomic-cloexec-at-creation
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**The child's ends cross the final exec by `dup2` from descriptor 3 upward
and an unconditional clear of the flag on each, because the duplicate law has
a corner.**
Close-on-exec would otherwise close the child's own end at the exec that
starts the organ binary. A duplicate made by `dup2` is born with the flag
clear, but only when the two descriptors differ: `dup2` onto the same number
is a no-op that returns the descriptor with its flag untouched, so a child
whose end already sat at descriptor 3 would keep the flag, lose the end at
`execve`, and start the organ with no channel, silently, on whatever layout
the deployment happens to produce. Both halves are verified rather than
recalled, the clear-on-copy law for differing descriptors and the
equal-descriptor no-op that defeats it, each run by both seats. So the child
duplicates each end it is given to a descriptor from 3 upward, the first
after the standard streams, clears the flag on each by `fcntl` whether or not
a duplication moved anything, and execs, so the organ binary finds its ends at
3 and, where it has a second, at 4 from its first instruction. **The order is
the channels' own:** the lifecycle channel every organ holds takes 3, and an
organ's further channel takes the next number, so the gate's single end sits
where the SPU's first does. **The gate is handed one further descriptor after its
end, at 4**: a handle on the agent's `tools/` cgroup (`weaver-admin-Spec` section 6.1,
#111), which the worker opens `O_DIRECTORY` once at the enter, judges once, and never
resolves by path again, the territory's descriptor route (`weaver-admin-Spec` section
9). It crosses the gate's exec as the ends do, its flag cleared by the same placement,
and beneath it the gate opens `tools/`'s files, each shell's child moving itself into
`tools/` through it before its exec (`weaver-gate-Spec` section 8). **Where the enter
carries shell-con's grant, a second handle follows at 5**: shell-con's cgroup,
`shell-con/` beneath the agent's cgroup, never the run directory's socket folder or the
territory's folder of the same name (`weaver-admin-Spec` section 6.1,
`weaver-gate-shell-con-contract` section 7),
opened and judged the same way, beneath which the gate kills shell-con whole at a loss
(`weaver-gate-Spec` section 8.2), and the worker kills it beside `tools/` when it reads
the gate's death. **A worker that cannot open or judge either stands no gate**: the
gate's arm of the enter refuses
`BoundaryUnverified`, wrapped `OrganRefused` in the aggregate (section 3, the enter),
and the load rolls back. Until the decoder cut of 2026-08-02 an organ held
one end and this paragraph named one number, and the SPU's second channel is
what made the order need stating. This realizes apex section 12's topology,
the numbering being this Spec's own election. **The numbering is owed to
`weaver-spu-Spec` and `weaver-gate-Spec`**, each of which inherits it rather
than re-deciding it, the same owing shape `weaver-types-Spec` section 4 used
to reach this document, and `weaver-spu-Spec` section 2 states the order from
the receiving side. **The placement and the corner's repair take separate
records.** The second walk's test of section 8 forks a child and enumerates its
descriptors, confirming the ends each organ is owed and where they sit, which
reaches the number and the order, and the equal-descriptor corner is not what
that test varies. So the unconditional clear is review's by election and not by
impossibility: a double placing an end at descriptor 3 before the handoff
produces the corner deterministically, which is the shape both seats ran to find
it, and this suite does not buy it. One record for the pair would claim the
walk's test for a half it does not reach, which is the overclaim this corpus
refuses in prose and has no reason to admit in a graph.

```graph
node: harness-organ-ends-from-descriptor-three
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-organ-ends-from-descriptor-three

node: harness-child-flag-clear-unconditional
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-child-flag-clear-unconditional
```

**Between fork and exec the child performs six calls, `prctl`, `getppid`, `_exit` where
the parent is gone, `dup2`, `fcntl`, and `execve`, and nothing else**, but for one
`write` after an `execve` that was refused, below. All of them are async-signal-safe,
and the bound is stated because the worker holds the writer's thread at every fork: a
child of a multithreaded process may safely run only async-signal-safe calls before its
exec, so the enumeration is the safety argument and not a style. An earlier draft
elected two calls and leaned on the duplicate law without its corner, and the review
caught that the tight bound and the silent corner were one defect, so the middle call is
the corner's repair made unconditional. **The bound is review's by election,** a seccomp
filter or a traced exec reaching the call list between fork and exec, and this suite
buying the walks of section 8 instead.

```graph
node: harness-fork-to-exec-bounded-calls
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-fork-to-exec-bounded-calls
```

**Each of the worker's starts names the SELinux domain its child is to run in**, on the
operator's approval of 2026-12-29: the SPU, the classify arm, the gate and the loop's
launcher (`weaver-admin-Spec` section 12.3). The serving thread writes the name before
the fork and clears it after, so the child's calls stay the ones above. A name that the
kernel does not take forks nothing, and the worker's log says why. **Where the exec is
refused, the child writes one finished line to its error stream before it exits**, as its
last word. The worker's log takes every such line. Where the organ's death is recorded,
its account carries the line too. A start refused in a load records the load's refusal.
The classifier's and the loop's put the line on the record as well (sections 2.5 and 6),
in the fault that says why the load was refused. The line names the program, the two
domains and the rules that the start needs. It is built before the fork, and only where
a domain was named.

**The organs die with the worker, so an orphaned SPU never holds the device**, on the
operator's ruling of 2026-10-03 on #50 that the agent leaves systemd, whose cgroup ended
every process of the unit when the unit stopped. The worker owns its organs now: the
child sets `PR_SET_PDEATHSIG` to `SIGKILL` as its first call, so the kernel kills the
SPU, the classify arm or the gate the instant the worker dies, cleanly or not, and then
compares `getppid` with the worker's pid read before the fork, calling `_exit` at once
where they differ, because a worker that died between the fork and the first call would
otherwise leave a child the signal was armed too late to reach. **The kernel clears the
signal at an exec that changes the SELinux domain**, permissive or not, so each of them
arms it again as it enters: the SPU, the classify arm and the loop's launcher to
`SIGKILL`, the gate to `SIGTERM`, per `weaver-gate-Spec`. The first three then ask
whether the worker's end of their channel is closed, and end where it is. The kernel
closes a dying process's descriptors before it signals the children, so a worker that
died before the arming is seen there. The gate waits on its channel at all times and
reads the same end there. **The signal follows the thread that forked, not the
process**, so the worker forks its organs from its main thread, which lives for the
process, and never from a thread that may end while the worker serves. **The worker
exits after it answers left**, the run being its only purpose, so the run lock admin's
`unload` waits on is released by its exit together with the member's, per
`weaver-admin-Spec` section 3. **One descriptor crosses the start step's exec into the
worker and is the worker's to keep**, at the fixed number of `weaver-admin-Spec`
sections 3 and 6: the run lock's open file description at descriptor 9, which it holds
for its life and never passes on, a description lock being released only when the last
descriptor of that description closes. The trace relay's lifetime pipe at descriptor 8
retired with the relay on the operator's approval of 2026-12-17. **The worker marks it
close-on-exec as its first act, before it starts any thread or forks anything**, so no
organ inherits a writable descriptor to root's lock file, and no window exists in which
one could. The organs never hold the run lock, being bound to the worker by their death
signal instead. **The tool executions are bound by the agent's cgroup, not by a death
signal** (#111): the worker starts in the agent's `run/` cgroup and every organ inherits
it, and the gate runs each shell in the `tools/` beside it. **`weaver-admin-Spec`
section 6.1 states the mechanism, the containment bound and every path, and this section
carries only this crate's part**: the worker kills `tools/` when it reads the gate's
death and again at its unwind, before it answers `Left`, waiting and ending service as
6.1 says, a `tools/` that will not empty ending service as an organ death the record
cannot hold ends it (section 4, a latched record). Its own cgroup it cannot kill, being
inside it, and admin's run end does. **Where shell-con is granted, the gate's death
reaches `shell-con/` too** (`weaver-admin-Spec` section 6.1): wherever the worker reads
that death, it writes `shell-con/cgroup.kill` beside `tools/`'s, and while serving it
waits for each to empty, a full bound from its own kill, before it closes an open call;
inside a leave it waits on neither. The write is the only kill, with no pinned fallback,
since shell-con's processes are another account's, and a write that fails is a kill not
delivered. **Service ends at that death either way**, shell-con not being needed again
within the load. **The death's account names each cgroup's outcome, `tools/` then
`shell-con/`**, on the operator's approval of 2026-12-21, in its one `containment`
member, the two outcomes joined by `; `, so an account with no shell-con granted reads
as before. A `shell-con/` that does not empty within its bound, or whose kill is not
delivered, is named there and changes nothing else. **The unwind's sweep of a gate that
lowered reaches `tools/` alone**: shell-con is admin's, and the run end ends it with the
agent's cgroup. A gate that died at the lower is a death like the others. **A gate whose
last word is `{"fault":"shell_con_lost"}` ends service** (section 6, the agent's files).
**An empty number is skipped and said**: a worker started by hand, or by a stack from
before the start step, holds nothing at 9 and serves, and it names the absence on its
standard error, as it names a 9 holding something other than a regular file, so a start
step that failed to hand the lock across never serves silently. **The instruments are
perturbation**: an organ stand-in still running after the worker is killed with
`SIGKILL`, watched to fail when the death signal is not set, and the worker binary
started with a stand-in lock's description at 9, its descriptor table read once it
binds, from a user namespace the test owns so the non-dumpable worker's table needs no
root: the lock is held by the worker alone, 9 carries the close-on-exec flag, and the
lock is released at its death. It is watched to fail when the worker closes 9, and the
lock frees, and when the first act is dropped, and the flag is clear. The worker cannot
open root's `0600` file anyway, so the watch is on the descriptor it inherited.

```graph
node: harness-organs-die-with-the-worker
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-organs-die-with-the-worker
```

**The organ's argv carries the construction parameters its composition root is owed, and
its environment is the worker's.** The exec passes the worker's environment as `envp`,
on the operator's ruling of 2026-10-01: an organ starts as the agent is constituted,
never empty. The agent is the service and each organ one of its components, the worker's
environment is the one admin's start step composes for it, never the caller's, since
under sudo a caller's environment is not the agent's, and an organ exec'd with less is a
component the agent was never configured to be. The environment is read and its array
built in the parent before the fork, as the vector below is.

**The environment is the agent's, and argv stays the route for what an organ's
composition root is owed.** A parameter this crate hands an organ is named on the
vector at the call site, where the act that added it is the act that can be read.
A variable reaches an organ because the start step composed it for the agent, so
what the environment carries is the agent's and not a value this crate chose to pass,
with the one exception below.

**A device organ's launch sets its device visibility**, per the device pair amendment
PAIR-1 (`weaver-spu-device-pair-Spec-amendment`). Each SPU's fork, a further model's
included, and the classify
organ's fork set `CUDA_DEVICE_ORDER` to `PCI_BUS_ID` and `CUDA_VISIBLE_DEVICES` to their
binding's ordinals in binding order, comma-separated, replacing any inherited value. The
worker reads only the ordinals, which it already holds in the load payload's SPU
instruction, and interprets nothing else in the binding. The gate's fork sets nothing.

**The classifier's vector names its model, its device, the declaration's `max-tokens`
where it stands as `--max-tokens`, and the headroom the SPU gets**, so that one headroom
judges both on a card (`weaver-spu-Spec` section 11).

**What travels here is a host's fact and not an agent's.** A number two agents
sharing this host cannot sensibly disagree about belongs on this vector, the
room to leave spare on a device being the standing case. A number that is a
property of the agent, its model's context ceiling or what one of its turns may
spend, reaches its organ in the declaration instead, per `weaver-spu-Spec`
section 8, because the declaration is per agent and this vector is per worker.
The distinction is worth stating because both routes end at the same composition
root and a parameter on the wrong one is not visibly wrong from inside it.

**The bound above is untouched by this and the reason is where the work happens.** Every
argument and every pair of the environment is a `CString` built in the parent before the
fork, the way the program name already is, so the vectors the child hands `execve` are
finished before the child exists. The child performs the same six calls. A parameter
that could only be assembled after the fork would not be expressible here, which is a
constraint on what may travel this way rather than a cost.

**Descriptor 2 is the worker's pipe, and the dying organ's last word
reaches the record through it.** The parent opens a pipe before the fork
and the child places the write end at descriptor 2 - one more `dup2`, the
call kind the six-call bound already enumerates, so the bound holds as
stated. The worker's end is a reader thread that tees every line to the
worker's own stderr, so the journal loses nothing it carries today, and
retains the last line that parses as JSON - the SPU already dies printing
a typed reason (`decode_fault_line`, per the fault ruling of 2026-08-26
that made every mid-run fault a death), and before this clause the record
held only that a death was observed while the reason died with the journal.
The observed death's account carries the retained line as `last_word`,
and the member is absent where no line parsed - an organ that never spoke
and one that spoke only garble both leave it absent, because the account
carries typed words and the journal carries everything, so the two facts
stay distinguishable where the tee put them rather than in the member.
The race at the very tail is narrowed and named: the author's read
settles on the reader's end-of-stream, bounded so an arm that never died
cannot hold the death hostage, and a read that hits the bound may miss
the final line, which costs the member and never the death.
**A line is held to 16 KiB** (`LAST_WORD_LINE_BOUND`), newline included,
for every organ's last word: one reader serves them all, every organ's
typed line is far shorter, and since 2026-11-26 the loop runner, behind
its walls, writes on it a reason the wire file chose. Past the bound the
reader tees the first 16 KiB, ends them with a newline, drops the rest of
the line without holding it, and keeps no word of it, the word staying the
last line that was whole. The reader reads bytes, so a line that is not
UTF-8 is teed and read past and never ends the reader.

**The account says how the part ended, as far as that is known.** A part that the kernel
or a person kills has no last word, so its death read the same as any other. Three
members say more, each absent where it is not known. **Each is what was read, and none
concludes a cause** (the operator's word of 2026-12-31):

- `signal`, the signal that ended the process, by its name (`SIGKILL`, `SIGSEGV`).
- `exit_status`, the number of a process that ended by itself.
- `memory`, beside a `SIGKILL` alone and only where the kernel's count of kills for lack
  of memory rose since the load: where the count stands, its number at the load and now,
  and the command that shows an operator the kernel's own line. For example: `oom_kill
  in memory.events of this agent: 0 at the load, 1 now. The kernel's line: journalctl -k
  --grep 'Killed process 4242 '`. The kernel's line has the process's number. The
  worker's account does not read that log.

| Part | Where it is said |
| --- | --- |
| The SPU, the gate | In the account of each death, at rest, in a turn, in a leave and in a release. Where service ends on a fault, under `ended`, by the organ's name |
| The classifier | In the fault of one that did not stand at a load, and of a leg lost while serving |
| The loop | At the end of the reason that `loop_broken` gives, which is one line |
| The state member | `memory` alone, in `state_lost`, and only where its end is closed. Admin stood it, so it is no child of the worker and its end is not read |

**The agent's own count is read where it stands**: `oom_kill` in `memory.events` of the
agent's cgroup, which counts every process of the agent and no other's. Its tools and
its loop are among them, and the count names no process, which is why the command stands
beside it. Where that file does not read, the memory controller being off there, the
count is the machine's, in `/proc/vmstat`, and the member says so. The worker reads
the count once as it begins, which is the load, and again at a death.

**The look takes nothing, and comes before any kill of the worker's own.** The status is
read with `waitid` and `WNOWAIT`, so the process is reaped where it always was. An organ
that the worker kills at a bound, or in a leave, forced or not, is asked before that
kill and not after it. So such a kill is never read as a lack of memory. A process whose
end closed and that is not gone within one second says nothing.

Instruments: `src/ending/tests.rs`, `src/lifecycle/ending_tests.rs` and
`a_break_says_how_the_loop_ended`. Perturbations: ask after the worker's kill; say the
memory with no rise, or beside another signal; read the machine's count first; reap in
the look.

**The write end travels clear of descriptor 2, and the parent is where it
is made to.** The placement is a `dup2` onto 2, and a `dup2` whose two
numbers are equal is defined as a no-op returning the number, so a write
end that already sits at 2 is never copied, keeps the close-on-exec flag
the pipe carries, and is closed by the exec: the organ loses the stream
its last word travels on, and the journal loses what it kept before this
clause. The corner is the pipe call's numbering rather than a race,
because the lowest free numbers are what it answers and a parent that has
closed its own stderr leaves 2 free. **The repair is the parent moving the
end and not the child clearing the flag**, for two reasons pointing the
same way: the child's six-call bound is left as it stands, and the same
corner would put the parent's own stderr on this pipe, where the tee
writes its own input back. This is the equal-descriptor corner the
placement above meets at descriptor 3, answered differently because the
two placements differ in who can move an end before the fork.

```graph
node: harness-death-carries-the-last-word
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-death-carries-the-last-word
```

**What may travel it is bounded by who can read a process's arguments.**
`/proc/<pid>/cmdline` carries mode 444 and any local reader sees it unless
`/proc` is mounted with `hidepid`, which is the deployment's option and not this
crate's. **The bound is drawn at the weaker guarantee on purpose**, because a
Spec that assumed the restriction would rest a boundary on a mount it does not
set, and a deployment without that option would then expose what the boundary
promised to hold. So a figure a deployment supplies may travel here and a
credential may not. Where an organ needs something secret the descriptor it
already holds is the route, per section 5.1's possession-as-authentication, and
this vector is not.

```graph
node: harness-organ-argv-carries-construction-parameters
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-organ-argv-carries-construction-parameters
```

### 2.3 The receive site, and adoption

**The trace descriptor enters this crate at exactly one call, and that call
asks for the flag itself.** The trace descriptor crosses once, as ancillary data on
the enter directive's own message, per `weaver-admin-coordinator-contract` section
3, so the one `recvmsg` site on the coordination channel carries
`MSG_CMSG_CLOEXEC`. Verified both ways: a descriptor received with the flag
arrives close-on-exec, and one received without it arrives clear, which is the
window `weaver-organ-channel` section 2 describes and the reason the obligation
is the receiver's. The site takes no flag argument and returns owned handles
the rest of the crate cannot construct another way, which is the pinned shape
`weaver-admin-coordinator-contract` section 5 names. This is the claim
`weaver-trace-Spec` section 10 owes this document, its test standing as the
first walk of section 8 and the owing discharged there. **It grounds in apex
section 5.2 rather than in the socket invariant.** The sink is a capability and
not a channel end, so possession authenticates nothing about it. A tool
subprocess holding it writes the record without being the coordinator loop, which is
the sole-authorship half of 5.2 defeated by a descriptor, and a second writer
does not merely add events, it adds events belonging to no turn the coordinator loop
can attribute them to. The state channel's end crosses the same receive since
the operator's ruling of 2026-08-26 and is the other kind of thing, a
possession-authenticated end whose capture would seat a second peer on the
member's seam, so the flag this walk asks for defends both facts at the one
site, each grounded in its own clause.

```graph
node: harness-trace-fd-cloexec-at-receive
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-trace-fd-cloexec-at-receive

edge: grounds
from: harness-trace-fd-cloexec-at-receive
to: axiom-join-key-travels-with-the-work
```

**The walk reads the kernel's lengths at glibc's width and names no other**, as of
2026-09-07. The control buffer's length on the message header and the length on each
control header are `size_t` on glibc Linux, which is where this crate runs, and
`socklen_t` on musl and most other libcs. The operator ruled on issue #481 that musl
is out of scope, so the site reads both lengths as the `usize` they are and carries
no width cast, and the gate of enforcement device five, which names a same-type cast
on this target, holds the line as written. A port to a libc where the field is
narrower is a change to this clause first, naming the width, and to the line second.

**The coordination socket is this crate's to create, and binding it is the
worker's first act.** Per the inversion ruling of 2026-08-05 and
`weaver-admin-coordinator-contract` section 2, any socket connecting to the coordinator
loop is an internal connection: the composition root creates a `SOCK_SEQPACKET`
socket with close-on-exec in the creating call, binds it to the per-agent name
inside the agent's runtime directory, and listens, before any directive can
arrive. It runs before the serving loop because an admin invocation dials
immediately after starting the worker and a name not yet bound is the race the
ordering exists to prevent, admin's bounded retry covering what remains.
`Harness::adopt` became `Coordinator::listen`, taking the bound listener rather
than a handed end, and the earlier declared-open route retires with the party
that placed it.

**The bind never unlinks an occupied name, and admin's start step is why it does not
have to.** A Unix
socket's pathname outlives the process that bound it, so a bind against a name a dead
worker left would fail. The directory this socket lives in now outlives the worker, the
init system that removed it having left the agent on 2026-10-03 (#50), so admin's start
step clears a name a dead worker left before it starts the next, which is safe because
it does so holding its invocation lock and the run lock it took, so no worker runs and
no other invocation can start one, per `weaver-admin-Spec` section 3. The worker
therefore meets no inherited name and has nothing to clear. **A bind that finds its name
occupied is a fault and never a thing to remove**, because the only ways a name is
occupied are that a live worker holds it, in which case unlinking would strand the
running agent, or that the start step did not clear it, in which case the program's
assumption is wrong and it should say so rather than repair. The instrument is review,
no test in this crate being able to produce a manager that misbehaves. **The seal is
another act and unlinks only the worker's own name** (`weaver-admin-Spec` section 3, the
seal; section 6 item 6): once the leave's outcome is fixed this crate unlinks the name it
bound itself, while the run lock is still held, so no other worker can hold that name
and nothing it unlinks belongs to another run; the rule above, about a name found
occupied before the bind, stands as written. After a seal the next start step finds no
name to clear, which it meets as it meets a clean directory.

```graph
node: harness-bind-never-unlinks
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-bind-never-unlinks

edge: grounds
from: harness-bind-never-unlinks
to: axiom-floor-is-vocabulary-behavior-is-socket
```

```graph
node: harness-binds-coordination-socket-first
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-binds-coordination-socket-first

edge: grounds
from: harness-binds-coordination-socket-first
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**Every accept reads the peer credential and refuses what is not root, before
any byte.** `accept4` carries close-on-exec in the accepting call, `SO_PEERCRED`
yields the dialing peer's uid, and a uid other than root closes the connection
unanswered. This is the check that makes the inversion worth its churn: the
socket is reachable from inside the sandbox by construction, so an elected tool
at the agent uid can dial it, and what refuses that tool is that it is not root.
The earlier design expected the agent's own uid at this check, which every tool
of the agent's satisfies, and leaned on a listener closed after one accept to do
the refusing. **The listener is not closed after one accept**, because admin is
per-invocation and every later verb dials again, so the closure is retired and
the check carries the property alone. One connection is served at a time, which
is what holds the contract's one-exchange-in-flight rule now that no fleet map
does.

```graph
node: harness-coordination-accept-refuses-non-root
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-coordination-accept-refuses-non-root

edge: grounds
from: harness-coordination-accept-refuses-non-root
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**An accept that fails ends the run only where the listener itself failed.**

| `accept4` answers | What follows |
| --- | --- |
| `EINTR` | It is called again |
| `ECONNABORTED`: one caller went away before it was taken | The next caller is taken, where one waits. With none the loop goes back to its wait |
| `EMFILE`, `ENFILE`, `ENOBUFS`, `ENOMEM`: the process or the machine is short for the moment | The listener is left alone for 100 milliseconds, then it is tried again, for as long as the shortage lasts |
| Any other error | The listener failed: service ends, and the run's `fault` is `listener_lost` |

**A shortage holds up nothing but the caller.** The caller stays in the backlog, so the
socket stays readable, and a wait on it would come back at once. For those 100
milliseconds every wait polls a timer in the socket's place, so no wait spins, and the
turn, the gate and the decode channel are served meanwhile. The timer is made at the
bind, since a process with no descriptor left could not make one. The first try that
meets a shortage writes one line, `accept_short` with the error's name, to the worker's
log, and the next is written only after a caller was taken. A leave's sweep of the
backlog waits for no pause: a dial it does not take meets the end of the run, as one
that comes after the sweep does.

Instruments: `src/lifecycle/accept_tests.rs`, each error planted beneath the accept.
Perturbations: read a shortage as the listener's end; let the waits poll the socket
through the pause; accept with nobody there; pass over an error of the listener.

**The worker's hygiene is performed as sets and not checks, and it survives the
inversion unchanged in substance.** The composition root clears the process's
dumpable flag, the attach defense `weaver-admin-coordinator-contract` section 2
states, and every descriptor this crate creates or accepts carries close-on-exec
from its creating call. Both are sets because a check that finds the flag wrong
and reports leaves the descriptor inheritable and the process attachable, which
is the set-not-check rule stated at the contract and applied here. What the
inversion removed is the set-again-after-the-last-exec ordering: the listener and
every accepted connection are created after the worker's last exec, so no handed
end exists whose flag an exec could have cleared. **The dumpable flag grounds in
apex section 5.1 and it is the less obvious of the two.** That invariant rests
possession-as-authentication on the claim that no third party can reach a socket
with no address, and `/proc/[pid]/fd` is an address for exactly such a socket, so
clearing the flag is what closes the one route the invariant's own argument
assumes shut, and it reaches the organ pairs whether or not the coordination
channel has a name.

```graph
node: harness-dumpable-flag-cleared
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-dumpable-flag-cleared

edge: grounds
from: harness-dumpable-flag-cleared
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**No path is taken anywhere in this crate.** There is no call that resolves, opens, or
stores a filesystem path to the trace, per `weaver-coordinator-PRD` section 5, and the organ
binaries of section 3 are the one exception, supplied by the composition root as a
construction parameter the way `weaver-trace-Spec` section 6 takes its queue depth: a
deployment fact the operator places in the agent's own admin configuration, per
`weaver-admin-Spec` section 9, never an election in the declaration and never a
discovery. **The three named shapes are pinned by the compile-fail doctests of section
8, and the general prohibition stays review's,** three doctests reaching the shapes they
name and not the open set of every way a path becomes a call argument. The pinning and
the prohibition are two records for that reason, per section 8, and neither claims the
other's instrument.

```graph
node: harness-no-path-taken
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-no-path-taken
```

### 2.4 The OS surface, elected

**The OS crate is `nix`, and the ground is that descriptor custody is this
crate's central obligation.** The mechanics above are `socketpair`, `recvmsg`
with control messages, `fcntl`, `fork`, `dup2`, `execve`, the dumpable
`prctl`, and `poll` as of the streaming ruling of 2026-08-11, and `nix`
covers that surface over the standard library's owned
descriptor types, so a descriptor's ownership is a compile property and a leak
is a type error rather than an integer left behind. Raw `libc` is the old
tree's answer and puts unsafe integer descriptors at the exact seam whose
custody discipline this crate exists to hold. `rustix` holds the same io-safety
posture and declines to offer process forking as a supported surface, and the
fork is not optional here: the topology of apex section 12 has this crate
forking both organ binaries. One crate covering the whole surface beats two
crates covering it between them, on the floor's own thinness doctrine. **The
election is a manifest property and the record is this crate's,**
`weaver-admin-Spec` section 1, `weaver-gate-Spec` section 1, and
`weaver-spu-Spec` section 1 each inheriting these grounds rather than re-arguing
them: the manifest carries one OS crate and no `libc` or `rustix` line of this
crate's own. **The containment of #111 adds** `openat` beneath a directory descriptor,
`fstat`, `fstatfs` (the handle on the `cgroup2` filesystem), and `read` and `write` on
the agent's `tools/` cgroup files, and on shell-con's cgroup's
`cgroup.kill` and `cgroup.events` where shell-con is granted, all `nix`'s
(`weaver-admin-Spec` section 6.1), and **one stated exception to "no raw `libc`"**: the
worker's pinned fallback makes `pidfd_open` and `pidfd_send_signal` as raw system calls
by number (`SYS_pidfd_open`, `SYS_pidfd_send_signal`) through `nix`'s re-exported
`libc`, because `nix` 0.31 exposes no pidfd signalling. It adds no dependency, the
re-export being `nix`'s own, and it is the precedent `weaver-admin`'s escalation already
set for the same two calls (`weaver-admin-Spec` section 1). The pidfd each call opens
is wrapped at once as an owned descriptor, so the custody this election buys holds
beyond those two numbers. The ownership the election buys is the other claim in this
paragraph and it is a type property, so it takes the compiler under section 8's
first sorting rather than the manifest read.

**`poll` joins the surface because the seam streams, and it only waits.** The
serve must hear the operator's stop while a generation streams token by
token, one process against more than one channel, and `poll` is the
primitive that sleeps against a list and wakes on the first readiness. The
reads stay the blocking reads they are, the service stays serial with one
exchange in flight, and the no-runtime election of section 1 stands
untouched: this is the syscall those runtimes wrap, not the runtime that
section refuses. A rotation of timed non-blocking peeks was weighed and
declined, a pause between peeks being latency added to every streamed token
and a walk that lengthens with every organ the body grows.

**`timerfd` joins it for one timer**, the pause after a shortage at the accept (section
2.3): a descriptor that a `poll` can stand on, so no wait takes a bound of its own.

```graph
node: harness-os-surface-nix
kind: assertion
tag: manifest

edge: asserts
from: weaver-coordinator
to: harness-os-surface-nix

node: harness-descriptors-owned-types
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-coordinator
to: harness-descriptors-owned-types
```

### 2.5 The loop's launcher

**What it is.** `weaver-loop-launch` is the second bin target of this crate. The worker
forks it by the organ fork as it stands (section 2.2), with the loop's end at descriptor
3 and the last word's pipe at 2, and it lays the loop runner's walls on itself before it
executes the interpreter. It holds one thread. No process stays resident for it, and the
gate does not change for it.

**The worker starts it, once per load, where the enter carries a loop.** Admin carries the
loop it found standing on the enter (`weaver-types-Spec` section 4), and hands the worker
the launcher's path and the grant file's as `--loop-launcher` and `--loop-grant`
(`weaver-admin-Spec` section 6), held as `OrganBinaries::loop_launch`.

- **Refused before the load:** each of the following refuses `ConfigInvalid` naming
  `loop` before the sink is taken:
  - an enter naming a wire file to a worker handed no launcher;
  - an enter naming one under a diagnostic binding, which starts no runner;
  - a serving enter naming none, since every serving run composes with a laid loop
    (section 1).

  A diagnostic binding names none and starts none.
- **The composer.** The load names the loop the run composes with (`weaver-trace-Spec`
  section 3): the binary with the wire file's path and the digest admin read. A
  diagnostic run composes no loop and authors no load: its record opens with
  `replay.opened` (`weaver-diagnostic-Spec` section 4). The load is authored before the loop starts, so the digest
  is the election's, and the relay refuses a `hello` naming another. The load's `stack`
  map names the organ binaries admin started and not the launcher or the runner's files.
  Their record is the install tuple's: `member.weaver-loop-launch` and the three `loop.`
  lines, the runner, the board and the grant as laid
  (`deploy/install-tuple.sh`; on a box installed from a carry set, the build
  half carries the two files' lines and `deploy/carry_set.py` writes
  `loop.grant` from the grant the install computed).
- **The start comes last.** Once the gate stands, the worker makes the loop's pair with
  `SOCK_CLOEXEC`, forks the launcher by the organ fork with the far end at 3 and the last
  word's pipe at 2, drops its copies of the far end and the pipe's write end in the same
  step, and makes the relay, which reads the `hello` under its own 10 s. The run then
  holds the loop arm: the runner's pid, the relay, and the last word.
- **The failed start.** A launcher that refuses, a runner that does not start, and a
  `hello` that is wrong or absent each kill the child (`SIGKILL`) and reap it at once,
  close the near end, and refuse the load after it, `ConfigInvalid` naming `loop`. A
  grant file's path that is not UTF-8 refuses the same before any fork. Where the pair,
  the pipe or the fork itself fails, the load is refused `BindFailed`. The rollback
  lowers the gate and the SPU. Until it does, the gate stands, and a dialer's request
  that reaches the worker is refused, never turned: a run whose
  enter was refused after the load serves no dialer. The worker's standard error carries
  one line, `{"organ": "coordinator", "loop": "refused", ...}` for `ConfigInvalid` and
  `"loop": "not-started"` for `BindFailed`, with the reason, the launcher's and the
  grant file's paths, and, where one was said, the launcher's or the runner's last line,
  so a launcher or a grant that does not stand is named. **The record carries the same
  reason and last line** in a turnless `fault` of the case `loop_not_started`, before the
  rollback, so that a reader of the record alone can say why the load was refused
  (#995, found by WeaverWeb). `a_loop_that_does_not_start_at_a_load_says_why_on_the_record`
  holds it, a loop that stands writing none. Two tests read the line
  (`a_refused_starts_line_is_written_best_effort` for `ConfigInvalid`,
  `a_failed_forks_line_is_written_best_effort` for `BindFailed`, through a failed pair).
  Where the writer takes it, they pin its `organ` and its `loop`, and for the pair its
  reason. Where the writer fails, they pin the same refusal.
- **The turn.** A serving run holds the loop arm from its start and answers each turn
  by the relay's pass, through the same seat. A serving enter with no loop was refused
  above, so no serving run turns without one.
- **The stop.** Every leave takes the arm after the gate is lowered and before the save
  point: the graceful one after its drain, the forced, the rollback and the unwind with
  none. The relay shuts its end down both ways (`LoopRelay::shut_down`), the end closes,
  the runner reads its end of file and exits, and the worker reaps it. **It has 2
  seconds to go** (`LOOP_EXIT_BOUND_MS`, on the ruling of 2026-12-30 on #170), and never
  past the leave's shared deadline. Past that it is killed, a turnless `fault` of the
  case `loop_broken` says so where the writer's queue has room, `worker.log` says it
  always, and the save point follows. A leave tried again from S9 finds no arm. The stop
  leans on no signal before the bound.
- **The last word.** The runner's standard error is the last word's pipe. Every line
  reaches the worker's standard error, `worker.log`, the runner's end-of-file line naming
  its passes among them, and the stop waits for the pipe's end of file, within the last
  word's bound, before it returns. The worker holds a line to 16 KiB (section 2.2, the
  last word), and the runner cuts a reason at 1024 characters
  (`weaver-coordinator-loop-contract` section 7), so a wire file's exception text decides
  neither what the worker holds nor what its log takes.
- **The worker's death.** The launcher reads its two arguments, and then arms
  `PR_SET_PDEATHSIG` to `SIGKILL` before anything else. Directly before it confines
  itself and becomes the interpreter, it asks whether the worker still stands. It runs in the loop's own SELinux domain from its start, so its exec
  of the interpreter changes no domain and keeps the signal, and the runner dies with the
  worker.

**From the loop seam's version 7, one launcher per laid loop**
(`weaver-coordinator-loop-contract` section 2.5, `state-management-spec-15` VB-LOOP). The
enter carries every laid loop admin found, each by name with its wire file, digest and
`max_decodes`, at most `LOOPS_LAID` (8), and every name a route names must be among
them, else the load refuses `ConfigInvalid` naming `loop` and the route. The start
above runs once per loop, in name order, after the gate stands, each with its own pair,
last word, relay and `hello`. A failed start of any one refuses the load and kills and
reaps every runner started before it. The load names every loop in its `loops` member,
and its composer stays one object (`weaver-trace-Spec` section 3). Each runner counts
its own passes. **One pass is open in the agent at any time**: a turn's loop is
its route's, read from the frame's `dialer` and `dialer_groups` by the first `routes`
row that matches, and the coordinator loop opens that loop's pass only once the turn
before it has closed, in whatever loop. The stop takes every arm, in name order, under
the one shared deadline. **Before version 7 the enter already carries `loops`**, from
the operator contract's version 10 (`weaver-types-Spec` section 4): the coordinator loop
writes them on the `load` event and launches one runner alone, the loop `wires` names,
as above.

**Each channel's current conversation is the coordinator loop's to hold while a serving
run stands**, on the operator's rulings of 2026-12-16 at 18:42 and 18:43 UTC. A channel
is a route, named by its `position`. The enter names each channel's conversation as
admin keeps it, and the coordinator loop authors one `conversation.set` for each,
directly after the `admin.act` records, then holds them. Admin's `set-conversation`
changes one while the run stands, by the exchange of that name, and the coordinator loop
authors `conversation.set` before it answers (`weaver-admin-coordinator-contract`
section 3). When a turn opens, the coordinator loop reads its route's conversation and
writes it on the `turn.started` as `conversation`, `null` where the channel has none and
on Loop 0's own turn (`weaver-trace-Spec` section 3). A change taken while a turn is in
flight holds from that channel's next `turn.started`. No loop sets it. **A request's
line may name its own conversation, and that name is written in its place** for that
turn, on the operator's approval of 2026-12-29 (`weaver-gate-world-contract` section 2).
It changes no channel's setting. The line's `person` is written beside it as it came.
Neither is handed to the loop, so naming a conversation does not yet keep two of them
apart in what the model reads: that is the loop's work and another act's.

**Until the loop's code act D4b, the coordinator loop's side of the held turn's and the
conversation's exchanges is a stub** (`state-management-spec-15`'s code plan): the
version 9 act lands admin's lines, the service's asks and the enter's
`conversations`, and no child of it changes the serving turn. Meanwhile the coordinator
loop answers every `HeldTurn` `NotHeld`, naming the asked run and turn, since no ask
holds a turn yet, and every `SetConversation` `OutOfOrder`, authoring nothing for
either. It takes the enter's `conversations` and reads none, authors no
`conversation.set`, and a `turn.started` names no conversation. So `release-turn` and
`refuse-turn` answer `NotHeld`, and `set-conversation` answers `next_load`, its setting
kept for the first load D4b serves (`weaver-admin-coordinator-contract` section 3).

| State (one runner) | Entered when | Leaves to | What holds |
| --- | --- | --- | --- |
| Starting | its launcher forks, after the gate stands | Idle, at a right `hello`; Failed otherwise | no pass is sent to it |
| Idle | its `hello` judged, or its pass closed | Passing, when a turn whose route names it opens and no runner is Passing; Broken, where the coordinator loop meets its pair's or its last word's end of file | it is sent nothing |
| Passing | the coordinator loop sends `pass` with `carried` | Idle, at `end` or `refuse`, or a halt, and the turn's close; Broken, at a break or the runner's death | the pass's asks are answered one at a time; a held ask waits outside the pass's 10 seconds |
| Broken | a break, an expired bound or a death, met as above | the turn in flight, if it was this runner's, closes after a `fault` of the case `loop_broken`; the runner is killed and reaped and a fresh copy is Starting, except under a held leave, whose wind-down runs without the loop (`weaver-coordinator-loop-contract` section 3.3, invariant 10) | no further pass is sent to it |
| Failed | a start that fails | at the load, the load refuses and every runner started is killed and reaped; in a standing run, Starting again at the next message; in both, after a `fault` of the case `loop_not_started` | no turn is served by it |
| Stopped | the leave takes the arm | none | the runner has read its end of file or been killed at the deadline |

Invariants: at most one runner is Passing, which is the guard on Idle to Passing; a
turn runs the loop of its dialer's first matching route and no other; a runner whose
`hello` names another digest never reaches Idle; a Broken runner is replaced alone, the
other runners standing Idle, on the operator's approval of 2026-12-28; every runner is
reaped before the leave answers.

**A leave meets a Passing runner as a pass meets it today** (section 6, the loop's
pass): a graceful leave is held and halts nothing, so the pass finishes what it can
and closes, the runner returning to Idle; a forced leave, or a stop, halts the pass,
which closes with its halt. Only then does the leave take the arms, every runner's in
name order under the one shared deadline. A runner that dies while Idle is met when
the coordinator loop reads its last word's end of file, which it reads throughout the
run (the last word, above), or at the latest when a pass is sent to it.

**The turn under version 7** is the loop's composition of the asks of
`weaver-coordinator-loop-contract` section 2.5, and this crate answers each as that section
and `state-management-spec-15` state. It counts the loop's `translate` asks beside its
`decode` asks against that loop's `max_decodes`. It runs the matches and actions of a `lookup`
from the tables it read at load (section 6.1), within the per-turn budget. It holds a
turn a `tripwire` or `hold` ask holds until the held turn's exchange answers, `hold_ms`
passes, or a stop, an unload or a fault ends it (`weaver-admin-coordinator-contract`
section 3). It runs the supervisory pass once, when the loop ends the pass, before the
gate releases the reply, and withholds the reply where a `stop` fired. It carries the
answers `end` names in `carry`, and every supervisory answer, into the next pass's
`carried`, in memory, and records `answer_dropped` for each one an unload drops.

**Its arguments** are two absolute paths: the grant file, and the wire file. The runner is
`runner.py` in the grant file's folder, `<prefix>/lib/weaver-loop/`, and the loop folder
granted is the wire file's, `/etc/weaver/<agent>/loop/`.

**Its steps, in order.** Any step that fails ends it before its exec, with exit 1 and one
JSON line on standard error, `{"loop": "launch", "reason": "<why>"}`, which the last word
keeps. No runner starts with a wall missing. **Before the first step it arms its
parent-death signal**, and after the fourth it asks whether the worker still stands
(section 2.2). A launch whose worker is gone refuses.

1. **Descriptor 3 is judged a socket**, the loop's end. A launch without it refuses.
2. **The null device is opened and placed at 0 and 1**, before Landlock, so the grant does
   not name it and the runner holds no log of the worker's open.
3. **The grant file is read and judged** (below). Every granted path is opened `O_PATH`
   without following a link at its last component and judged by `fstat` on that
   descriptor, as the gate's shell grant is (`weaver-gate-Spec` section 8.1). The
   interpreter's sha256 is read from the same file, its device and inode compared with
   the judged descriptor's, and compared with the grant's. A path that fails, or a digest
   that differs, refuses naming the path.
4. **Every descriptor above 3 is marked close-on-exec**, so exactly 0 to 3 cross the exec.
5. **The walls, in the shell's order:** no-new-privs, the limits, the filter, Landlock.
6. **The interpreter is executed** with exactly one variable, `LANG=C.UTF-8`:

   ```text
   <interpreter> -I -B -S -X pycache_prefix=<pycache folder> <runner.py> <wire file>
   ```

**The grant file.** The stack's install computes it on the machine that runs the loop
(`deploy/loop-grant.sh`, sourced by `bootstrap-stack.sh` and `update-stack.sh`, which
lay it with the runner and the board and compute it again at every run, and by
`install-carry.sh`, which computes it on the run box, since a carry set holds the
runner's files and never the grant), from the
resolved interpreter, its loader and the libraries the loader resolves for it,
every link resolved to its file, and the interpreter's standard library. The loader is
the line `ldd` starts with a path, with or without an arrow to its file, and the vdso,
with no path, is passed over. An interpreter older than Python 3.12, or a library the
loader does not find, refuses the install. `LoopGrantTests` in `deploy/test_plans.py`
reads each through doubles. The enter carries none of it, and admin does not read it. It is ASCII, one fact per line, each line
ended by a newline:

```text
weaver-loop-grant 1
interpreter <sha256, 64 lowercase hex> <path>
execute <path>
read <path>
beneath <path>
pycache <path>
```

- The first line is the version. `interpreter` and `pycache` stand once each.
- `execute` names a file executed and read beside the interpreter (its loader), `read` a
  file read (a library), and `beneath` a folder read and listed beneath (the standard
  library).
- Each path is absolute and is the rest of its line. No path stands twice.
- Any other line refuses the file, naming the line.

**What the launcher judges as root's.** The grant file is root's regular file, not a
link, written by no group and no other, and at most 64 KiB. The runner's folder is
root's directory, written by no group and no other, listed through its judged
descriptor, and every file in it, `runner.py` (which must stand) and the board among
them, is root's regular file written by no group and no other. The pycache folder is
root's directory, written by no group and no other, and empty. The interpreter and each
`execute` file are written by no group and no other, and are not the running uid's
unless that uid is root: the digest pins the interpreter's bytes when it is judged, and
this keeps the agent's uid from rewriting the same file before the exec. Each `read`
file and each `beneath` folder takes the same judgment, the files under a `beneath`
folder not walked: what is judged is the folder itself, so the agent's uid can neither
add nor rename an entry in it. So the agent's uid cannot widen its own walls. The loop folder's owner and mode are admin's checks, and
the launcher takes it as a directory that is not a link.

**The walls.**

| Wall | What it holds |
| --- | --- |
| No-new-privs | set again, as the gate's shell sets it, since the filter needs it |
| Limits | soft and hard alike: address space 512 MiB, 64 descriptors, 64 MiB of file size, no core. The shell's values. A hard limit below one refuses |
| Filter | x86-64 alone, no x32 call, then `io_uring_setup`, `socket`, `socketpair`, `clone`, `fork`, `vfork` and `clone3`, each refused with `EACCES`. So the loop makes no socket, no process and no thread |
| Landlock | ABI 6 at the floor. Every filesystem right through ABI 5 handled, with `RESOLVE_UNIX` where offered, TCP bind and connect handled, signal and abstract-socket scoping. Granted: execute and read on the interpreter and each `execute` file, read on each `read` file, read and list beneath each `beneath` folder, the runner's folder and the loop folder. No write, no `/dev` file, no TCP port |

**A file replaced after its rule is refused.** A rule grants an inode, so an interpreter
replaced between the judgment and the exec is a file the domain does not grant, and its
exec fails, refused.

**The plumbing is a copy.** The Landlock and seccomp structures, the ABI query and its
floor, and the path rules are copied from `weaver-gate`'s confinement module, and the
ruleset, the limits and the filter are written for the loop. The bin target takes no edge
to the gate, and this crate links no organ. The three Landlock calls, the filter's
`prctl`, `setrlimit`, `close_range`, and the `fstat` and `dup2` on standard descriptor
numbers go through `nix`'s re-exported `libc`, a second stated exception to "no raw
`libc`" (section 2.4), confined to this bin target. It adds no dependency. Making the
gate's copy and this one one module waits on the layout of the repository.

**Enforced by:**

- `src/bin/weaver-loop-launch/confine/tests.rs`: the filter's own instructions, run over
  each call, refuse the seven named calls with `EACCES`, another architecture and every
  x32 call, and allow every other call. The limits are the shell's values, and the ABI
  floor fails closed.
- `src/bin/weaver-loop-launch/grant/tests.rs`: a row per malformed grant file, a row per
  stale or wrong path (a pycache folder that is a link among them), a stale digest, the
  grant file's own judgment, every file of the runner's folder judged as the grant file
  is, the interpreter or an `execute` file the launch's uid, a group or others could
  write, and a `read` file or a `beneath` folder a group or others could write. The runner's folder of another owner prints a SKIP where the suite runs as
  root.
- `tests/loop_launch.rs`, the launcher run on a real interpreter inside a user namespace
  where the suite's files are root's, beside the same probe run with no wall:
  - each wall refuses its probe: a socket, a read outside the grant, a write, a process,
    a thread, an allocation past the limit, a raised limit. The bare probe makes each.
  - the kernel's view of the runner: the limits, `NoNewPrivs` and `Seccomp`.
  - the cleared environment, the null device at 0 and 1, exactly descriptors 0 to 3,
    and no bytecode written.
  - a stale digest, a path gone, a grant file not root's, no end at 3, a relative wire
    file and an absent grant file each end the launch with its one line.
  - `runner.py`, the board and the pycache folder of another owner, each a root-owned
    path bound over it in a mount namespace of the launch's own, end the launch naming
    the owner.
  - the runner dies by `SIGKILL` with the thread that forked it, by the launcher's own
    arming, and a launch whose worker is gone starts no runner.
  - the grant `deploy/loop-grant.sh` computes is the suite's, and a launch under it
    serves.
- `tests/loop_arm.rs`, the loop arm forked by the organ fork through the real launcher
  on the real interpreter, each case in a child process inside a user namespace, where
  the fork and the launcher each arm the parent-death signal:
  - a started loop leaves the worker two new descriptors, serves its pass, the seat's
    answer comes back unchanged, and the stop ends the runner at its end of file, exit 0,
    with a child forked since holding a copy of the near end, its end-of-file line on the
    worker's standard error
  - under the worker's fork the runner holds descriptors 0 to 3 and `LANG=C.UTF-8`
    alone, with a descriptor born without close-on-exec in the worker
  - a `hello` naming another digest, from a runner that never reads its end again, is
    killed and reaped before the start returns
  - a launch the launcher refuses refuses the start, its line the last word
  - the stop returns only once the runner's end line is through the tee, the worker's
    standard error held on a full pipe for 100 ms
  - the runner dies with the worker, through the launcher, a runner that never reads its
    end again, so only the signal ends it.
- `src/lifecycle/tests.rs`: a wire file refused before the load with no launcher and
  under a diagnostic binding, the load's composer for each loop (the compiled one to the
  byte), the start standing the loop or refusing `ConfigInvalid` naming `loop` (a grant
  path not in UTF-8 among them), a run holding the arm answering by its relay and calling
  no entry, and the unwind's leave and a dispatched rollback each stopping the loop and
  reaping it, the runner still standing when the lower reaches the gate. That the stop
  comes before the save point is held by reading alone: neither leave takes one.
- `tests/worker_arguments.rs`: either loop flag alone refused by name, both together
  passing the parse. No test drives the start's
  call at the enter's end: a serving enter reaches it only once the gate stands, which
  needs the agent's `tools/` cgroup.

## 3. The lifecycle interior

The coordinator loop's type, the run state, and the fan-out of loop 0, per
`weaver-admin-coordinator-contract` section 3.

```rust
pub struct Coordinator { /* private */ }

pub struct OrganBinaries {
    pub spu: PathBuf,
    pub gate: PathBuf,
}

impl Coordinator {
    /// The crate's one constructor. Takes the coordination listener this
    /// crate bound and performs the hygiene of section 2.3.
    pub fn listen(coordination: OwnedFd, organs: OrganBinaries)
        -> Result<Self, AdoptionFault>

    /// Accepts connections and serves the directives on each until leave is
    /// answered, or fails on a fault below the exchange layer.
    pub fn serve(self) -> Result<Outcome, ChannelFault>
}
```

**Serving spans connections, and a connection closing is not an ending.** Admin
is per-invocation, so each verb arrives on its own connection and closes it when
the verb answers, and `weaver-admin-coordinator-contract` section 4 states the
consequence: the ordering is the worker's rather than any connection's, because
connections come and go with verbs and the run does not. So `serve` accepts,
serves the directives that arrive, observes the close, and accepts again, with
the channel state of section 3 held across the whole of it. **In the entered
state that wait widens**, per section 6.2: a standing run waits against the
gate and decode channels beside this listener, and the accept here is one arm
of it. Before enter and after leave the accept-and-serve reading above is the
whole of the wait.

**Leave is the one ordinary ending, and it is the only one that answers.** The
earlier form unwound a standing run when the channel closed, which was right
while the channel lived as long as the worker and is wrong now: a routine close
after every verb would tear down the run the next verb expects to find. **The
loss that reading defended against is gone rather than ignored**, because admin
no longer holds a channel whose closure could report its death. A loaded agent
with no admin attached is the ordinary resting state, waiting for work through
the gate, and an operator who never returns leaves an agent running, which is
what a supervisor that exits after each verb means.

**Service also ends on a fault, and the two endings take different halves of the
result.** A listener that fails (section 2.3), an envelope that does not decode, and a
read truncated against the envelope bound each end service through the error half,
unwinding a standing run on the way out. Leave is what ends it through the answer half.
So the outcome type carries the ordinary endings and there is exactly one, which is why
it has one case: a second would be a case nothing constructs, and a value nobody can
produce is the reserved slot apex section 7 forbids in data as firmly as in an
interface.

**Construction fails only when a set fails, and a failed set refuses
construction.** A hygiene call that errors leaves the worker attachable or the
end inheritable, so `listen` returns the fault naming the set rather than
proceeding unset, and a `Coordinator` in hand means the hygiene held. The fault's
shape is a satellite of section 9. **The one constructor is the compile-fail
doctest of section 8 and the refusal is review's by election,** an absence being
what a runtime test structurally cannot demonstrate, and a test failing a hygiene
call on a closed descriptor reaching the refusal that this suite does not buy.

```graph
node: harness-one-constructor
kind: assertion
tag: compile-fail

edge: asserts
from: weaver-coordinator
to: harness-one-constructor

node: harness-failed-set-refuses-construction
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-failed-set-refuses-construction
```

**The service is a serial loop and the channel state is a type.** One directive
at a time arrives, is judged against the channel's state, and is answered or
refused, per the ordering rules of `weaver-admin-coordinator-contract` section 4. A
directive out of order for the state answers `OutOfOrder` and is not queued.
The state's positions are before enter, entered, and left, the last
terminal, and the middle one carries the run and its sub-positions, at rest, turn
in flight and leave pending, per the leave below. **The positions and the refusal
take two records and two instruments,** the split `weaver-gate-Spec` section 6
takes on the same channel state. The positions are a type and take the
compiler, which pins that a directive out of order for the state reaches a
match arm rather than a flag check. What the arm then does is a behaviour and
takes a perturbation, an arm being free to queue or to answer the wrong refusal
while compiling exactly as well, so the pin alone would leave the refusal
claimed and unenforced. The refusal is owed to each organ by
`weaver-types-Spec` section 5, which states it and enforces it nowhere, and
this discharges this crate's side of that owing alone, section 8 naming the
test with its two watches. **Both halves ground in apex section 5.3.** An
ordering guarantee is one of the three things that invariant requires of a
contract, so the coordination channel's order is a stated guarantee rather than
a convention this crate inherited, and a state type holding it is that guarantee
made structural. The pin reaches the completeness half, every out-of-order case
arriving at an arm, and the perturbation reaches what the arm returns, which is
the contract's own named error. Grounding one and not the other would say the
invariant is a reason for the type and not for the behaviour, which is backwards.
**The refusal does not also ground in apex section 5.5, where `weaver-gate-Spec` section
2 and `weaver-spu-Spec` section 9 ground their own out-of-order records, and the
asymmetry is a reading rather than a dropped edge.** That second reason is an organ's: a
directive arrives in an order the organ did not choose, and refusing rather than
queueing returns a cross-domain timing failure to the party that invariant makes
answerable for it. This crate is that party. The same refusal here is one contract's
stated ordering held against the party that breached it, not two domains' orderings
reconciled, and 5.5 says nothing about what happens inside one domain. **The pin is
outside that reading**, its own twin at `weaver-gate-Spec` section 2 carrying the one
edge this crate carries, so there is no asymmetry there to explain.

```graph
node: harness-channel-state-three-positions
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-coordinator
to: harness-channel-state-three-positions

edge: grounds
from: harness-channel-state-three-positions
to: axiom-contract-is-a-complete-interface

node: harness-out-of-order-refused
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-out-of-order-refused

edge: grounds
from: harness-out-of-order-refused
to: axiom-contract-is-a-complete-interface
```

**The run state is the fan-out's progress held as data, which is what makes the
unwind total.**

**The `recorder` field below is the serving shape, and what holds either is settled
while the field still waits on the member existing.** `Recorder` is
`weaver-trace`'s concrete type, per `weaver-trace-Spec` section 5, and a diagnostic
run authors through `weaver-diagnostic` instead, per apex section 6 as ruled
2026-08-24. **A shared trait is refused** by `weaver-diagnostic-Spec` section 5,
which mirrors the serving surface and shares no type with it precisely so neither
crate depends on the other, so what holds either field is an enum over the two
concrete recorders. The struct is shown in its current form, which is the form a
serving binding builds, and **the field's type moves in the act that builds the
member**, there being no second type to name until the crate exists.

```rust
struct Run {
    recorder: Recorder,
    spu: Option<SpuChannels>,
    gate: Option<OrganChannel>,
    turn_in_flight: bool,
}

struct SpuChannels {
    lifecycle: OrganChannel,
    decode: DecodeChannel,
}
```

Each `Option` is an arm of the enter fan-out that has or has not stood up, so a
leave arriving after a refused enter unwinds exactly what stands, stopping the
gate where a gate was raised and releasing the SPU where a model was admitted,
and the compiler's match on the options is what makes a forgotten arm
unrepresentable rather than unlikely. **The SPU's arm is a pair of channels
rather than one, and they are one field because they stand up and fall
together.** The decoder cut of 2026-08-02 gave that organ a second socket, and
the two are created in one act and cross one fork, per
`weaver-coordinator-spu-decode-contract` section 1, so an option over the pair
keeps the arm's all-or-nothing shape where two options would admit a half-stood
arm the unwind would have to reason about. The decode end takes its own type
rather than `OrganChannel`, because `weaver-spu-PRD` section 13.2 rules that
socket not an organ channel and a shared name would carry the envelope's
assumptions onto a seam that does not take them. This is the mechanical form of the rule
that admin's unwind is a reap plus one directive: the directive works because the
coordinator loop knows what stands. **The options
ground in apex section 5.5 and the two SPU-shaped records beside them do not.** A
leave has to undo across domains what an enter built across them, and no organ can
see whether the other stood up, so either the loop holds that knowledge or the unwind
is a guess about a domain nobody is looking at. That is the reconciliation 5.5 places
with the loop by construction rather than by convention, and the run state is the
form the knowledge takes. The SPU's arm being one field and the decode end taking its
own type are shapes inside one organ's arm, which that section leaves to the domain.

```graph
node: harness-run-state-options-checked-unwind
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-coordinator
to: harness-run-state-options-checked-unwind

edge: grounds
from: harness-run-state-options-checked-unwind
to: axiom-harness-integrates-by-the-loop

node: harness-spu-channels-one-field
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-coordinator
to: harness-spu-channels-one-field

node: harness-decode-end-own-type
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-coordinator
to: harness-decode-end-own-type
```

**Enter runs four steps in the charter's order, and the answer is the aggregate.**
Receive the sink descriptor from the directive's own message, a connection to the
weaver-admin service's intake (`weaver-admin-Spec` section 5), and construct the
recorder, which stands the empty working structure up. The count is one, per the human's
ruling of 2026-08-02: the coordination contract's plural was residue of the retired live
view, corrected to the singular in the same act as this sentence. **The receive and the
opening event named here are the serving mechanism's**, `weaver-trace-Spec` section 5's
receive taking the one sink descriptor this Spec builds to and the `load` event opening
the run and originating its monotonic clock. **The diagnostic mechanism presents the
same receive and does not reuse that event kind**, per `weaver-diagnostic-Spec` sections
5 and 3.2 as of 2026-08-27: the surface mirrors, so the descriptor arrives the same way,
and the kind set carries no `load`, a replay's bracket being its own pair and its clock
originating at the opening event that pair names. So this paragraph's citation of the
serving surface reaches the receive under either kind and the event kind under one. What
holds under either is the count and the descriptor. A serving run opens with load;
Diagnostic setup stays unrecorded until replay opens its own bracket (section 6.1.1).

**Which recorder it is follows the kind, and nothing else in the walk does.**
Both kinds receive a descriptor and author a record into it, per
`weaver-agent-PRD` section 6 as ruled 2026-08-24, and the kind selects the
mechanism: `weaver-trace`'s recorder under a serving binding and
`weaver-diagnostic`'s under a diagnostic one. This crate is the sole writer
either way and the selection is made once, here, from the payload's binding.
Every later sentence of this Spec that authors an event reads against
whichever mechanism the kind selected, which is stated once rather than
repeated at each site.

**An act earlier on 2026-08-24 had this walk skipping the receive and the
authorship on a diagnostic binding**, on the reading that such a run wrote
nothing at all, and the operator's ruling of the same date replaced that
reading with the composition above. The assertion that carried it,
`harness-diagnostic-authors-nothing`, is retired rather than restated, its
claim having been that no event is authored and the claim now being false.
Retiring it removes a record from the graph, which is named here so a census
comparison against the previous build finds the reason rather than a gap.
Create the residency pair and the decode pair in one act, per
`weaver-coordinator-spu-decode-contract` section 1, fork the SPU binary carrying
both ends, and open the admit exchange on the lifecycle pair carrying the
SPU instruction uninterpreted. The decode socket is created here rather than at
first use because it crosses the same fork, and a socket the child was not
given at its exec cannot be handed to it afterward. Create the gate pair only after the
SPU's answer has confirmed residency, per `weaver-coordinator-gate-contract`
section 1, then fork the gate binary and open the raise exchange carrying the
gate instruction uninterpreted **and the socket this crate supplies beside
it**, the gate last so no work arrives before the interior serves, per apex
section 6 as amended 2026-08-24. The shell's grant and shell-con's ride the raise
unaltered where the enter carries them. This crate reads the shell's by its presence and
its `answer_bytes`, and three members of shell-con's: `tools` and `clock_max_seconds`,
from which it keeps the tools the run elects and each one's clock (section 6), and
`answer_bytes`, which the floor's schemas state (`weaver-types-Spec` section 2.2).
Where shell-con's grant rides it, the raise carries `files` too, the list the run holds
for the gate to have laid, absent where it holds none, and absent where no grant stands
(section 6, the agent's files).
The enter's `turn_tool_seconds` does not ride the raise: it is this crate's to hold a
turn to (section 6).

**On a diagnostic binding the gate step does not exist.** The match on `EnterBinding` is
where the fan-out learns its extent: the serving case carries the gate instruction and
the walk above is whole, and the diagnostic case ends the fan-out at the SPU's
confirmation, no gate pair created, no gate binary forked, no raise opened. The three
no-clauses name the gate step and nothing wider: the classify arm is interior, elected
by the instruction that carries it rather than by the kind, and stands on a diagnostic
load exactly as it would on a serving one. **The kind excludes Gate alone and selects
the record's mechanism**, per apex section 6 as ruled 2026-08-24, and a reviewer reading
the no-clauses as covering every fork read them wider than they bind. An act earlier
that date had the kind excluding the record too, which the ruling replaced: a diagnostic
binding authors a diagnostic-trace rather than nothing, so there is one exclusion here
and not two. Ready aggregates over the steps the kind declared, per the contract's
section 3. The run state's gate arm stays empty for the whole
residency, which is what keeps the leave and the unwind honest without a second rule:
both lower what stands, reading the same options the checked unwind above already reads,
and an arm that never stood is an arm they never touch.

```graph
node: harness-diagnostic-enter-forks-no-gate
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-diagnostic-enter-forks-no-gate
```

**The further models.** A declaration may name models beside the decoder, under
`spu-instruction.consults` (`weaver-types-Spec` section 2). A serving load starts one SPU
process for each, from the same SPU program with the same arguments, and the unload ends
each. The operator's loop asks one by its name (section 6, the consult port).
`src/lifecycle/consults.rs` holds them.

They stand once the decoder's session is open and the carried set stands, and before the
classify arm. They stand in the order of their names, each one whole (fork, admit, open)
before the next begins, since the next one's room is judged by what the driver then says
is free. Each stands as the decoder's arm does, on the devices of its own binding. Its
admit carries an instruction whose `decoder` is built from the entry: the model binding,
no election and no permission, and the tunable values less the six sampling names, with
no `classify` and no `consults`. Its open carries the run's session, no message and no
column ask. The arm keeps the name, the channels, an exchange ordinal of its own, the
contexts and the generation limit as its `Opened` answered them, and the six sampling
defaults read from its tunable values. The decoder's admit carries no `consults`.

**One that does not stand refuses the load whole**, as `ConsultRefused` with its name and
the refusal that the same failure of the decoder gives, a death at the admit read from
the process's exit status. The process is ended at once, no later one is started, and
the rollback ends what stands. Before the refusal the coordinator loop authors one turnless
`fault` of the case `organ_death_observed`, whose account is
`{"organ":"consult","name":"<name>","death":"<step>: <reason>","last_word":<its last
line, where it spoke one>}`. The step is `not started`, `not admitted` or `its session
did not open`, and the reason is the refusal as the wire spells it.

**A diagnostic binding and a run that plays on take no further model.** Nothing replays
such an agent yet. An enter of either whose instruction names one is refused before the
`load` event, `ConfigInvalid` naming `spu-instruction.consults`. A `Seeding` run has no
SPU instruction and starts none. **A fork is a playing on too** (section 6.3): a run that
has a further model refuses `fork` by the same words, before anything is written.

**A further model's death while the run serves is not watched.** It is found at the next
consult of it, which writes the fault (section 6) and leaves the unload's release
nothing to write, or else at the unload, where its release does not land. The account of
the service's end names the further models' last words under `consults`, by name, where
one spoke. `lifecycle::tests::consults` holds this paragraph and the four before it.

**The gate's socket is the path admin hands the worker, and passing it on is the whole
of this crate's part in it.** Per `weaver-gate-PRD` section 2 the pathname is the
program's rather than the operator's: admin's start step lays the gate's door,
`<coordination-root>/weaver.run/<agent>/gate/`, grouped to the gate group, and hands the
worker `gate.sock` in it as `--gate-socket`, per `weaver-admin-Spec` section 6. The
worker refuses to start without it, and neither the worker nor this crate derives the
gate's name from the coordination socket. **What that buys is admin's start step rather
than a rule this crate enforces.** The start step clears a dead gate's socket in the
door holding its invocation lock and the run lock it took, before the next worker
starts, so the next bind meets no stale name. A name reaching anywhere else would need a
cleanup this program has already refused to write, an unlink racing a live successor. A
composition root that hands no path, the in-process tests among them, takes a name
beside the coordination socket, and the worker never does (`worker_arguments.rs`,
`the_gate_socket_is_required_by_name`).

The listener therefore retains the gate path it was handed and the path it bound, the
two things this crate holds a path for beyond the organ binaries, and the exception is
argued the same way: each is a deployment fact supplied at construction rather than a
name resolved at use. The wait is what the run state's
invariant rests on: `gate` is set only ever after a confirmed `spu`, so the
unwind's reverse order is a property of construction order rather than of
timing. Ready is answered when the last arm confirms. A refusing
arm's reason is wrapped `OrganRefused` and carried into the aggregate
unchanged, per `weaver-admin-coordinator-contract` section 6, and the scoped
account holds: a refusal before the `load` event leaves the stream clean and
the state at before-enter, and a refusal after it leaves the authored bracket
standing and the run in place for the leave that unwinds it. **Three of this
paragraph's four records are review's by election.** A test reading the
ancillary descriptors on an enter directive for what each is for reaches the
sink's count, per the discrimination the ruling of 2026-08-26 asks below, a test
exec'ing a probe in the SPU's place reaches the decode pair's crossing of the
same fork, and a test holding a double SPU's answer reaches the gate pair's wait
on confirmed residency, and this suite buys none of the three. The scoped
account is the fourth and section 8 names its test. **Two of the four ground in
an invariant and two do not.** The decode pair's creation before the fork is
apex section 5.1's second authentication case read as a construction rule: a
socket with no address cannot be reached later by resolving one, so the only
moment it can reach a child is before that child exists, and the sentence above
about a socket the child was not given is that invariant and not a POSIX
accident. **The gate pair's wait grounds in apex section 5.5.** One organ's
confirmed readiness gates another organ's construction, which is two organs'
orderings reconciled against each other, and neither can perform that reconciliation
because neither can see the other's domain. The reverse unwind order the paragraph
below opens with is the same fact read backwards and is argued here rather than
there. The sink's count and the scoped account are a count and an ordering of this
crate's interior, which no invariant is about. **The sink's count is one under
either kind**, both kinds receiving a sink and authoring into it, and since
the operator's ruling of 2026-08-26 the enter's ancillary payload is not that
count alone: the state channel's end rides beside the sink where the member
stands, under a state-form install the entries' sealed memfd rides third, the laid
schema's sealed memfd follows it where the enter names a schema, and where admin hands
act records their sealed memfd rides last, as a replay's stream does under an
enter that names one, after the act records' place (section 6.1, `weaver-admin-coordinator-contract` section 3), so the test that reaches this claim discriminates by what a descriptor is for
rather than counting the payload, one sink always, one state end where the leg stands,
one memfd where an install carries entries, one where the enter names a schema and one
where admin hands act records, and the node below states the claim its name always
stated, the sink's. An act earlier on 2026-08-24 made the count follow the
kind, on a reading the ruling of the same date replaced.

```graph
node: harness-one-sink-descriptor
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-one-sink-descriptor

node: harness-decode-pair-created-before-the-fork
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-decode-pair-created-before-the-fork

edge: grounds
from: harness-decode-pair-created-before-the-fork
to: axiom-floor-is-vocabulary-behavior-is-socket

node: harness-gate-pair-waits-on-residency
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-gate-pair-waits-on-residency

edge: grounds
from: harness-gate-pair-waits-on-residency
to: axiom-harness-integrates-by-the-loop

node: harness-scoped-refusal-account
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-scoped-refusal-account
```

**Leave runs the reverse order and drains before it answers.** The entered position
has three sub-positions, at rest, turn in flight and leave pending, per the lifecycle
state table approved by the operator on 2026-10-09, recorded on #1, whose text is
`weaver-admin-Spec` section 3 and whose rows section 6 implements and cites. A leave is
heard at rest or mid-turn and is never refused for a turn in flight: it becomes the
pending leave, and from there it quiesces the gate where one stands, the run state's
arm answering whether it does, lets the turn finish or cancels it, runs the wind-down,
lowers the gate, takes the leave's save point, releases the SPU and the member,
authors the `unload` event with the leave directive's cause and the release outcome,
the terminal event, and drains the writer's queue, each step as section 6 states it. Left is answered only after the drain returns, which is what makes
the answer mean what `weaver-admin-coordinator-contract` section 4 says it means, that
everything admitted reached the stream. **The ordering is review's by election,** a
double sink that drains slowly reaching it, which is the shape the gate's
ready-follows-bind test takes for its own ordering, and this suite not buying one.

```graph
node: harness-left-follows-drain
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-left-follows-drain
```

**Stop answers after the record holds the close.** The stop directive aborts the turn in
flight, the turn's close event is placed with the stop reason and the stop directive's
cause, and only then does the answer carry `TurnAborted`, the announce-after-record
discipline of `weaver-admin-coordinator-contract` section 3. A stop at rest answers
`AtRest`, a clean close and not a refusal. How the abort lands at the decoder is
deferred with the decode seam, per section 8, and the trace semantics are settled either
way, which is what `basic-inference-loop` section 7 already records.

**An idle run's answer to `Observe` holds how far behind the drive is**
(`weaver-state-Spec` section 3.1). This crate sends the `behind` ask of
`weaver-coordinator-state-contract` section 2 as it answers and awaits it inside two
seconds, so a frame that comes meanwhile waits that long at most. While a turn runs it
asks nothing, and the answer has no `changes`. A miss leaves `changes` out and retires
nothing: a late answer is dropped by its number, and at every other ask by its kind.

**Observe answers from any position and authors nothing**, per
`weaver-admin-coordinator-contract` section 3 as of 2026-09-04. During pending Diagnostic
setup or while a refused partial Diagnostic run is retained for rollback, it answers
`InTransition` under section 6.1.1. A before-load refusal retaining no run keeps
`Unloaded`. Outside those setup positions, before an enter the answer
is `Unloaded` with no load. Entered, it is `Idle` where no turn key stands in flight and
`Active` where one does, with `LoadFacts` beside it read from the run: the session and
run, the declaration's digest the enter carried, the artifact, the elections, the store
and whether the member's end arrived, the composer `serve` was handed, and the drain and
wind-down bounds the enter carried, absent where it carried none, the same facts the load
event was authored from and held on the run for this exchange (the bounds ride on
`LoadFacts` for admin's deadline, `weaver-admin-Spec` 3.0, the bounds). **While a
leave is pending the answer is `InTransition`**, whether a turn runs or not, so in S4 to
S6 and S10 `show` answers the same whether the unload's invocation still holds the lock
or has died (`weaver-admin-Spec` section 3, S4 to S7 and S10 x `show`; the operator's
ruling of 2026-10-09). An `Observe` reaches a pending leave only where its holder has died, outside the envelope, and is answered `InTransition`. After a
leave the answer is `Unloaded` with no load, the position being terminal and the
observation not an act, so it is the one directive the left position answers rather than
refuses. No event is authored and no bracket touched: an observation mid-turn reads the
turn key and the held facts and disturbs nothing. **The state the observation answers is
true of the run.** Since 2026-09-05 the turn key stands on the run from the bracket's
open until its close lands, set by the seat where the key is minted and cleared where
the close is authored, on the clean path and on every error path alike, so `Active` is
the run's own fact for exactly the turn's extent and a close that never landed leaves
the key standing for the unwind to name. **And any position is any position, a running
turn included.** The serve loop of section 3 takes this channel's directives between
turns, and the engine's polls take them while a turn runs, between tokens on the
stream and through an invocation per section 6.2, where a stop cancels the
generation or the execution and answers `TurnAborted` after the record and,
since 2026-09-05, an observation answers `Active` with the load's facts lent to the
seat, touching no bracket. The one bound that stands is the token: a directive arriving
inside a single token's decode waits for that token, which is the seam's grain and not a
gap. What issue #441 recorded as a threading fact was two smaller ones, the key never
set and the observation refused out of order between tokens, and both close with this
act.

```graph
node: harness-announce-after-record
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-announce-after-record
```

**Pressure is asked for rather than delivered, as of 2026-08-22.** It
arrived as a `Failure` the recorder returned, which this crate could not act
on without also treating a recorded event as a lost one, the variant being
returned after the event had landed. `weaver-trace-Spec` moved the depth to
the recorder's own surface, so **this crate reads it after authoring rather
than receiving it in place of a sequence.** The obligation below is
unchanged: pressure reaches the operator as a `fault` naming
`RecorderCommitPressure`, and it is this crate that authors it.

**The reading is per authored event and the fault is not.** A fault for every submission
above the mark would answer a full queue by filling it, which is the one direction that
cannot help, so the report is authored when the mark is first crossed and not again
until the depth has fallen back under it. **A `Seeding` run is read once, at its
leave**, after its last entry and before `unload`, so it authors at most one, on the
review of 2026-12-24: its enter writes its entries with no reading between them, and an
install's room is counted by that (`weaver-admin-operator-contract` section 8.20). **A
pressure report is a report about a condition rather than about an event**, and a
condition that persists is one condition.

**A state that stopped is said once a run**, on the operator's approval of 2026-12-28.
Two things stop it: the tee is lost, so nothing later reaches the state member, or the
state seam died on an ask that was not sent, not answered in time or answered outside
its form, so nothing more is asked. The run serves on either way, and every later save
point refuses (section 6). So this crate authors one turnless `fault` naming
`StateLost`, its account as `weaver-types-Spec` section 4 spells it: after the first
serving turn's close that finds it so, the `state.filtered` record coming first where a
rule is laid, or in the leave, before its save point's refusal. A turn that holds a
leave says it at its own close too, before the wind-down turn, and leaves only the
`state.filtered` record to the leave. Under a leave the fault is written where the queue
has room. A rollback, whose run never served, says nothing. It
follows the dialer's answer and costs the turn nothing. A run that stood no member
authors none, and so does a recorder that latched. A cut ask that leaves the tee
standing on a live member is not seen (#730).

**A fault the worker survives is authored, not signalled.** The pressure and
failure reports the recorder surfaces, and the organ deaths observed through
closure after the enter aggregate, reach the operator as the `fault` event on
the stream, per the fault-carrier ruling of 2026-08-01. No run blocks on
anything downstream of the emission. The payload is the floor's
`fault-report`, carried unchanged from the reporting organ and authored
without translation, per `weaver-coordinator-trace-contract` section 3, and this
crate's own three sources are enumerated at `weaver-coordinator-PRD` section 5.
The gating an earlier draft of this Spec described lifted when that shape
landed on 2026-08-02. **The two records this paragraph carries are review's by
election,** the never-blocks sentence being section 4's. A test driving a double
organ's fault report to the stream reaches the authoring and the payload alike,
comparing the reported bytes against the authored ones, and this suite buys the
trace side of that pair instead, where `weaver-trace-Spec` section 6 asserts
that the recorder reports pressure and does not author it. **The authoring
grounds in apex section 5.2 and the payload does not.** That invariant's
sole-writer half is this paragraph's rule stated at the apex, a component
reports and the coordinator loop authors the event, and a fault an organ signalled for
itself would be a record entry no turn key attributes to anything. What the
event then carries is trace content, and content is where the invariants stop.

```graph
node: harness-faults-authored-as-events
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-faults-authored-as-events

edge: grounds
from: harness-faults-authored-as-events
to: axiom-join-key-travels-with-the-work

node: harness-fault-payload-carried-unchanged
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-fault-payload-carried-unchanged
```

**Loop 0 takes neither a type nor a trait, and the cell closes here.** The question
was held open for this pass, demand-derived rather than reserved. The demand does not
exist: the loop is
the interval between two directives, its state is the `Run` struct above, and
its control flow is the serial service, so an abstraction would have no second
implementor and no caller that varies, which is the reserved slot apex section
9 forbids. The inference loop inside it may yet demand one, and that demand
arrives with the token workflow, which may reopen this with the engine's shape
in hand. **The absence is review's by election,** the named-candidate doctest
the floor Specs buy for absences reaching a trait this Spec could name, and the
claim here being that no demand exists rather than that one named item is
missing, which is the open set a doctest does not close.

```graph
node: harness-loop-zero-takes-no-abstraction
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-loop-zero-takes-no-abstraction
```

## 4. Trace authorship

The authoring half of `weaver-coordinator-trace-contract`, landed as one module
with one submit path.

**Identity converts at the submit call, and nowhere else.** The envelope
identifies the session, run, and turn as `weaver-trace`'s opaque newtypes, and
this crate holds the floor's `SessionId` and `TurnKey`, so the conversion the
no-dependency rule of `weaver-trace-Spec` section 1 forces is a total function
at the one call site that submits, exactly as that Spec places it, which is why
the record for the conversion sits there and not here: one claim is one node, and
that Spec elects the newtypes and places the conversion in the same clause.

**Both timestamps are stamped at authoring, from the standard library's two
clocks.** Wall-clock milliseconds from the system clock, and the monotonic
reading as nanoseconds elapsed since the run's origin, an instant captured
when the `load` event is authored, per `weaver-coordinator-trace-contract` section
3. No OS crate is needed for either, and the recorder's clock is never
consulted because the contract denies it the fields. **The stamping site is
review's by election,** a double recorder comparing an event's monotonic reading
against the run's origin reaching it, and this suite buying the trace side's
canonical-form tests instead. **The site grounds in apex section 5.2 and the
choice of clocks does not.** The monotonic reading is nanoseconds since the run's
origin, an origin only the author holds, so a component stamping its own report
would carry a reading placeable in no run, which is the attribution that
invariant's sole-writer half exists to buy. Which two clocks supply the numbers
is representation and would read the same under any invariant.

```graph
node: harness-timestamps-stamped-at-authoring
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-timestamps-stamped-at-authoring

edge: grounds
from: harness-timestamps-stamped-at-authoring
to: axiom-join-key-travels-with-the-work
```

**The licensed combinations are enforced here, before submit.** A message is
judged against the licensing rule of `weaver-traits-Spec` section 3, which this
document cites rather than restates, and an unlicensed message is refused by this
crate and never submitted. The recorder
cannot hold this rule, per that Spec, so the coordinator loop is the party the
perturbation test of `weaver-traits-Spec` section 7 binds, and the test lands
in this document's section 8 set. That Spec names this document as the declaring
side, and the record below discharges the owing.

```graph
node: harness-licensed-combinations-refused-before-submit
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-licensed-combinations-refused-before-submit
```

**A refused submission is handled as the contract orders.** It is not treated
as recorded, not projected, and not retried under a new sequence, per
`weaver-coordinator-trace-contract` section 3. A refusal on the authoring path is
a defect in the author, and it surfaces as a fault rather than a retry. **The
handling is review's by election,** a double recorder refusing one submission
reaching it and the trace side's gapless-sequence test watching the same
property from the recorder's end, which is the test this program buys.

```graph
node: harness-refused-submission-not-retried
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-refused-submission-not-retried
```

**Pressure becomes an event, authored by this crate.** The coordinator loop reads the
recorder's queue depth after authoring and, on the crossing of the high-water mark,
authors the `fault` event naming `FaultCase::RecorderCommitPressure`, per
`weaver-trace-Spec` section 6, carrying the floor's `fault-report` as section 3 states.
**The terminal `unload` is the one exception**: the leave reads the depth before it
authors `unload` and reports any pressure then, and once `unload` is authored no event
follows, the check after it skipped (`weaver-admin-Spec` section 3, I9; section 6 item
6). **After a serving leave's last drain this crate writes one line on standard error**,
worker.log, a JSON object whose `queue` is `trace`, naming the run's peak queue depth as
`peak`, the queue's capacity as `depth` and the high-water mark as `mark`
(`weaver-trace-Spec` section 6, #120). It reaches no event, a diagnostic record writes
none, and a failed write of it is dropped, never a fault of the leave. **The depth is
read rather than returned** as of 2026-08-22: it arrived as a `Failure` the recorder
handed back after the event had already landed, so acting on it meant treating a
recorded event as a lost one. Nothing on a turn path waits on the sink but at the two
points the hold's paragraph below names, per `weaver-coordinator-PRD` section 5, and the
working structure's return is the acknowledgment the interior proceeds on. The authoring
itself is section 3's record and is not restated here. **The property is review's by
election,** a double sink that never drains under `mark_gap` reaching it while a turn
proceeds, and this suite buying the back-pressure measurement section 9 defers instead.

```graph
node: harness-nothing-waits-on-the-sink
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-nothing-waits-on-the-sink
```

**The service's hold is read at a turn's start**, on the operator's approval of
2026-12-17. The sink is a connection to the weaver-admin service's intake, and the
service sends on it only `{"hold":{}}` and `{"go":{}}` (`weaver-admin-coordinator-contract`
section 5). A run starts unheld. This crate reads the sink on a thread of its own and
keeps one flag: `hold` sets it and `go` clears it. **Where the flag is set, the serve
loop begins no new turn**: a frame the gate admits waits as a held frame does and is
served after `go`, a turn already running goes on to its close, and every directive, a
leave among them, is heard as before. **A graceful leave's wind-down turn may begin
while held**: it is the leave's, not new work from the world, and its records wait only
at the full buffer, under the leave's shared deadline (section 6), so a hold never stops
an unload. A line that is neither, or that does not parse, is a `fault` record and
changes nothing. The sink's end, read as the service closing it, changes nothing while
the flag is clear: the next record's write fails, and the latch below ends service.
**Where the flag is set when the sink ends, service ends at the end itself**, as a
latched record ends it, since no `go` can follow and a held run writes no record that
would meet the latch. **A turn waits
on the record at two points and no others**: before it begins, while the service holds
the agent (`hold` until `go`), and inside it, at a record's submit, only where the
service has stopped reading past its full buffer and the recorder's queue has filled
behind it (`weaver-trace-Spec` section 6). Both arise under the `hold` setting alone:
under `mark_gap` the service never holds and never stops reading, and no turn waits
(`weaver-admin-operator-contract` section 8.5.2). The second is a turn that outruns the
8 MiB the service leaves for the turn running: it waits there rather than losing a line.

**The record holds, or service ends**, on the Planner's ruling of 2026-10-09 (#116).
The trace is the deliverable, so a record the run cannot serve on without is authored
or service ends; a record that is truly best-effort says why at its site; and the
record's ending is the evidence. **A failed authoring is latched on the record**,
whatever failed:
- the writer's failure, met at the next submission or drain, since a submission does not
  wait for its write;
- a submission refused on its own (`RefusedOnSubmit`, or an event outside the
  diagnostic vocabulary) with the writer sound;
- a diagnostic write, whose drain is vacuous;
- an event whose payload would not render.

The latch is read before anything is announced and wherever the run would serve on:
- before every answer and refusal to admin, at rest and at a directive's wake
  mid-turn (the turn then ends on the loss, its one close authored);
- before a stop's answer after a turn's close;
- before a frame's close is sent to its dialer, before a held frame is served, and
  before a seat is granted;
- at the end of a gate fault's wake, and before the serve loop waits again;
- in a leave: a dial heard is dropped unanswered, a join included; the drain's
  refused closes are sent only over a record that holds; no wind-down runs; and
  at the seal every held caller is refused `DescriptorsUnusable`, answered no
  `Left`.

**Two ways a latched record ends service.** Met at a reader outside a leave's seal, it
ends service as an organ death the record cannot hold does. The run is unwound, the
unwind's fault names `StreamWriteFailed`, and a leave held at that moment, with its
joins, is dropped unanswered, admin concluding as for no answer. Met at the seal, the
leave's own refusal ends the run. A refusal on submit is this crate's authoring
defect, and an outage naming a malformed payload is the rule working.

**This crate records what the operator's rules landed** (`state-management-spec-16`
TF-RECORD). After each serving turn, once the turn's close is authored and sent to the
dialer and before the serve loop takes the next frame, it sends the `filtered` ask of
`weaver-coordinator-state-contract` section 2 for the run, and once more in a leave, before
the leave's `snapshot` ask, so turnless lines are covered too. A `Seeding` run serves no
turn, so its leave's ask is its one. **An agent with no filter rule laid asks nothing**,
after a turn or in a leave, and writes no `state.filtered` record, on the operator's
approval of 2026-12-24: the enter's election then has an empty `carried`, which is how
this crate knows it. The ask carries its ordinal in the run, from 1, and
`acknowledged`, the highest outcome number this crate has recorded, 0 for none. It
awaits the answer inside two seconds, as it awaits `query`, so the next frame waits that
long at most, and drops an answer whose ordinal is not its ask's, a late answer to an
earlier ask. From an answer it authors one turnless `state.filtered`
(`weaver-trace-Spec` section 3) carrying `through`, every outcome numbered above
`acknowledged`, and the gap where it is new, and raises `acknowledged` to the highest
number it named, the gap's included, once the recorder accepts that record. An answer
with nothing new authors nothing. Where no answer comes, or the state seam is dead, it
authors `state.filtered` with `unanswered` true and keeps `acknowledged`, so nothing the
member holds is lost. **A missed `filtered` answer retires nothing**, unlike a missed
`query` or `append`, since its number tells a late one from the next: the seam settles
before its next ask as it does after a missed save-point leg (section 6), and a
`filtered` answer that arrives while any other ask is awaited is dropped and said, and
the wait goes on inside that ask's own bound. A send that fails, or a line that is
neither an answer of this ask nor a late one, is the dead peer, as for every ask.
**Where the recorder's tee has detached**, the next `state.filtered` carries
`tee_lost_at`, the first sequence the tee did not carry, and this crate sends no further
`filtered` ask in the load, since no later line reaches a rule. A detachment met as the
ask's own record crossed the tee is recorded at once, in a `state.filtered` of its own,
since a leave has no later one. **Every leave asks**, a forced one and a load's rollback
included, after the gate is lowered and the loop stopped. An unwind that ends service
with no leave directed asks nothing, and so does a run that stood no tee, where no
member runs a rule. **A turn that holds a leave leaves its ask to that leave**, which
comes next and covers the turn's lines: so a silent member costs the leave one wait of
two seconds, as section 6's sum counts, and the turn's record never blocks a leave over
a full queue. **In a leave the record waits on room**: where the queue holds only
the slots `unload` keeps, the leave neither asks nor authors it, as it leaves out its
other optional records. The ask runs between turns, so no turn waits on a rule, and it
reads no table and judges no row: the rules are the member's.

## 5. Prompt assembly's deterministic floor

**Assembly reads the message kinds and nothing else, and the discipline is a
kind filter at one site.** The coordinator loop assembles a prompt by iterating the
working structure in sequence order, selecting on the lifted `kind` the index
of `weaver-trace-Spec` section 4 holds for exactly this read, taking the three
message kinds, and decoding their payloads. The measurement, lifecycle, and
custody events never enter a prompt because the assembly path cannot see them:
the filter is the kind set at the read site, not a judgment applied after a
full read. This is
the seam `weaver-coordinator-PRD` section 2 names as what a later recall feature
would breach, held today by one match a reviewer can find and by the fourth
walk's test of section 8.

```graph
node: harness-assembly-kind-filter-at-read-site
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-assembly-kind-filter-at-read-site
```

**The per-model layer is the SPU's, and the floor beneath it is fixed.** What
phrasing elicits a tool call from a given decoder is re-erected per model in
`weaver-spu`'s family library, per the charter, and no model is a dependency of
this crate. What does not vary and is fixed now is the order of parts, the identity
prefix, then the message sequence, then the tool schemas, per apex section 3
step 4, and the property that assembly is deterministic over the working
structure's contents: the same records assemble the same prompt, byte for
byte, which is what makes a replayed run's prompts comparable at all. **The tool
schemas are the elected ones, one for each** (#29, and the operator's approval of
2026-12-24 for shell-con's two): a tool's schema is assembled where the enter's serving
binding carries its grant, the shell's for `sh` and shell-con's naming it in `tools`
for `run_python` and `write_file`, and nowhere else, in that order. **No model is sent
one today**: the assembled prompt that holds them reaches the loop's seat, no loop reads
them there, and the engine sends every generation with its `tool_schemas` empty. A model
knows its tools only by what the seated system prompt says of them. **On the operator's
ruling of 2026-12-25 that prompt carries the elected tools' text, and admin prints it**
(`weaver-admin-Spec` section 3, `validate`): sending the schemas from this crate is a
later act. **The schemas are the floor's text and not this crate's**
(`weaver-types-Spec` section 2.2, which states what each says): this crate assembles
`GrantedTools::schemas` of the enter's grants, and admin prints the same function's
answer from the grants it hands, so the two cannot differ. Where the enter
carries no grant, the schemas are empty. **The two claims take two instruments and both
are bought.** Determinism is section 8's perturbation bullet. The order of parts was
review's by election, a test reading the three parts out of an assembled prompt named as
what would reach it and declined, and `tests/authorship.rs` holds that test: it
assembles a prompt from an identity, one message, and one schema, and asserts the three
appear in that order in the rendered string. **So the election is retired rather than
argued down.** `review` says an instrument was not bought and never that none exists, so
a claim whose own named instrument is in the tree takes the instrument's tag, and this
one is section 8's perturbation bullet beside determinism. The two stay two records
because the byte-for-byte comparison holds whatever order landed and cannot see the
order move, which is the reason the order was given a claim of its own. **Assembly reads
the identity prefix and never its source**: where the prefix comes from is decided at
one site, section 6.1's open, and named there. **The serving path assembles with an
empty identity** since the worker's positional identity argument retired (ADP-4 of
`weaver-spu-adapter-binding-Spec-amendment` section 4): the prefix is the open's, seated
at the SPU from the state member's answer, and is not assembled again, and a loop that
needs to know whether one stands reads the seat's seated read of section 6.

```graph
node: harness-prompt-part-order
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-prompt-part-order

node: harness-deterministic-assembly
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-deterministic-assembly
```

**The provider is injected, and this crate names no wire format.** Decode
requests leave through `provider-trait`, constructed at the worker composition
root, per `weaver-traits-Spec` section 6, and every deferred decode shape in
this document defers to the same place that trait's signature does, the token
workflow. **The absence of a wire format here is review's by election,** a
manifest read reaching a named HTTP or provider client and section 8's own
manifest bullet buying exactly that, while what this clause claims beyond it is
that no format is named in source either, which the manifest does not see and a
grep at review does.

```graph
node: harness-provider-injected-no-wire-format
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-provider-injected-no-wire-format
```

## 6. The tool system, blocked, and loop 1's seat

**Tool dispatch is chartered as of the tool workflow's opening, 2026-08-17,
and it is the exchange and never the trait.** `tool-trait` opened with
`weaver-traits-PRD` section 3.1's revision and belongs to the registered services
reached across the gate's agent-opened seam, the gate's own shell drawing nothing
from it (#172): this crate resolves nothing against it and holds no tool, opening
the execution exchange of `weaver-coordinator-gate-contract` section 2 per call
the family parse recovers, which keeps every tool on the far side of the
loop's membrane where the ratified boundary filed it. What the charter fixed
before the workflow still holds, the permission mode now retired (#29): the
elected tool set and the shell's compiled command list are the permission, the
kernel bounds what a tool reaches (`weaver-gate-Spec` section 8.1, Landlock the
wall), and no safety classification exists here, per `weaver-coordinator-PRD` section 3.
**The risky-words tripwire is not one** (`state-management-spec-15` VB-TRIPWIRE, on
the operator's rulings of 2026-12-14): it runs only where a loop's `tripwire` ask runs
it, reads the text that ask hands it, beside its STE where the ask names a translation,
"a tripwire, not a guard", and it classifies nothing beyond holding a turn for a
person. The tool subprocess inherits no descriptor this program
holds,
which section 2 delivers by construction rather than by a per-tool argument and
asserts there rather than again here. The absent safety classification is
`weaver-traits-Spec` section 5's record, that trait being where the absence is
pinned, and this clause obeys it rather than restating it.

**The subprocess language above describes execution on the coordinator loop's side, and
the ratified loop boundary of 2026-08-11 retires that as the settled model**, per
issue #115. The kernel-bounds and tool-subprocess clauses stand as mechanics,
the uid and descriptor discipline being true of whatever process shape the
tool workflow elects, and they no longer describe where a tool sits: every
tool is on the far side of the gate by the reasoning-loop criterion, without
exception. The retirement is forced rather than preferential: enforcement by
construction requires a tool
result constructible from exactly one source, and an execution path on the coordinator
loop's side that must stay open cannot be closed by the type system, so the in-loop
construction path and the enforcement are incompatible and the enforcement
was chosen. Both have since been settled, each for its own kind: the gate forks
the shell per call into the agent's `tools/` cgroup (#111), and a registered service
is a peer the operator provisions (#172).
What is settled is only which side of the loop's membrane the tool sits on.

**The granted tool result closes the loop at the type level, per the audit of
issue #116, run 2026-08-17 with the reversal act landed.** The audit's
findings, recorded where the enforcement lands: the floor's tooling surface
is `ToolCall` and `ToolResultBlock` riding `ContentBlock`, `ToolName`, the
`tool-set` config field, and the trait placement. `ToolName` stays freely
mintable, the family parse legitimately minting one from every emission. The
conversation blocks stay serde records, because the decode seam carries
`Vec<Message>` and the SPU must deserialize a block to render it - the
round-trip hurdle the boundary document registered, resolved by splitting
the record from the grant rather than by sealing the record. The world mints
nothing: the turn ingress parses one `text` member and refuses everything else, a `role` member included (section 6.1),
verified at the parse.

**The agent's files** (`weaver-shell-con-Spec` section 12). Where shell-con is
granted, the folder's files are saved with the state and laid with it.

- **The lay.** The raise carries the run's `files`, the list the state member named at
  `restored`, so the gate has the folder laid before anyone is admitted. A run granted
  no shell-con tool whose save point names a list carries the list on: each of its save
  points names it, and no save is asked.
- **The save comes first.** A save point, on demand and at the leave after the lower,
  runs in this order: `FilesSave` to the gate, then the member's `snapshot` ask naming
  the list, then the `save_point` event. A saved list replaces the run's at once, before
  the member is asked. No save is asked where no call of a shell-con tool was sent since
  the files were laid or last saved, whatever that call answered.
- **A save that misses** refuses `SavePointNotTaken` with the leg `files` and the word,
  and the member is not asked. The leg follows section 6's rules for a missed one: a
  graceful leave stops in S9 and a forced one goes on, taking no save point. This crate
  waits `FILES_BOUND_MS` and 30 seconds for the answer, and what the gate opens
  meanwhile, a dialer's frame or a fault, waits on the shelf.
- **The lowered gate is kept** while its files are still to be saved, its channel held
  past `GateStopped` until they are or the run is released, so a leave tried again from
  S9 can save them.
- **A lost shell-con ends service.** The gate's last word `{"fault":"shell_con_lost"}`,
  or the death of a kept gate at its save, says the folder is gone. So does a save that
  finds no gate: one that did not lower is closed, and nothing reaches the files again.
  The turn in flight
  closes `Stopped` for the fault, the gate's death is authored with its last word, no
  save point is taken and service ends, as at a `tools/` that will not empty. A leave
  under way turns forced. A call answered `shell_con_lost` ends its turn once the gate
  hangs up, the word alone not ending it, since shell-con's own answers cross as sent.
  Any other death of the gate is taken as before.

**The grant is `ToolResult`, a type on this crate's surface with three
negatives, each pinned the way the floor pins `PeerIdentity`:** no
`Deserialize`, no public constructor, no conversion from `ToolResultBlock`.
It is constructed through one crate-private door, called at four sites in the one
function that closes a call and nowhere else:

- the completion of the execution exchange of `weaver-coordinator-gate-contract` section 2,
  **whichever of the exchange's four contents arrived**,
- the coordinator loop's own `Killed { by: fault }` where the gate's death closed the
  exchange unanswered, a gate that cannot contain an execution exiting so (that
  contract's section 5, `weaver-admin-Spec` section 6.1),
- the coordinator loop's own `Killed { by: unload }` for a call asked after the leave
  was heard, never sent (`weaver-admin-Spec` 3.0),
- the coordinator loop's own `Refused` for a call naming a tool the enter did not grant,
  one too large for one message of the gate seam, or one asked with the turn's tool time
  used up, no exchange opened and its `tool.call.completed` authored with the subsystem
  `coordinator` (section 6, #29).

The grant carries the tool's result, a refusal, the machinery's error, or a kill, on the caller's clock, the gate's death or the unload,
per the taxonomy the tool boundary ruling of 2026-08-18 settled on that
contract, because each is a fact the model must learn and a refusal that
could not author a tool-result turn would leave the conversation with a hole
where the answer goes. One door, four sites in one function, no second door. The author door for a
tool-result message takes the grant and never the block, so a loop 1 that
would fabricate a result has no door: not by construction, not by serde,
not by conversion, which is the enforcement mechanism named and held. The record the
trace and the render consume is authored by
this crate from the grant at that same site. The engine opens the execution
exchange when the family parse recovers a call from the emission, one
exchange per recovered call, **serially and in the order the parse recovered
them**, the next opening after the previous answered, and it authors the
tool-result turns in that same order, so the conversation's ordering is the
emission's and the channel's exchange identity is the only correlation the
wire needs. A turn whose emission carries no call opens none, and an `UnrecoveredCall`
block, a call the family parse could not recover, opens none either, per
`weaver-traits-Spec` section 3: it names no tool and grants nothing. **A call naming a
tool the enter did not grant opens no exchange either** (#29): this crate closes it in
its own word, authoring `tool.call.started` and `tool.call.completed` with
`Refused { reason }` naming the tool as not elected, and the tools that are, and the
tool-result turn carries that refusal to the model. The name is the model's own text, so
the reason quotes at most 256 bytes of it and says where it was cut, by the floor's
`echoed` (`weaver-types-Spec` section 4). It quotes fewer where a JSON string spells
those in more than 512, so that the refusal keeps to the bound below and still names
every elected tool. **The elected tools are the two
grants' reading** (the operator's approval of 2026-12-24): `sh` where the enter carries
the shell's grant, and `run_python` and `write_file` each where shell-con's grant names
it in `tools`. The run keeps them from the raise that answered ready, and a raise that
refused keeps none. **A call too large for one message of the gate seam opens no
exchange either.** A call crosses as one message of at most 65,536 bytes
(`MAX_ENVELOPE_BYTES`, `weaver-coordinator-gate-contract` section 2). This crate judges the
execution's opening envelope by the encoder the send uses, before the send, and closes a
call that does not fit `Refused` the same way, the reason naming the bound and asking
for a smaller call. The turn goes on, and the oversize call is no channel fault. Both
refusals are judged before the leave's branch, so a call that could never have run reads
`Refused` during a wind-down too. **The coordinator loop is a stated speaker of
`Refused`**, beside the gate: what a trace reader must infer from `Refused` is that
nothing ran, true of both, and which party refused is on the record already, the
`tool.call.completed` event's subsystem reading `coordinator` here and `gate` for the
gate's refusals, as the coordinator loop's own `Killed { by: fault }` is told apart
today. A distinct outcome would change the wire to carry no fact the record lacks. So
the record holds the call and its refusal, the model learns it, and nothing crosses the
gate: a trace fact by the kinds that exist, as #31's unrecovered call is by its own, and
never a silent drop. The gate refuses an unelected name too (`weaver-gate-Spec` section
8), the second wall of the same rule. **A call asked with too little of the turn's tool
time left is refused the same way** (below, the turn's tool time).

**An answer is held to the declaration's `tool-answer-bytes` before it reaches this
crate, and this crate cuts nothing** (the operator's approval of 2026-12-25,
`weaver-types-Spec` section 2). Each grant carries the number, the gate cuts the shell's
answer to it and shell-con builds its own to it, and `weaver-coordinator-gate-contract`
section 2 states what it counts. The cut is made where an answer's streams are known and
what is dropped is counted, where this crate carries the content uninterpreted. **One
cut leaves the record and the model the same answer**: the tool-result message is minted
from the grant and nothing shortens it, so a second cut here would leave the trace
holding text the model never saw. What this crate adds is a phrase of its own before a
refusal, an error and a kill's partial, at most 100 bytes as a JSON string spells them
(`TOOL_ANSWER_LEAD` in the floor), which the gate leaves room for. **Its own refusals
and kills, which cross no gate, are at most 1,024 bytes counted the same way**, its
phrase and the quotes included. That is the least number a declaration may name, so the
model is given at most the number of any answer.

**Each call is sent on its own tool's clock, by an interim rule** (the operator's
approval of 2026-12-24). The caller's clock of `weaver-coordinator-gate-contract` section 2
is this crate's to state, and it states one for each tool:

| Tool | Clock |
| --- | --- |
| `sh` | 30 s |
| `run_python` | the declared maximum, `clock_max_seconds` of shell-con's grant |
| `write_file` | 30 s, or the declared maximum where that is lower |

`run_python` takes the maximum because the declaration bounds a program's run and this
crate holds no narrower number. `write_file` stays at the shell's clock because a write
is short and its cancel is never sent (`weaver-gate-shell-con-contract` section 5), so a
longer clock would only lengthen how long a stop waits on a hung write. A clock is at
most the tool's declared maximum by construction, and at least one second, since a
grant whose maximum is outside 1 to 3600 does not parse (`weaver-types-Spec` section 2),
so shell-con's `timeout_refused` is not met. **The rule stands until
`state-management-spec-05`'s TOOL-CLOCK lands**, which gives each tool a declared clock
and retires this one. Until that Spec's cutover no declared clock reaches this crate:
the `clock-ms` its tables carry is read by the foundation's serving parse alone, and the
declaration a running agent loads cannot name those tables (`weaver-types-Spec` section
2). Admin's serving publication does write them out again: it renders the foundation's
validated declaration back to text, each `state-management.tools.<tool>.clock-ms` among
its lines, into the artifact it publishes. That text records what was declared and
clocks no call. One value holds a run's elected tools, their clocks, the turn's tool
time and the bounds their schemas state, the floor's `GrantedTools` (`weaver-types-Spec`
section 2.2), and the election, the clock sent and the schema's text are each read from
it.

**A turn's tool calls share one total, the declaration's `turn-tool-seconds`** (the
operator's approval of 2026-12-25, `weaver-types-Spec` section 2), 180 seconds by
default. The enter's serving binding carries it to this crate, which is the one that
sends each call's clock, and no other party reads it.

- **What counts** is the time from the send of a call's opening envelope to the receipt
  of its answer, on the monotonic clock, summed over every call of the turn: every tool
  round of every decode of the pass that holds the turn. The gate's own waits, a call
  the gate or shell-con refuses, and the containment time after a kill are inside it.
  The model's generations, the loop's own time, and a call this crate refuses are not.
  The sum is kept in the clock's own integer units and read as whole milliseconds.
- **A call's clock is the lesser** of its own, by the table above, and what is left of
  the turn's time. The gate adopts the number it is sent and kills by it, so this crate
  runs no second clock.
- **With less than 1 second left, a call is refused** and nothing crosses the gate. One
  second is the least clock a declaration may give a program, so no call is sent on a
  shorter one than an operator could have chosen: a call of a few milliseconds would be
  spent on starting the program. The refusal is this crate's own
  `Refused`: `tool.call.started`, then one `tool.call.completed` under the subsystem
  `coordinator`, then the tool-result message. It says that the turn's tool time is used
  up, that no further call runs in this turn, and that the model should answer with what
  it has.
- **The turn goes on.** A model that keeps calling is refused each time, at no cost but
  its own generations, and the turn's 32 rounds, the turn's token cap and the
  context's capacity end it as they end any turn.
- **A call killed at the turn's remainder reads apart from one killed at its own
  clock.** The outcome is the same, `Killed { by: clock }`, and the tool-result message
  says that the turn's total tool time ran out, where the other says that the command
  ran past the clock. So the record says why without a new kind or member.
- **A new turn starts whole.** The sum lives in the pass, which opens and closes with
  its turn.
- **The total is passed once at most, by the last call's ending.** That call is killed
  when the number is reached, and its answer comes within the containment bound of
  `weaver-coordinator-gate-contract` section 2, 30 seconds, and 10 seconds more for a
  tool of shell-con's, whose folder is compared before it answers. A turn's answered
  calls therefore take at most the number and 40 seconds.
- **A leave is judged first.** A call asked after the leave was heard is closed
  `Killed { by: unload }`, never refused for time, since it can run in a later turn.

**A call is judged before its start line is written**, on the operator's approval of
2026-12-29 of the gate table: whether its tool is elected, whether it fits one message,
whether the turn has tool time left, and whether a leave was heard, in that order. Each
reads memory alone. So `tool.call.started` carries the execution's exchange ID where the
call goes out and none where it does not, and the completed line carries the same
(`weaver-trace-Spec` section 3, `exchange`). **Nothing refuses between the start line
and the send.** Where the send itself fails, this crate writes `tool.call.completed`
with `errored`, the ID and the subsystem `coordinator`, and then treats the gate as
lost, as before: a call that has a start line has an end on every path but the worker's
own death.

**The list of the files a call changed is written as it arrives**
(`weaver-gate-shell-con-contract` section 3). The gate sends it at the continue position
of the open execution, before the answer (`weaver-coordinator-gate-contract` section 2).
This crate writes it as `tool.files`, under the subsystem `gate`, in the turn and with
the execution's `exchange`, so it stands before the call's `tool.call.completed` on
every path, the gate's death after the list among them. **It is given to no model**: the
conversation, the tool-result message and the feed to the loop hold none of it. The text
is judged as a tool's answer that this crate did not write: one object of exactly the
contract's members, the call's `id`, a digest and each SHA 64 lowercase hexadecimal
characters, a path non-empty and of printable ASCII with no space, and a `count` that is
the entries' and `left_out`'s sum (`src/files_list.rs`). A text of another shape is the
gate's or shell-con's fault and does not reach the trace as if it were a list, and
neither does a second list of one call. Each writes one line in the worker's log, and
the call goes on to its answer. A list whose execution has closed is passed by. A replay
passes the event by.

**No diagnostic or `Seeding` run has a tool time.** Neither raises a gate, so neither
runs a tool, and their bindings do not carry the number.

```graph
node: harness-tool-result-granted-not-minted
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-coordinator
to: harness-tool-result-granted-not-minted
```

**`src/engine.rs` is loop 1's seat, and the seam it composes across is this
crate's public surface.** The loop itself is the builder's, per the charter's
rescope of 2026-08-02: since the operator's ruling of 2026-11-29 it is the wire
file laid in the agent's loop folder, run behind the relay (section 1,
`weaver-coordinator-loop-contract`), and no loop is compiled into the worker. What this crate holds is the seat and the granted surface
the loop composes against, which is the whole of sections 2 through 5, the
channels and their custody, the run state, trace authorship, and assembly's
deterministic floor. **The extension seam is crossed at loaded-and-idle
itself,** the name being the charter's per its sections 2 and 6: loop 0
hands a standing interior to whatever loop 1 the run stands, and takes it
back at the stop and at the leave, the bracket discipline being loop 0's for
every loop alike. A loop that composes what this surface offers costs nothing
anywhere else, and a loop that needs a port this surface does not offer is a
capability change entering through the front door as a charter and contract
edit. The library enforces that blade structurally: there is no call by
which a loop mints a port, because the ports are types these crates own. The
decode surface a real loop needs, the exchanges, sessions, sampling, and the
flush call, came with the token workflow per `weaver-spu-PRD` section 8,
the basic loops this program ships stand in the loop library
(`weaver-coordinator-loop-contract` section 8), laid by the same path as any
builder's, and the decode surface is chartered at section 6.1, the executor
election closing there in the negative rather than deferring, no runtime
entering and the serial `poll` loop serving the streaming path. **The blade takes
the compiler and the seam's position takes review.** A port is a type this crate
owns with a constructor no consumer can
reach, so a loop composes against the granted surface or does not compile, which
is the same type property section 8's sorting holds for descriptor ownership,
elected here rather than listed there. Where the seam falls
is an election a test could read only by asserting what a loop is handed, which
this suite does not buy. **The blade grounds in two invariants and the seam's
position grounds in neither.** Apex section 5.1 admits no exception for crates
arriving later, and a loop 1 that could mint a port would be a later arrival reaching
another process by a route no contract governs. The blade is that clause held at
the type level against code the builder writes rather than against a crate this
program ships. **It grounds in apex section 5.5 as well, and for the second reason
rather than a restatement of the first.** That section makes the loop the mechanism
that integrates and holds that the mechanism cannot itself be a part, so a builder's
loop minting its own port would be a part doing its own integrating, reaching a
domain by a route the loop never granted and settling a crossing in code no contract
sees. The blade is what leaves loop 1 composing the granted surface, which is where
5.5 puts the crossing. Where in the lifecycle the seam falls is a charter election
that would read the same under any invariant.

```graph
node: harness-loop-mints-no-port
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-coordinator
to: harness-loop-mints-no-port

edge: grounds
from: harness-loop-mints-no-port
to: axiom-floor-is-vocabulary-behavior-is-socket

edge: grounds
from: harness-loop-mints-no-port
to: axiom-harness-integrates-by-the-loop

node: harness-extension-seam-at-loaded-and-idle
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-extension-seam-at-loaded-and-idle
```

**The seat carries the context ports, 2026-08-19, second of this date and
the same door again.** The context-management loop holds two more calls,
each the smallest port its need admits. The fullness read answers the last
generation's `resident` and `capacity` as the decode answer carried them,
`None` before any generation, plain counts whose meaning is the loop's:
when a flush is worth its cost is the loop's business, per
`weaver-state-PRD` section 2. The flush drives the decode seam's standing
flush exchange, chartered at `weaver-coordinator-spu-decode-contract` and
implemented in the engine since the token workflow, valid between
generations and never while one streams, which the seat's own granting
already guarantees: before a pass's first decode or between two of its
decodes, on the operator's ruling of 2026-12-02 (`weaver-coordinator-loop-contract`
section 2.2). Since the cut ruling of 2026-08-19 the flush takes
`keep`, the resident length the session returns to, forwarded to the
directive unjudged: where the cleanup line falls is the loop's election,
the seam bounds it below by the identity prefix and above by the resident
count, and the confirmation's counts answer what held, so the loop reads
its cut's resolution rather than assuming it. On the flush's confirmation
the coordinator loop authors the record's `flush` event carrying the resident
counts before and after, per
`weaver-trace-PRD` section 3.1's sixteenth kind, because a context that
shrank without a record would break the accumulation reading the
model.request ruling rests on. After a flush the assembly's working
structure still holds the whole conversation and the decode context does
not, which is exactly the divergence the loop then closes with the recall
ask and its own composed re-entry.

**The context ports act on one context, named by scale**, on the operator's approval
of 2026-12-15 (`weaver-spu-adapter-scale-Spec-amendment`, SCL-1 and SCL-3). The SPU
holds one context for each scale the session uses, the load's at the declared scale and
at most one more, each with its own resident tokens. The fullness read and the flush
take `scale`, `null` naming the load's context and a number the context at that scale,
and the flush sends it on the directive (`weaver-coordinator-loop-contract` section 2.2).
**The coordinator loop keeps the fullness pair per context**, each as that context's
last answer carried it, and `None` for a context before its first generation. The pairs
are keyed by the resolved scale: the coordinator loop learns the declared scale from the
Open answer's `adapter` member, which it already validates, and resolves a loop's `null`
to that number wherever it keys by scale, so `null` and the declared number written out
name one pair, as they name one context. A fullness read at a scale with no context,
or a number where the load declares no adapter, answers `None`. **Beside the pair the
coordinator loop keeps the tokens of the context's identity prefix**, from the Open
answer's `prefix_tokens` or the opened context's `prefix`, and the fullness ask answers
them, so a loop can tell a context that holds nothing of the conversation. **The
coordinator loop learns of each new context** from the `model.context` it writes when
the SPU reports the opening (`weaver-trace-Spec` section 3), whatever the generation
that made it does next, and keys the pair and the flushes by it. **A context the SPU
closes takes its pair with it**: a cut refused `ScaleCacheFailed` at stage `refill`
closes that context, the coordinator loop drops that scale's pair and authors the
refusal with its scale, and the loop's next fullness read there answers `None` and its
next flush meets `NoScaleContext`. The `flush` event's `scale` is the answer's number,
never the loop's argument.

**Context management is the loop's**, on the operator's ruling of 2026-12-02: "That's
context management. And context within the rules of context management is KV cache
management. That is a loops concern." The coordinator loop holds no turn-context
election and performs or enforces no cut of its own. It performs a flush only when the
loop asks one (the flush port above, `weaver-coordinator-loop-contract` section 2.2),
and records each as a `flush` event, so a reader tells whether a turn stood on the
session's accumulation from the record's own `flush` events and nothing else. A loop
that never flushes carries every turn's context into the next until the context fills,
and the close says so (`weaver-gate-world-contract` section 3, the capacity marker).
Loop 0's wind-down turn flushes nothing either, but for the coordinator loop's one flush
of its own before it, below. The declaration's `turn-context` retires
(`weaver-types-Spec` section 2): a later code act removes the `turn_context` read from
`Ports`, the relay's ask and loop 0's cut, with the tests that hold them, and until then
nothing this section guarantees rests on it. **A flush the loop asks meets three
cases.** **A cut the seam refuses** is refused at
the seam's state check, before any cut (`weaver-coordinator-spu-decode-contract` section 5),
so the context stands as it was: the port authors the `refusal`, and the ask is answered
`null`. **A seam that closes before confirming**, or answers out
of form, leaves the cut's outcome unknown, the SPU able to have cut and then failed, and
the channel lost: the pass halts `lost` and the turn answers `ChannelLost`, and the
record carries no `flush` event for the cut, that event being authored only from a
confirmation's counts. **A record reader reads that absence as an unknown cut, never as
no cut**: no `flush` event follows the ask, and, where the SPU hung up, its death authored as an `OrganDeathObserved` fault naming
no turn. A confirmed cut the recorder will not take leaves the same absence, service
then ending on the recorder's latch. **A seam that stays open and silent holds the turn
unbounded**, the flush port's wait having no deadline (#527): the pass waits, and the
wait lasts until the channel ends or admin's escalation under `weaver-admin-Spec`
section 3's bounds ends the run.

**The wind-down's flush cuts every context, then the wind-down generates at the
declared scale** (`weaver-spu-adapter-scale-Spec-amendment`, SCL-3). The coordinator
loop's one flush of its own is the one before the wind-down (`flush_if_independent` in
`engine.rs`, whose one caller is `wind_down`), which runs where the retiring
`turn-context` election reads independent, until the code act that removes that read.
It sends `Flush` with `keep` 0 to each context the session holds, the load's first. A
`ScaleCacheFailed` on another context drops that context's pair and does not stop the
wind-down. A refusal on the load's context stops it, as any refused flush does. The
wind-down's own generation runs at the declared scale (`decode_inner` with no scale).

**A lifecycle refusal reaches the record where the run stands.** An enter
refused after its bracket has been authored is clerked into that run, which
**stays entered**: a bracket that stands is a run in place, holding what the
fan-out forked, and what unwinds it is the forced leave admin's rollback directs
within the same load, per `weaver-admin-Spec` section 3, so the next load records the
reset. So the record carries why the enter was refused, and
the close that ends the bracket is the leave's rather than this arm's.

**One site clerks every after-load refusal path**, the aggregate's own arm,
rather than each `after_load` naming its
own: a refusal is one kind of event whatever raised it, and a site per path would be a
chance per path to author differently.

**An enter refused before its bracket stands reaches no record**, the load
event being what opens the run. This crate authors nothing there because
there is nothing to author into, and the hole is named at
`weaver-admin-coordinator-contract` rather than closed here.

**Every typed refusal this crate receives is authored, 2026-08-22.** Per
the operator's ruling and the decode contract's clause of the same date. A
refusal answering an ask this crate sent becomes a `refusal` event naming
the ask and carrying the seam's own case, and the port then answers its
caller as it did before.

**The ask is named and its values ride only where no other event holds
them**, per `weaver-types-Spec`'s rule for the record: this crate authors a
refused flush's `keep` and a refused elision's span because nothing else
records either, and names the open, the append, and the cancel without
reproducing them because the identity prefix, the turn's delta, and the turn
key each already reach the record under their own kinds. **A classify
refusal carries no ask at all**, its content standing in the
`classify.request` event this crate authored before the exchange, and
reproducing it would be one fact in two places.

**Authoring precedes answering**, on the announce-after-record rule this
section already runs on: a loop told a span was refused before the
record holds the refusal could act on it and leave no trace of why.

**The ports answer `None` for a refusal exactly as they did**, which is
deliberate. A port's answer is what its caller can act on, the record is
what a later reader works backwards from, and widening every port's return
to carry a refusal it cannot repair would put a diagnostic burden on the
party least able to use it. What changes is that the refusal stops
vanishing.

**Where a refusal ends a turn, the close carries `Refused`.** The event and
the close are the division a fault already runs on here.

**The seat carries the elision port, 2026-08-22, through the same door.**
The elision is chartered at `weaver-spu-PRD` section 13.13 and crosses the
decode seam as its own exchange. The port takes `from` and `to`, a
half-open span of resident positions forwarded to the directive unjudged,
and answers the resident counts either side, `None` where the seam refused.
**It takes the scale beside its span**, `None` naming the load's context, on the
operator's approval of 2026-12-15 (`weaver-spu-adapter-scale-Spec-amendment`, SCL-3):
an elision acts on one context, and the loop contract carries no elision ask, so the
scale is the port's own argument. The `elision` event's `scale` is the answer's number.

**Which span to elide is the loop's election and this crate holds no
policy about it.** The mechanic is here and what to keep is the loop's, with the
operator's settings where the loop exposes one: a port that judged a span would be
this crate deciding what a context is worth, which is the possession
`weaver-spu-PRD` section 13.9 places with the loop and 13.13 keeps there.
The seat forwards, the seam refuses a span describing no removable region,
and the loop reads the refusal as it reads the flush's resolution.

**On the confirmation the coordinator loop authors the record's `elision` event**,
carrying the span the loop named beside the resident counts the seam
returned, per `weaver-trace-PRD` section 3.1's twentieth kind. **The span
comes from the ask and not from the answer**, the answer echoing no span
because each party writes what it is the authority on, per the decode
contract. A context that shrank without a record would break the same
accumulation the flush's event exists to protect, and an interior removal
breaks it harder: a flush leaves a suffix a reader could infer from the
counts, and an elision leaves a sequence no count describes. **A refused authoring still
answers the counts**, the removal having happened, and since 2026-09-26 the only refusal
reachable there is the stream's own standing failure, under which nothing more can be
recorded and the record's ending is the evidence: the failure is latched (section 4),
so service ends before anything further is announced. Perturbation-verified: the scripted
seam's answer carries counts deliberately unroundable and no span at all, the
confirmation variant having none to carry, so a site reading the span from the answer
has nothing to read and one defaulting it fails on the span the loop named.

```graph
node: harness-elision-authors-from-the-ask
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-elision-authors-from-the-ask
```

**The seat carries the state port, 2026-08-19, through the front door this section
names.** The context-injection loop needed a port the granted surface did not offer, and
the capability change entered as a charter and contract edit rather than as an import,
this clause and `weaver-coordinator-state-contract`'s serve sections landing in one act.
`Ports` grows one call, the shape ask of that contract's section 2, returning the
session's shape as the member answered it, or nothing where the leg is down, the answer
malformed, or the bound expired, each of which is the contract's dead peer converted at
the seat into the same absence a missing leg serves. The port rides the same blade as
every other: a type this crate owns, granted with the seat and mintable nowhere, so the
loop that holds a seat holds the ask and no narrower grant exists for the boundary to
name. The contract's fourth ask, `grants` of 2026-09-04, is the seat's own and reaches
no `Ports` call: `src/state.rs` asks it once the seam stands under a serving record and
again at the leave, and the `unload` event carries the comparison, per
`weaver-trace-Spec` section 3, a loop having no business with the
boundary its state sits behind. The fifth, `identity` of the same date, is the seat's
own for the opposite reason: it is asked once at the enter, before the decode open, and
its answer is the open's material rather than a loop's, so no loop composes a prefix and
no `Ports` call exists to hand one out. The seated read below answers only whether the
answer carried any identity message. The seam's ask end lives in `src/state.rs`, a
clone of the standing state channel held on the run beside the tee the enter attaches,
that channel arriving in the enter directive as the coordinator loop's half of the pair
admin created, per the operator's ruling of 2026-08-26, dialed nowhere and derived from
nothing, the ask written and the answer awaited on the serving thread inside a bound
this crate elects, generous against a member whose answer is one pass over its own
holdings. Serialization on the shared channel is the serving thread itself: the tee's
feed and the seat's ask both run on it, so no ask can interleave a distillate's octets,
and the member's answers are the only traffic that ever flows toward this crate, so
whatever the wait reads is the answer or is malformed, with no third case to
disambiguate.

**The seat carries the recall port, 2026-08-19, its clause landed by the
audit of 2026-08-26.** The port was built with the context-management
loop's act and the shipped loop has called it since, and this enumeration
never carried its sentence - the audit's finding, chartered here with the
date the capability entered rather than the date the sentence did. `Ports`
grows one call, the recall ask of `weaver-coordinator-state-contract`
section 2: the conversation as custody holds it, in landing order, bounded
to the most recent turns where the caller passes a bound, or nothing where
the leg is down, the answer malformed, or the bound expired, the same
dead-peer conversion the shape port performs. Every judgment about what to keep,
summarize, or drop in a rebuilt context is the calling loop's, per the three-way
division of `weaver-state-PRD` section 2. **An answered recall reaches the record as a
`recall` event before the loop holds it**, as of 2026-09-26 per `weaver-trace-Spec`
section 3, naming the ask and every returned event by identity, and a recall the
recorder will not take answers nothing, the flush's rule. **Once the tee is lost it
answers nothing without asking**, as the read and the query do, on the operator's
approval of 2026-12-28: the holdings stopped growing there, so a member that still
answers would give a conversation without its newest turns as the whole of it. The
shape port keeps the same rule for the same reason.

**The seat carries the replay port, 2026-08-24, through the same front
door.** The diagnostic replay loop needed the session's elected events
whole, and the capability enters as this clause beside
`weaver-coordinator-state-contract`'s replay ask, landing in one act. `Ports`
grows one call, the replay ask of that contract's section 2, returning the
session's elected events in landing order as the member answered them, or
nothing where the leg is down, the answer malformed, or the bound expired,
the same dead-peer conversion the shape port performs. The bound is the
loop's to pass, because the replay ask is the one whose answer lawfully
waits, parked at an open preload until the seal, and only the asking loop knows how long
a preload is worth waiting on. **An answered replay reaches the record as a `recall`
before the loop walks it**, as of 2026-09-26, named by the answer's first and last
events and its count rather than by every identity, per the same clause.

**The seat carries the score port, 2026-09-26, on issue #523.** `Ports` grows one call:
the predicate a task answered on this run, whether it held, and, where the task supplies
a denominator, the count the run measured against it, answering whether the record holds
the verdict. **The task is the loop's and the verdict is the loop's**, the coordinator
loop holding the mechanic and no motive, so the port records what it is handed and
judges nothing. It authors the record's `score` before it answers, per
`weaver-trace-Spec` section 3's score clause, and refuses without authoring where the
call is out of place or malformed: inside a standing turn, a second verdict for the run,
an empty predicate, one term of the ratio without the other, or a zero denominator.
Those are the loop's own malformed calls rather than a seam's refusal, so no `refusal`
event carries them. Under a diagnostic binding the port answers false, the replay's
record carrying no score.

**The seat carries the classify port, 2026-08-19, through the same front
door, with the classifier code act's opening.** `Ports` grows one call:
content in, the artifact's scored labels back, or nothing where the leg is
down, was never declared, refused typed, or answered malformed, each
converted at the seat into the same absence a missing leg serves. The
seam's ask end is `ClassifyChannel` in `src/channel.rs`, holding the channel
end the enter fan-out stood up, the run keeps its arm in `src/lifecycle.rs`,
and the port is `src/engine.rs`'s:
where the declaration's `spu-instruction` carries a `classify` subsection
the fan-out grows an arm per `weaver-spu-PRD` section 15.3, the coordinator loop
creating the pair before the fork like the other two SPU seams and holding
its own end on the run, the arm standing and falling all-or-nothing under
the unwind like every arm before it, and where the declaration carries no
subsection no process is forked and the port answers as the missing leg.
On the exchange's outcome the coordinator loop authors the record's
`classify.request` and then either `classify.output` or `refusal`, per
`weaver-trace-PRD` section 3.1, the turn carried where one stands open and
absent where the loop asks between turns. **A typed refusal lands as a
`refusal` and never as a fabricated answer**, which is unchanged in what it
guarantees and changed in which kind carries it: it was the output's own
refused case until 2026-08-22, when the refusal class took every seam's
typed refusal into one kind and `classify.output` became the scored labels
alone.
**A classifier that does not stand at a load names itself on the record** (#995, found
by WeaverWeb), since the load's refusal, `NoResidency`, reads the same as a model's. The
coordinator loop kills and reaps it, and then authors one turnless `fault` of the case
`organ_death_observed`, before the rollback. Its account is `{"organ":"classify",
"death":"<how>","last_word":<its last line, where it spoke one>}`, with how it ended
(section 2.2). The death is one of
five: it refused its start, with its reason; it answered another thing than its
readiness; it sent a frame that is no answer of its seam; it was not ready in its time;
its channel closed before it was ready. A diagnostic setup writes the same before its
rollback ends the child, and writes none where a leave or a lost peer ended the wait.
`a_classifier_that_does_not_stand_names_itself_on_the_record` holds it.
**The ask waits thirty seconds for its answer, and an arm that misses the bound once is
retired.** The coordinator loop holds a classify answer to 30,000 milliseconds, generous
against a forward of tens of milliseconds and the turn thread's protection. A bound that
expires, or a channel that faults on the send or the receive, retires the arm
one-strike, the state seam's economics on the label seam: the loss is authored as a
`fault`, a death and not a refusal per `weaver-coordinator-spu-classify-contract` section 5,
and every later ask of the run answers as the missing leg with no request authored. The
bound is one deadline per ask, taken before the first receive, and a late readiness
frame is skipped against it rather than taken for the exchange's answer, so a skipped
frame does not renew the bound and a stream of them cannot postpone the retirement. A
loop asking about many positions in a turn waits up to the bound on each, since the asks
are serial and each one blocks.

**The seat carries the seated read, 2026-11-08, with ADP-4 of
`weaver-spu-adapter-binding-Spec-amendment` section 4.** `Ports` grows one call,
`seated`, answering whether the open seated a prefix: true where the state member's
`identity` answer at the enter carried any identity message, false where the answer was
empty (an agent not yet seeded), and false where no member is elected. The run
holds the fact from the moment the answer is read, before the open, and every seat
granted over the run lends it, the frame path's, `grant_seat`'s and the wind-down's
alike, as an argument of the grant that no grant can leave out. The read is a
boolean and never the prefix: the identity's source stays the open's alone (section
6.1), and no loop composes or reads a prefix. **The predicate is the answer's and nothing
else's.** It is not the assembled prompt's identity part, which the serving path leaves
empty (section 5), and not the Open's `prefix_tokens`, which a family whose renderer
prepends a start marker to an empty identity (llama, gemma4, mistral3) makes non-zero
with nothing seated. A loop reads it to yield a prompt of its own to the seated one,
and the deployed loop's use of it is its workflow document's
(`Loops/basic-inference-loop.md` section 6). `src/lifecycle/seated_tests.rs` drives the
read through a real enter against a stand-in SPU process, up to the gate's fork, and
then the deployed loop through the frame path, and each of the three perturbations
fails it: push the compiled prompt unconditionally, read the assembled identity, or read
`prefix_tokens`.

**The seat carries the write port, 2026-12-03, with `weaver-coordinator-loop-contract`
version 3**, on the planning seat's acceptance of act 4's plan. `Ports` grows one call,
`write(key, value)`, the loop contract's row 8: it authors the record's `state.write`,
the key and the value's spelling, inside the pass's turn (`weaver-trace-Spec` section
3), and answers `true` only where a tee stands and the feed of this very `state.write`
took it whole, and `false` where the load stood no tee, where the tee was lost before
the write, or where this write's own feed lost it, the write then standing on the record
and not in state. `true` reports the tee's taking and not the member's landing, which a
fault of the store may fail, and which no declared table of the agent's laid schema
refuses, a loop's write never landing in one (`weaver-coordinator-loop-contract` section
2.2). **The port sends
the member nothing**: the value reaches state only off the tee, which carries a
`state.write` whole under every election (`weaver-trace-Spec` section 11), so "nothing
enters state except off the tee" stays true and the port needs no ask of its own. The
recorder feeds the tee inside the submit, on the serving thread, before the line is
queued for the disk, and keeps whether it has lost a tee (`tee_lost`), which reads
`false` on a load that never stood one, so the code act adds the recorder's reading of
whether a tee stands now, and the port reads it after the submit returns. The answer is
the recorder's own knowledge and never a read of the member. A `state.write` the record
refuses answers nothing, and the relay meets it as a record that cannot be authored
(`weaver-coordinator-loop-contract` section 3.2). **The port is the loop seam's alone.** The
relay runs only under the serving binding: a `Seeding` run forks no loop (section 6.1),
and a diagnostic run composes no loop (section 2.5), so no write reaches either, and
loop 0's own turns ask none.

**The seat carries the keyed read, 2026-12-03, beside the write.** `Ports` grows one
call, `read(key)`, the loop contract's row 9: the `read` ask of
`weaver-coordinator-state-contract` section 2, answering the newest value written under the
key in the declared session, with whether one was found, or nothing where the leg is
down, the answer malformed, or the bound expired, the same dead-peer conversion the
shape port performs, which the loop receives as `null`. **Once the tee is lost it asks
nothing and answers nothing** (the planning seat's decision of 2026-12-04): part of the
losing feed may stand on the socket the leg shares, so the leg is the dead member's by
R1 (#99), as for the save point (`weaver-coordinator-loop-contract` section 2.2, #730). The
ask is written on the serving thread, where the tee's feed runs, so a write the pass
recorded before it is in its view where the tee took its feed and the member held its
landing; a write that answered `false`, or whose landing the store failed, stands
on the record and not in state, and no read finds it. **It authors no event of its
own**, as `seated` and `fullness` author none: the relay's `loop.ask` carries the answer
whole, the bound on a written value keeping that line within its own. **The port carries
`written` up**, the member's naming of the write it chose
(`weaver-coordinator-state-contract` section 2), on the operator's ruling of 2026-12-09 that
state clerks the order it admits writes in: the relay records it on the read's
`loop.ask` (`weaver-trace-Spec` section 3) and leaves it off the `return`, so the loop
reads the same return at version 3. **The value is spliced, never re-rendered**: the
port carries the member's `value` as the raw JSON it served, into the `loop.ask` and the
`return` alike, since a parse into `serde_json`'s value sorts an object's members and
the loop would read back other bytes than it wrote. Like the write, it is the loop
seam's alone.

**The seat carries the named query, 2026-12-12, with `weaver-coordinator-loop-contract`
version 5**, on the operator's rulings of 2026-12-11 that the agent owns its schema and
that named queries are in January. `Ports` grows one call, `query(name, params)`, the
loop contract's row 10: the `query` ask of `weaver-coordinator-state-contract` section 2,
answering the member's answer, the columns, the rows, `more` and any `frame`, or its
refusal, or nothing where the leg is down, the answer malformed, or the bound expired,
the same dead-peer conversion the shape port performs, which the loop receives as
`null`. An answer outside the member's two forms, its value's spelling past
`QUERY_ANSWER_BOUND`, 65280 bytes, among them, is malformed. **Once the tee is lost it
asks nothing and answers nothing**, as the read port does and for the same reason: the
leg shares the socket where part of the losing feed may stand. **A halted pass calls it
not at all**: the relay answers the loop `null` and authors the `loop.ask` with it, as
it answers a halted `flush` (the loop contract's section 3.2), so a stop or a forced
unload waits on no query. **The port's time counts toward the pass's bound**: the relay
times its `query` call from the call to its return, whatever it returned, with
`change_state` the `Ports` calls whose time does (the loop contract's section 5). **The
relay judges the shape alone**: `name` a string of 1 to 64 bytes, and `params` an object
whose members are strings, integers from -2^63 to 2^63 - 1 or booleans, its spelling at
most `QUERY_PARAMS_BOUND`, 4096 bytes, by the loop contract's section 2.2, a shape
outside it being a break of its section 4. The relay parses no schema, so whether the
name is declared and the parameters are the declared ones is the member's judgment, and
it reaches the loop as a refusal. **It authors no event of its own**, as the read port
authors none: the relay's `loop.ask` carries `name`, `params` and the answer whole
(`weaver-trace-Spec` section 3). **The value is spliced, never re-rendered**, as the
read's is: the port carries the member's value as the raw JSON it served into the
`loop.ask` and the `return` alike, so both hold the bytes the member measured against
the bound. Like the write and the read, it is the loop seam's alone: a `Seeding` run
forks no loop and asks none.

**The seat carries the change of a row, 2026-12-29, with `weaver-coordinator-loop-contract`
version 6**, on the operator's approval of 2026-12-28. `Ports` grows one call,
`change_state(name, values)`, the loop contract's row 13: one row of a declared table
added, changed or removed through an append or a prepared write of the laid schema. It
runs the state table of `weaver-coordinator-state-contract` section 2: it asks `prepare`,
fills the columns the member names, computes the origin (`state-management-spec-15`
VB-ORIGIN), authors `state.append`, `state.change` or `state.remove`, and reads the
outcome by the `append` ask. **It answers the outcome and the record it made**, which
the relay names as `written` on the `loop.ask` and leaves off the `return`. A record
that does not take the change halts the pass `"lost"`, as a `write`'s does. With no tee
standing it asks nothing and records nothing, since the change could not reach the
member. **The turn's line is the operator's own** where the frame's `dialer` is the
enter's `operator`, and `external` otherwise. **For the origin the seat holds the pass's
answers**: each `decode`, `query`, `read` and `recall` the relay recorded, with its mark
and its sequence, and what the decodes' tool calls returned, all dropped at the close.
Its time counts toward the pass's bound, as the query's does, and a halted pass calls it
not at all. Like the write, it is the loop seam's alone.

**The seat carries the consult port, 2026-12-30, with `weaver-coordinator-loop-contract`
version 8**, on the operator's approval of 2026-12-30. `Ports` grows one call,
`consult(name, messages, sampling)`, the loop contract's row 19: one generation of a
further model the declaration names. It answers the text and the finish, the pass's
halt, or a refusal by name that leaves the pass open: `unknown_name`, `lost`, or the
model's own SPU's refusal by its kind. The arms are lent to the seat by the frame that
runs a pass of the operator's loop, so no other pass knows a name.

**Each consult starts empty.** It sends the arm `Flush` with `keep` 0 and no scale and
reads `Flushed`, authoring no `flush` event, since that kind speaks of the decoder. It
then sends `AppendAndGenerate` on the arm's own decode channel: the pass's turn key, the
asked messages as the delta, no tool schemas, the arm's six defaults with the ask's
sampling laid over them, the arm's generation limit, and no scale. No tool call of the
answer is parsed or run, no message is authored, and the decoder's context and its
accounts are not touched. When the generation closes it authors `consult.request` and
then `consult.output` (`weaver-trace-Spec` section 3).

**A stop or an unload ends a consult as it ends a decode**, by `Cancel` on the arm's
channel, never the decoder's. The partial answer is recorded with finish `stopped` and
the pass halts with the halt a decode gives. A consult that completed before the cancel
reached it answers its text, and the pass is halted all the same.

**A further model that is gone** answers `lost`: its process died, its channel failed,
or it sent a frame that no exchange here expects. The coordinator loop authors one `fault` of the
case `organ_death_observed` inside the turn, `{"organ":"consult","name":"<name>",
"death":"<what was seen>"}` with its last word where it spoke one, marks the arm, and
answers `lost` from then on with no new fault. The unload still ends the process and
writes no second one. A `Fault` report from its SPU is authored as a decode's is, marks
the arm and answers `lost`. A refusal is authored as `refusal` with
`RefusalRecord::Consult`, which names the model, and the arm stays.

**For the origin a consult's answer is held as a decode's is**
(`state-management-spec-15` VB-ORIGIN): `model`, or `external` where the pass's decodes
have returned a tool's words, so a row that copies it is never held as the loop's own.

**A replay refuses a record that holds a consult.** The walk names `consult.request` or
`consult.output` and its sequence and certifies nothing, since an agent with a further
model is not replayed yet.

**The loop these ports serve is state management**, per the operator's rulings of
2026-10-02 on issue #1 and `weaver-agent-PRD` section 5.5. **The loop is the wire file
laid in the agent's loop folder**, the one the operator installed (section 1), and it
reaches these ports through the granted seat, by the relay of section 2.5. No
declaration elects a loop, no default is laid, and a serving run with none laid does
not start.

**One pass is one turn, and the loop ends it**, on the operator's ruling of 2026-12-02:
"WeaverAgent declares the taxonomy of a turn: the kinds of thing a turn can contain. It
does not declare when a turn ends. The operator declares that in the loop." The relay
of `weaver-coordinator-loop-contract`, since version 2, holds the bracket per pass:

- **It opens the turn when it opens the pass.** It mints the turn key and authors
  `turn.started`, its `request` the pass's text, before it sends the `pass` frame, so
  every event the pass causes falls inside the bracket.
- **`decode` is the port that generates**: `Ports::decode(tag, delta, sampling, adapter,
  scale)` appends the delta, generates, runs the generation's tool rounds through the gate,
  at most 32 rounds over all the turn's decodes, and returns a generation (the decode's index
  in the pass, the last generation's text and finish, the resident count and the
  capacity of the context it ran in) or a halt. It delivers nothing to the dialer.
  Each decode leaves its delta and its answer resident until the loop flushes. **`sampling` replaces only what it
  names**: a temperature or a seed it carries stands in for the load's in every generation
  the decode runs, its tool rounds included, and the rest of the load's set stands. **Each
  generation carries its key**, `draw`, on the operator's ruling of 2026-12-09 that the
  seed is keyed to the loop's ask: the port sets `tag` to the ask's tag it takes and
  `round` to the generation's round within the decode, zero for the first generation and
  one more for each tool round, so the SPU derives every seed from the loop's request and
  counts nothing (`weaver-spu-Spec` section 8.5). **`adapter` is `null` alone** until the
  SPU holds a declared adapter set and switches per generation: any name, `"base"`
  included, halts the pass `"refused"` without a frame to the SPU, and the pass closes
  `Stopped { reason: refused }` with no `refusal` event (`weaver-trace-Spec` section 3).
  **`scale` reaches every generation of the decode unchanged**, its tool rounds
  included, on `AppendAndGenerate` (`weaver-spu-adapter-scale-Spec-amendment`, SCL-1
  and SCL-2): `null` is the declared scale, and a number is that scale, which the SPU
  judges. The port refuses a non-finite scale before it writes a directive, and never
  writes it as `null`. A number where the load declares no adapter is the SPU's
  refusal, and the pass halts `"refused"`.
- **A loop's decodes are capped by its `max_decodes`**, which the relay takes from the
  enter's `loops` by the wire file and digest it composes with, 8 where none is listed,
  and holds a fresh copy to as well. A decode past it never reaches this port: the relay
  returns `{"capped": n}`, and a pass that then gives no reply closes
  `Stopped { reason: capped }`, the dialer receiving the stopped close naming the cap
  (`weaver-coordinator-loop-contract` section 2.2). The rounds inside a decode are not
  counted by it: a model that uses tools needs more of them than a loop needs decodes,
  and the turn's 32 rounds bound them.
- **A halt is sticky.** The operator's stop directive, a forced unload, a join, or a held
  leave's bound passing, heard in a decode or while the relay waits on the loop, halts
  the pass, and so does a decode the seat refused, faulted, found unlicensed or lost.
  Every later decode of the pass returns the halt and generates nothing, and `flush`
  answers `null` without asking the SPU. A held graceful leave halts nothing: the pass
  finishes what it can without further input, as a turn in flight does
  (`weaver-admin-Spec` section 3, S4).
- **The loop ends the pass**, and the relay closes the turn once: `end` with a reply of
  a decode closes it `Clean`, the dialer receiving that decode's text and its cut where
  it was cut; `end` with the loop's own text closes it `Clean`, the dialer receiving the
  text; `end` with no reply closes it `Clean`, the dialer receiving the `ended` close;
  `refuse` closes it `Stopped { reason: loop }`, the dialer receiving the stopped close,
  and service goes on. A halted pass closes with its halt's close, whatever the loop
  asks. A break or an expired bound closes it `Stopped { reason: loop }`, or with the
  halt's close where the pass had halted, after a `fault` of the case `loop_broken`,
  and service goes on with a fresh copy of the loop, or without one where a leave is
  held or the copy does not start
  (`weaver-gate-world-contract` section 3, `weaver-trace-Spec` section 3,
  `weaver-coordinator-loop-contract` section 3.3, invariants 10 and 11). **The start of that
  copy holds the serving thread**, as the enter's does, until its `hello` or its bound,
  and what admin or a dialer sends meanwhile waits.
- **Every answered ask is recorded.** After the port's own events and before the
  `return`, the relay authors one `loop.ask` naming the ask, its tag, its arguments and
  the value returned. `end` and `refuse` author none: the turn's close records them.
  A `loop.ask` the record does not take is never answered: the relay sends the loop
  nothing more, the pass closes with its halt, and the entry answers `ChannelLost`
  (`weaver-coordinator-loop-contract` section 3.2).
- **`flush` and `recall` carry the pass's turn.** A flush or a recall a pass asks is
  authored inside the bracket with its turn, the turnless forms standing for loop 0's
  own flushes and the enter's `identity` recall. The recorder refuses a turned `recall`
  whose verb is not the relay port's; a flush's payload names no port, so only the
  relay's flush port authors a turned `flush` (`weaver-trace-Spec` section 3).
- **Loop 0's wind-down stays its own turn**, run outside the loop as before: it opens
  a pass of the seat, below, and never enters the relay's protocol.
- **Loop 0's own turn is a seat pass of one decode**, the wind-down: it opens the
  seat's pass, decodes once under the load's sampling, its generations carrying `draw`
  with `tag` `null`, since no loop asked it, and their rounds from zero
  (`weaver-spu-Spec` section 8.5), and
  closes by the rule a turn of version 1 closed by, no loop speaking in it. The stop directive closes it stopped only where it cut
  the generation; a stop that lost the race to a completed generation closes it `Clean`
  and is answered at rest. In a loop's pass that stop halts the pass, the completed
  decode answering its generation and the close being the directive's.
- **A held graceful leave that cuts a decode's tool round** interrupts the call out,
  runs no further round, and the decode answers the generation that asked the call
  with its cut named, `"unload"`, in its answer and its `loop.ask`. The pass stays open
  (`weaver-coordinator-loop-contract` section 3.2).
- **The dialer's answer follows the close.** A clean close naming a decode answers that
  generation's text with its finish's marker; one naming the loop's text answers that
  text with no marker; one with no reply answers `ended`. A close stopped by the loop's
  refusal answers stopped, "the agent's loop refused the turn", and a pass the unload
  halted answers stopped, "the agent is unloading", with no reply
  (`weaver-gate-world-contract` section 3, the contract's invariant 6).
- **The relay keeps the coordinator loop's ear open while it waits on the loop.** A stop
  or a forced leave heard there halts the pass and sends the loop nothing; a graceful
  leave is held and halts nothing; the stop is answered after the close it causes. No
  cancel reaches the SPU, which runs nothing while the loop is asked.

**Enforced by perturbation-verified tests** over a scripted decode seam, the port's in
`src/engine/tests.rs` and the replay's in `src/replay/tests.rs`: a pass of two decodes
and a flush between them closes one turn with one reply, the flush carrying the pass's
turn and each decode's sampling reaching its generation; a stop heard in the first
decode halts the second, which reaches no SPU, nor does the flush; each halt maps to its
close and its answer; an adapter named by string halts `"refused"` with no frame to the
SPU; a graceful leave cutting a tool round names the cut and halts nothing, a forced one
halts; a stop or a forced leave heard while the relay waits halts the pass and cancels
nothing; each end closes as the loop said, a break's `loop_broken` fault standing
directly before its close; a `loop.ask` past its bound gives way value first; a pass's
flush replays inside its bracket between the generations it fell between. The relay's
in `src/loop_relay/tests.rs`, over a scripted loop and a recording seat: each listed
ask reaches its seat call and its `loop.ask`; a halted pass closes with its halt
whatever the loop ends it with; a reply naming no generation of the pass is a break; a
refusal closes stopped by the loop and leaves the relay idle; a stopped pass has the
stop's bound left and no more; a decode past the loop's cap reaches no seat and answers
the cap, at caps from 1 to 61, and a stop before, at and past it closes the turn as the
stop's. The cap's over the real runner in `src/lifecycle/cap_tests.rs`: a capped loop
ends in its own words, by its last decode, or by the coordinator loop's line, a loop
that never stops asking runs its cap and no more, and a fresh copy keeps the cap. The
replacement's in `src/lifecycle/stop_tests.rs`, over the real runner: a silent loop is
ended by a stop and the next message served by a fresh copy, with one `load` and no
`unload`; a break nobody stopped, a loop found dead between two turns, a copy that does
not start, and a break under a held leave. Watched to fail when the bracket opens after
the `pass` frame, when a halted decode generates, when a reply reaches the dialer before
the close, and when an ask goes unrecorded. The query's, in the same file: a halted
pass's `query` reaches no seat call and records `null`, and a pass whose query seat
holds each call 1.9 seconds, under the state seam's two-second answer bound, breaks on
the `return` send after the sixth query, the sum then past 10 seconds. Watched to fail
when a halted query reaches the seat, and when the query's time is left out of the
pass's bound, the pass then standing. The ports above are the loop's whole reach into
the store and the classifier, so state management composes against the same granted
surface as every loop and mints nothing. **Its opinions are settings in the
declaration's `[state-management]` table**, each with a compiled default, wherever an
operator could reasonably want a different answer, and the `load` event this crate
authors records every value in effect, per `weaver-trace-PRD` section 3.1. **This Spec
gives the table its meaning and `weaver-types-Spec` gives it its grammar**, with the
declaration's other keys, on the operator's ruling of 2026-10-02 on #58's sixth
question. The table's members are a later act's, and this clause states only the rule:
custody, the rebuild from the trace, and every state write passing through the tee are
never settings. **Every judgment the loop makes reaches the record before the loop acts
on it**, the classify pair and the score above being the precedents: a ranking the loop
makes over held facts is authored as its own kind by the act that makes it, per
`weaver-trace-Spec` section 3, so the state the store rebuilds holds the judgment as the
record holds it and never asks a model again. **The save point is the loop's to time**:
the store initiates nothing, so this crate sends the `snapshot` ask of
`weaver-coordinator-state-contract` section 2 once at a serving leave, so that every
clean serving unload takes one, and on the operator's demand under a serving binding.
**A diagnostic binding takes no save point**, at the leave or on demand: its holdings
are a preloaded replay the diagnostic loop manages no state over, and a save point of
them would be published and could be selected by a later serving load as production
state. The offline builder's save point is the builder's write, per `weaver-state-PRD`
section 3, and never a diagnostic load's. The asks go under the dead-peer conversion
every state ask takes, per the operator's rulings of 2026-10-02 on
#58. **The leave's save point is taken at rest, before the `unload` event**, on the
operator's rulings of 2026-10-06 on #1 (A3.0 items 4 and 6). **The leave itself is the
lifecycle state table's**, approved by the operator on 2026-10-09 and recorded on #1,
whose text is `weaver-admin-Spec` section 3: its states S0 to S11, its transitions and its
invariants I1 to I9 are the authority, and each rule below cites the row or invariant it
implements rather than restating it.

**The graceful leave drains, in the table's order** (`weaver-admin-Spec` section 3, the
graceful unload, steps 2 to 7). A `Leave` with `forced` false is heard at rest or
mid-turn, never refused for a turn in flight, and becomes the pending leave (S2 x unload,
S3 x unload); heard mid-turn, its dialer's connection leaves the turn's verb slot so the
listener is heard again, and it runs at the turn's close before any held request is
served.

1. **Quiesce** (step 2; S4). Where a gate stands (a diagnostic binding has none, and
   skips this item and item 4's lower), this crate sends `Quiesce` once the turn in
   flight has finished (item 2), or at once where none runs: the drain's wait for
   `GateQuiesced` then never shares the gate channel with the turn's own exchanges, a
   gate executing a tool reading only that execution's continuation until it ends, and
   the interrupt of item 2 always precedes it. A frame the gate admits meanwhile waits
   on the channel and is refused below, so no request opens a turn once the leave is
   heard (I5). It reads the gate channel until `GateQuiesced`, which the gate sends only
   after every frame it admitted, per `weaver-coordinator-gate-contract` section 2.
   Every frame met there, and every frame this crate held unserved behind the turn is
   refused on its own exchange with the `refused` close naming the unload, `the agent is
   unloading`, while its connection still stands, and is recorded as a refusal of the
   leave carrying `Unloading`, with its exchange ID; none opens a turn (S4 x dialer
   request, S5 x dialer request, I5). **A report among them is recorded and answered
   `noted`** (section 6.2, REPLY-ENDED), since it asks for no turn.
2. **The turn in flight finishes** what it can without further input, its answer going
   to its dialer through the still-standing connection (step 3; S4 x turn closes). A tool
   call out at the gate when the leave is heard has its return blocked: this crate sends
   `ToolInterrupt` on the open execution, which the gate answers `Killed { by: unload }`;
   a call the model asks after the leave was heard is never sent and is recorded killed
   by the unload in this crate's own word. Either way the call reads as never finished
   and re-runnable at the reload, and the turn closes there without it (S4 x tool return).
   **The first outcome wins**: where the gate's result was already sent when the
   interrupt reached it, the result stands, is recorded completed and delivered to the
   turn as in S3, and is never re-runnable; only a call the interrupt actually ended is
   `Killed { by: unload }` (`weaver-coordinator-gate-contract` section 2).
   The turn's close is `Clean` where the turn finished, and `Stopped { reason: unload,
   cause }`, the leave's cause, only where the unload ended it (S4 x turn closes).
3. **The wind-down turn** (step 4; S5). This crate tells the model the agent is
   unloading and asks it to summarize the work and where it stands for resuming after the
   reload: the request a `user` message it authors, its text the constant
   `WIND_DOWN_REQUEST`, "The agent is unloading now. Summarize the work so far and where
   it stands, so that it can be resumed after the agent is reloaded. Do not call any
   tool; a tool call will not run.", one generation, the request and the summary on the
   record and teed into state as elected, no dialer to answer. A tool call the model makes
   there is never sent and is recorded interrupted, the turn closing there (S5 x tool
   return). This crate runs it outside the loop; a storeless agent runs it, the record alone holding it; an unseeded
   one runs it with no identity prefix; a diagnostic binding runs none, having no gate and
   no work to resume.
4. **Lower** (step 5; S6). `GateStopped` comes only once every owed response is written,
   the relay dropped then, per `weaver-coordinator-gate-contract` section 2; the drain left
   nothing unanswered for the lower to meet.
5. **The leave's save point** (step 6): the four legs below, the `save_point` event
   authored on the finished answer.
   **Its report names `idle_since` where the run did nothing** (`weaver-admin-Spec`
   section 4, the save points kept): the sha256 of the save point that the enter named
   to restore, where this crate authored nothing but `save_point` events between the
   enter's end and the leave's beginning. The wind-down turn, and what the operator's
   rules land of it, are the leave's own and are not counted. Every kind of event counts
   but `save_point`, one that a later act adds among them. The member is absent for a
   run that restored none, one over whose save point a crash's changes landed, one that
   plays on from a replay, a `Seeding` run, and a run whose enter did not end. A save
   point on demand is reported by the same rule.
6. **The release, then `unload`** (step 7; S7): the SPU and the member are released
   first: the SPU by its `Release`, answered `Released` (`Confirmed`) or not
   (`Unconfirmed`), an SPU that dies in it authored as a `fault` per
   `weaver-coordinator-spu-contract` section 5, the classify arm, where one stands, having
   been released before either by closing its seam and reaping it. Each further model's
   SPU is released after the classify arm and before the grant surface is read, in the
   reverse of the order they stood in, as the SPU is: its decode end closed, then
   `Release`, then the reap, under the shared deadline. A release that is not confirmed
   goes on, and one whose channel is lost writes the SPU's fault with `"organ":"consult"`
   and the `name`. The `unload` record's `release.spu` speaks of the decoder alone. The
   member is released by closing
   this crate's ask end of
   the state seam, it having no release exchange and retiring on its own once the tee's
   end closes with the writer, so `unload` still crosses the tee and state holds the run's
   terminal record (`Closed`, or `Unconfirmed` where the seam was already dead or the
   close failed). The leave then reads the recorder's
   queue depth and authors any pressure `fault` the crossing calls for, as the pressure
   rule of section 4 states; then `unload` is authored with `forced`, the leave's cause
   and the release outcome, the run's terminal event, nothing authored after it (I9); the
   writer is drained, and `Left { save_point, forced, no_state }` answered, `no_state` true
   where the run has no state to keep (every diagnostic binding, and a serving run with no
   member seam), `forced` on both being
   the leave's state at its end per `weaver-admin-Spec` section 3's definition
   (directed forced, joined, a declared bound passing, or a dead gate or SPU; I2). The member,
   released before `unload`, needs nothing after it: its save point is taken and its
   grant surface read before the release, and no save point ever carries `unload`. A run with no `unload` event never answered `Left`: the worker's death in S7 is S8b
   as far as admin can tell, the marker left `Open` (S7 x the worker dies).

**A missed leg stops a leave that stayed graceful in S9** (S6 x member misses a save-point leg):
the run stays entered at rest with the gate lowered, as the leg rule below states. The
retry goes straight to the save point, the lower being done (S9 x unload); a
`save-point` at rest is taken as from S2 (S9 x save-point); a force acts as the sole
forced leave from there (S9 x force-unload); and a dialer meets no listener (S9 x dialer
request). **A refusal the lower answered is carried through the stop, never dropped**
(#140): the stop authors nothing more, and the retry or the force that completes the
unwind names it as its first refusal at the seal, as a leave that never stopped would.

**The forced leave stops work and keeps state** (`weaver-admin-Spec` section 3, the
forced unload (sole); S2, S3 and S9 x force-unload). A `Leave` with `forced` true and `rollback` false, set by
admin's `force-unload`, has this crate interrupt a tool call out as item 2 does, then
lower the gate at once from its raised position, **the lower's bound running from the
interrupt and never waiting on the interrupted execution's end**, past which the gate is
killed (`SIGKILL`) and reaped as at its death and the call closed `Killed { by: fault }`
(`weaver-admin-Spec` section 6.1) (**a gate step this crate skips where
the gate is already lowered, S9, or absent, a diagnostic binding: it sends no
`ToolInterrupt`, `Quiesce` or `Lower` there, `Lower` being once only, and from S9, no
turn running, the forced leave goes straight to the save point**; Codex on #109, round 47), with no quiesce and no drain, reading
the channel to `GateStopped` and recording every frame met there refused, carrying
`Unloading`, its connection
closed by the gate unanswered (I5); cancel the turn in flight as a stop does, recorded as
a stop naming the unload, state holding what landed up to the cancel; run no wind-down;
take the leave's save point and report it as any leave does; release the SPU and the
member as item 6 does; and author `unload` last with `forced` true and the release
outcome, answering `Left { save_point, forced: true, no_state }`. Where the save point cannot
be taken, the member dead or a leg unanswered, the forced leave comes down without one,
`Left` naming none and the miss recorded as a lifecycle refusal of the leave naming the
leg, so the next load carries the reset admin resolves from its marker (I4).

**The rollback's leave is its own row** (`weaver-admin-Spec` section 3, S1 x Leave; K1).
A load's rollback directs a `Leave` with `rollback` true (and `forced` true), which
this crate tells apart by the directive and never by its own position, a `Ready` that
lands just after admin's enter deadline leaving it `Entered` while admin rolls back
(Codex on #109, round 28): in any position it takes no save point and runs no wind-down, releases what it admitted, and
where the bracket stands it authors `unload` last with `forced` true and the release
outcome, the `unload` carrying the load's cause. It is exempt from I2 by name, admin
writing the marker by its marker-write rule (K1).

**A force that joins a pending leave turns it forced from where it stands**
(`weaver-admin-Spec` section 3, the forced unload (joining); S4, S5 and S6 x
force-unload). `JoinLeave { cause }`, the force admin sends without the invocation lock
beside the graceful unload that holds it, joins it: the one overlap the operating
envelope admits (`weaver-agent-PRD` section 6.1). Its caller, answered `Left`,
concludes as every answered caller does (`weaver-admin-Spec` section 3, the
conclusion). What remains of the quiesce's wait, the drain and the wind-down is
skipped: a tool call out is interrupted, the turn or the wind-down's generation is
cancelled as a stop, and a gate already quiescing or draining is brought down with
`Lower`, as the sole force's is: the gate sends every frame it admitted and had not yet
sent, this crate records each refused with `Unloading` and its connection closes (I5),
inside the lower bound, 10 s (`LOWER_BOUND_MS`). Only where the gate does not answer `Lower` inside that bound
does this crate close its end of the gate channel and reap the gate, closure being death
to the gate per `weaver-coordinator-gate-contract` section 1. The save point is still taken, and a leg it misses comes down as the forced
leave's does rather than stopping in S9; a force heard while the legs run does not
abandon them. The pending leave keeps its own cause, the graceful caller's, and records
the joining cause as `forced_by` on `unload` where that join is the first force to turn
the still-graceful leave forced, and every dialer is answered with the same `Left {
forced: true }` (I2); a later join, or a join into a leave a declared bound already
turned forced, is answered with that `Left` and named nowhere. `JoinLeave` with no leave pending is `OutOfOrder`, and so is one against a pending leave
an `unload` did not direct, a force's (S10) or a rollback's, joins being admitted only
into an unload's leave (S4 to S7); admin sends one only where the
invocation lock's recorded verb is `unload`, so this crate never tells a holder's kind. **A `Leave` meeting a pending leave is
`OutOfOrder`, forced or not**, as is a `SavePoint`: while the holder lives admin's lock
refuses them before they dial (I1), and where it has died, outside the envelope, the
refusal is admin's cue for its conservative answer (`weaver-admin-Spec` section 3,
outside the envelope), this crate taking over no leave.

**From S7 on, a join gets the `Left` as it stands** (`weaver-admin-Spec` section 3, the
forced unload (joining), and the ordering of #94's round 21; I2). From S7 on the
leave's outcome is fixed, its save point taken or missed, so a join held at the seal adds nothing to the record,
records no `forced_by`, and is answered with the same `Left` the leave's own dialer
gets, its `forced` as the leave came down; its caller concludes all the same
(`weaver-admin-Spec` section 3, the conclusion).

**Every wait of the leave hears the coordination listener** (Codex on #94, round 17; I1,
I3), through one helper: the wait for `GateQuiesced`, the drain, the wind-down, the
lower, the save point's four legs and the grants read-back poll the listener beside what
they wait on, and the dials that land while this crate waits on what cannot be polled
beside it, the SPU's release, the trace's drain and the reaps, are swept from the
listener's backlog before the leave's dialers are answered, by the from-S7 rule. A dialer
heard during a leave that sends no directive within the state seam's answer bound,
`ANSWER_BOUND_MS` (2 seconds), is dropped unanswered, so a silent dial never holds the
leave. **S7
runs the seal's steps** (`weaver-admin-Spec` section 3, the seal: S7's own steps, the
authority, not restated here): the pathname unlinked, the backlog drained into held
connections, the release, `unload`, the writer's drain, and only then the `Left` to the
leave's dialer and every held `JoinLeave`, before the listening descriptor closes and the
worker exits.

**The drain and the wind-down are unbounded by default, and every other leg is bounded**
(I3; the operator's ruling of 2026-10-09 on #1; #107, area 1, R2). The drain, which is
the wait for `GateQuiesced` and the turn in flight finishing together, and the
wind-down's one generation have no bound unless the declaration sets `[lifecycle]
drain-bound` and `wind-down-bound`, in seconds, per `weaver-types-Spec`; without them
`force-unload` is the recourse, admin waiting for `Left` with no deadline. This crate
reads the two from the enter, `EnterPayload.drain_bound` and `wind_down_bound`, its only
source, since it holds no declaration; each absent means that phase is unbounded. It
answers them back on `Observe`, on `LoadFacts` (`weaver-types-Spec` section 4.2), from
which admin's unload reads its own wait, so the two agree by construction. Where the
declaration sets one, a leg past its bound turns the leave forced from where it stands,
as a join does, with no `forced_by` and the cause staying the graceful caller's,
`unload` and `Left` then carrying `forced` true and a missed leg coming down as a forced
leave's does; with both set, admin's bound is as `weaver-admin-Spec` section 3's leave
bound states it, from the leave's direction, which precedes this crate's hearing of it.
Every other leg is bounded in this crate: the `filtered` ask, the save point's ask leg
and the grants read-back under `ANSWER_BOUND_MS`, its answer leg under
`SNAPSHOT_ANSWER_BOUND_MS`, its `finished` leg under what is left of that and never less
than `ANSWER_BOUND_MS`, and `GateStopped` from a draining gate under the lower bound, 10
seconds (`LOWER_BOUND_MS`, the operator's ruling of 2026-10-09 on #1, defined once in
`weaver-types` and read by this crate and the gate), past which an unread delivery is
lost per `weaver-gate-PRD` section 13.4; these, the trace's drain, the SPU's `Release`
and the reaps sum inside admin's 150 seconds, and 120 more where shell-con is granted
for the save of the agent's files (below): the four two-second legs, the leave's
`filtered` ask among them (section 4), the loop's 2 seconds to exit (section 2.5), the
120-second answer leg, which the `finished` leg shares, and the 10-second lower take 140
seconds, leaving 10 for the trace's drain, the release and the reaps. **Those three
share one deadline**, the lower's start plus the leave bound, 150 seconds, 270 where
shell-con is granted (`leave_bound_ms`, one function of `weaver-types` that this crate
and admin call), so they get whatever the lower and the legs left (the Planner's ruling
of 2026-10-09); past it the drain stops waiting and the records still queued are
forfeited, a `fault` naming them authored before `unload` where the writer's queue has
room below `unload`'s reserved slot (`weaver-trace-Spec` section 7), `release.spu` reads
`Unconfirmed`, and an organ not yet reaped is killed (`SIGKILL`), then reaped. **`Left`
is answered only where `unload` reached the stream** (I2, on the Planner's ruling of
2026-10-10): `unload` always takes its reserved slot, and a drain that has not written
it by the deadline refuses the leave `DescriptorsUnusable`, admin concluding as for no
answer (`weaver-admin-Spec` section 3). The wait for `GateQuiesced` is the drain's, not
one of these legs: a declared `drain-bound` covers it and the turn's finish together,
and with none declared it is unbounded, a force being the recourse (Codex on #109, round
40). A force, sole or joining, skips the drain and the wind-down, so its legs sit inside
that bound, and a coordinator loop that does not answer within them is escalated by
admin (I3).

This crate sends the leave's `snapshot` ask after the last turn, the wind-down's
included, and before it authors `unload`, so the save point
holds every elected event of the run but the `unload` event's own distillate, which is
lifecycle provenance the record keeps and no holding needs, and the next load replays no
tail; the holdings restored at a load therefore never carry the prior run's `unload`
event, and a rebuild through the preload door to the stamp stops before it too, so the
member's restore-equals-rebuild instrument, `a_reloaded_store_equals_a_full_replay`,
stays equal by construction, a `state.write` under an election that does not carry
both its `key` and its `value` excepted until the preload door's contract draws its
floor (`weaver-state-Spec` section 4). **A save point has four legs**, per
`weaver-coordinator-state-contract` section 2:
the ask, carrying its ordinal, counted per residency from 1 (Codex on #94, round 10),
the answer echoing it and naming the finished name and the digest, this crate's
`acknowledge` of that ordinal and that digest, and the member's `finished` answer
echoing the ordinal, on which this crate authors the
`save_point` event, per `weaver-trace-Spec` section 3, the save point by digest and the
position it covers, an event the tee never sends to state under any election, so the
save point and a rebuild to its position hold the same; a save point is never
overwritten, so each answer names a new one. **The answer leg has its own bound**, on
the operator's ruling of 2026-10-08: 120 seconds (`SNAPSHOT_ANSWER_BOUND_MS`), enough for
the member to write a 1 GiB image before it answers. **The `finished` leg has what is left
of the same 120 seconds**, and never less than two, since the member syncs its room and
reads the image back before that answer, which a slow drive makes seconds. The ask and
the small asks keep the two seconds of `ANSWER_BOUND_MS`, `restored` having its own
120 seconds (section 6.1) and a parked ask (`replay`, or `identity` under a diagnostic
binding) the parked bound of 600 seconds. **Where any leg misses, a leave that stayed
graceful does not complete** (S6 x member misses a save-point leg): this crate authors no
`unload`, answers admin `SavePointNotTaken` naming which leg, the answer (a member's
failed write among its causes), the acknowledgement's answer, or the member being dead,
and stays entered at rest with the gate lowered and the run open (S9), so the operator
retries with `save-point` and `unload` or, where the member is dead, forces the unload;
nothing is silent and the dead-peer conversion does not apply to this ask at the leave.
A leave forced at the miss, by `weaver-admin-Spec` section 3's definition (directed forced, joined, a declared bound passing, or a dead gate or SPU), comes down
without the save point, as the forced leave
above states. **The seam
stays alive across the miss**: a missed answer or finished leg retires nothing, and before
its next ask the seam drains, without blocking, whatever lines or part of one the member
sent late, discarding them and saying so in one diagnostic line with the count, the
resync for every ask; a part of a line read inside the missed wait is held for that
drain, and a drain that ends inside a line discards the rest of it through its newline
when it arrives, before any line is read, unless what arrives parses whole: every frame
is one JSON object on one line, and a proper suffix of an object's text ends inside a
string or on a closer it never opened, so a line that parses is no remainder and a part
never finished costs no answer. A line that parsed here anyway is judged as any line, a
snapshot-protocol frame of another ask dropped by its number or kind and anything else
missing the ask it lands in (#140); **and a late answer is dropped by its number**: the retry's ask
carries the next ordinal, and an answer of either kind, the `snapshot` answer or the
`finished` answer, that arrives past the drain carrying the ordinal of an ask before is
dropped and said while the wait goes on inside the bound, so a
member whose every snapshot outruns the bound never leaves the retry one answer behind,
which a longer bound would not close, the race being one of order and not of time.
**A snapshot-protocol frame is never another ask's answer**: one that lands past the
drain while any other ask is awaited, `recall`, `grants`, `shape`, `identity`, `replay`,
`restored`, `read`, `query`, `filtered` or `behind`, is dropped and said and the wait
goes on
inside that ask's own bound, so a late save-point frame never misses the next ask and
never retires the seam. A late `filtered` answer is dropped the same way (section 4).
Only a line that is neither the awaited answer nor such a frame misses it. A
late finished answer's file stands in the room unrecorded and is published as recovered
at the next publication, the leave's at the latest. A missed write, the ask itself unsent, is the dead peer as every send failure is.
**A save point on demand
is the `SavePoint` directive's**, admin's `save-point` verb over the coordination
channel: at rest, the same four legs, the same event, and the answer `SavePointTaken`
naming the digest, the finished name, the position covered and the trace position of
the event, its own run and sequence, since after a restore the covered position is the
prior run's until a distillate lands and the event is this run's, which admin's
manifest records; while a turn runs it refuses
`ActivityNotAtRest`, as `Stop` would not, because a save point of a turn in flight would
hold half of it. **No save point is taken after the tee was lost** (the operator's
ruling of 2026-10-08 on #99): the tee detaches silently on a stalled or broken seam, and
the recorder marks it lost; the seam, a clone of the same socket, may still answer, but
the holdings stopped growing at the detach, so the save point refuses
`SavePointNotTaken` naming the member dead, the clean unload with it, and a force ends
the run with the reset recorded. **A run that takes no save point refuses the demand `OutOfOrder`**: a
diagnostic binding, or a serving run with no member seam, has no member to ask, and
`SavePointNotTaken` naming the member dead would report a healthy member dead. The `Left` answer names the leave's save point the same way, so admin
publishes it at once with its trace position. **The live
`restore` ask is retired** (the operator's ruling of 2026-10-08 on #99): a restore is a
reload of state, made only at a load through the save point admin hands the member at
spawn, and this crate sends no `restore` ask. The live restore belongs to A5, with the
decode seam's `Reopen`: the decode seam has no close or reopen today, its directives
being `Open`, `AppendAndGenerate`, `ReFeed`, `Cancel`, `Flush` and `Elide`, and the flush, the
reopen on a differing prefix and the rebuild of the prefix alone (the operator's
clarification of 2026-10-06, #1) are that act's to charter.

### 6.1 The decode surface, chartered

**This subsection closes what section 6 deferred and section 9's first election
named**, the exchanges, sessions, sampling, and the flush call, per the operator's
direction of 2026-08-11 that the harness half of the turn is drafted before it is
built. What it charters is the granted surface and the seam's mechanics, never the
loop that composes them, which stays the builder's.

**The session opens at the enter fan-out and not at the first turn**, per the operator's
ruling of 2026-08-11 answering the handoff's first question. Loop 0 opens the decode
session as the last step of standing the interior up, after the SPU's admit confirms
residency, so the surface loop 0 grants at loaded-and-idle is already a session at rest.
The identity material the open carries has one source under every binding that opens a session, the state
member, on the operator's ruling of 2026-10-06 (#1) that the system prompt is state,
which supersedes the ruling of 2026-10-02 on #58's fifth question that the prompt file
was authoritative. **Under a serving binding the enter asks the member for `identity`**,
the ask of `weaver-coordinator-state-contract` section 2, after `restored` and before the
open, and the open seats the answer: the turnless `message.system` events of the newest
run the restored holdings carry, in order and with their boundaries, byte for byte,
which is the prompt the last `Seeding` run entered, carried by the save point the load
restored. An empty answer is an agent not yet seeded, which opens with no prefix, its
turns led by the loop's own prompt (`Loops/basic-inference-loop.md` section 6), until
admin's `install-state` enters one, per the `Seeding` clause below. **A serving load
with no member elected asks nothing and seats nothing**: a store of `none` is the
operator's election that nothing holds state across loads, the prompt included, so such
an agent has no system prompt, `install-state` refusing an agent with no member
(`weaver-admin-Spec` section 4). The load with no state member stands only until `none` retires
(`weaver-types-Spec` section 2). The declaration carries no identity and the enter
no prompt, per `weaver-types-Spec` sections 2 and 4, so this crate holds no file, no
path and no handle into the territory's declaration or draft. **The load writes none of
the text it seats to the record**, on the operator's ruling of 2026-10-06 (later, #1)
that a session's trace and the state it loaded from are not tied together once the agent
is unloaded: the `load` event's lineage names the save point the session started from,
the `recall` of the identity ask names the events the member handed back for seating
and, since the operator's ruling of 2026-11-18 (#617), the digest of each message
seated, and the prompt's text is on the trace where it was entered, in its `Seeding`
run, and nowhere else. This retires the rule of 2026-09-04 that each run's record carries its
own prefix text. A reader of one run reaches the prefix through the save point its
lineage names, which is where the operator says it lives. **The rebuild at a load is the
prefix alone, the member's identity answer. Nothing else is replayed**, on the
operator's clarification of 2026-10-06 (#1): state loads from the save point, the decode
session opens on the seated prefix with its cache clear, and nothing further from the
holdings or the record reaches the model unasked, the rest being the operator's turn by
turn, with recall on demand. **Under a diagnostic binding the identity is the preloaded
store's**, on the operator's ruling of 2026-10-02 on #57's sixth question: the same ask,
once the seam stands and before the open, parked on the driver's seal, and the record's
own `message.system` events seat. **A missed ask under either binding refuses the
enter**, the dead-peer conversion of every other ask notwithstanding: a run whose
bounding cannot be read is not a run with no bounding, so the enter fails closed through
the same after-load failure a refused open uses, per ruling 2 of issue #422. **This is
the one site where the identity's source is read**, and the prefix the open seats comes
from nowhere else. State supplying the identity was the operator's long-range direction,
and this ruling is its first step. The semantic-graph store that sleep-cycle
consolidation keeps current is the memory leg, out of scope per `weaver-agent-PRD`
section 9 and not built here. The run's session identity is the open's `session` in
every case.

**The identity ask's `recall` is the load's record of what it seated**, on the
operator's ruling of 2026-11-18 (#617) that what a load writes names the prompt it
seated, which brings forward in digest form, until the foundation's cutover replaces it,
the boot read of `state-management-foundation-Spec` section 5.3. A reader looking for
the prompt's digest at a load finds it there, in `seated`, per `weaver-trace-Spec`
section 3: one sha256 hex per message the open seats, in seating order, each taken over
the UTF-8 bytes of that message's text blocks joined in order. **A prompt a `Seeding`
run entered is one message of one text block, so its entry is the sha256 of the
prompt's text**, the same value as the `install-state` frame's `sha256`, which the
console holds and can compute for itself. This crate takes the digests from the messages the open is built from, after the answer is parsed and
before the recall is authored, so the record names the bytes seated and not a claim
about them. The digest rides the recall and not the `load` event because the load is
authored before the ask: the member takes the load's distillate before it answers, and
that order stands. **A reader tells nothing seated from a recall lost by the load's
members and the turn that follows.** This reads the serving record: a diagnostic record
carries no `load` and no identity recall, and opens with `replay.opened`
(`weaver-diagnostic-Spec` section 4). Where the `load` event's `state_member` is false,
nothing was asked and nothing seated. Where it is true and a turn follows with no
identity recall before it, the member's answer was empty, an agent not yet seeded: a
recall the recorder would not take latches the record, and a latched record ends service
before the enter is answered (section 4, #116), so no turn follows a lost recall. Where
the recorder still takes the fault, the loss also stands as the
`identity_prefix_unrecorded` fault with the miss `recall-unrecorded`, per
`weaver-trace-Spec` section 3. An agent with nothing seated writes no identity recall,
since only an answered ask that returns events is a recall. **An identity recall without
`seated` is an answer that did not parse into messages** where the enter's `refusal`
follows it: the enter refuses through the after-load failure of a missed ask, recording
the refusal before it answers, and nothing is seated. One with no refusal after it is
from a record older than #617.

**The `Seeding` run enters the prompt**, on the operator's ruling of 2026-12-02 that the
prompt enters state through admin and his answers of the same day: "with no generation",
and "a new prompt replaces the old". Admin's `install-state` verb stands the run
(`weaver-admin-Spec` sections 4 and 6), and its enter, `EnterBinding::Seeding`, carries
the prompt's text and neither a gate instruction nor an SPU instruction
(`weaver-types-Spec` section 4). This crate then, in order: forks no gate, no SPU and no
loop, and opens no decode session; attaches the state tee, as a serving enter attaches
it, before it authors anything, so the prompt reaches state and not the record alone;
asks the member `restored`, as every serving enter where the member stands asks it
(below), the answer naming no lineage since no save point is restored, and never
`identity`, since the run seats nothing; authors `load`; authors the prompt, one
`system` message of the text verbatim, turnless through the identity door, so the record
and the tee carry it, the tee carrying it whole under every election by the turnless
`message.system` floor (`weaver-trace-Spec` section 11); where the enter names entries,
writes them (below); and answers `Ready`. Admin directs the clean leave at once, and the
leave is a serving leave with no turn, no drain and no wind-down: the save point is
taken and the `Left` names it, its `prompt` the text's sha256 and, where the enter named
entries, its `entries` their count and digest, a count of zero included
(`weaver-admin-coordinator-contract` section 3). **The prefix the next load seats is the
member's `identity` answer**, every turnless `message.system` of the newest run that
holds any, so the `Seeding` run's prompt replaces whatever an earlier run held, and it
stands alone, since the run seated nothing first. **The prompt is bounded by the state
seam's answer bound**: an `identity` answer carrying it must fit the one-mebibyte frame
of `weaver-coordinator-state-contract` section 3, which admin judges before it stands the
run and this crate judges again before it authors, refusing the enter before `load`
where it would not fit, or where the text is empty, holds a control character other than
tab, line feed and carriage return, or is past 32768 bytes in its escaped length
(`weaver-types-Spec` section 4.2, #743), so a prompt the next load cannot seat never
enters state. Within the escaped bound the answer bound is not reached, and its check
stands as the seam's own. The run makes no generation, so the record holds the prompt
and no answer to it. **The gate refuses every `system` line**: a request line carrying
`role`, of any value, from any dialer, is a refused turn, the response frame's `refused`
kind naming the role, quoted to at most 256 octets of its JSON rendering (`ECHO_BOUND`,
`weaver-types-Spec` section 4, #504), cut on a character boundary and marked with the
rendering's full length, and the channel stands. No seeding happens on a serving run. A
refused open is a refused enter, returned through the fan-out's after-load failure so
the authored bracket stands for the forced leave of admin's rollback to unwind, the
aggregate naming the decode seam as where the fan-out stopped. **Under a restoring load
the store answers from the save point**, per the operator's rulings of 2026-10-02 on
#58: admin hands the member the save point at spawn, per `weaver-admin-Spec`, the member
holds what it held, and the open carries the identity the member answers and nothing
more, the loop composing each turn's context from the restored state as it composes it
from any held state. The record restore of issue #432, which seated a session's
conversation as prefix and wrote it as `message.restored`, retires with those rulings: a
session branches from a record offline, by a rebuild to a cut that writes a save point,
per `weaver-state-PRD` section 4. **The agent's laid schema rides the enter into the
opener**, on the operator's rulings of 2026-12-11 that the agent owns its schema and
nothing on the agent's side changes it: admin reads the schema file at the inventory and
carries it on the enter in its own sealed memfd, after the sink, the state channel's end
and a state-form install's entries memfd and before the act records' memfd
(`weaver-admin-Spec` section 4, `weaver-admin-coordinator-contract` section 3). Before
`load` this crate judges the enter's byte count, from 1 to 65536, and the memfd's size
by `fstat` before reading it, then its four seals, its count and its sha256 against the
enter's, and bytes that are not UTF-8, since they ride the opener as one JSON string and
the schema grammar admin judged them by never passes such bytes; any that fails refuses
the enter `Malformed` before `load`, as a diagnostic enter naming `schema` does. **It
judges each rule's kind too, as the enter carries it**: the election's `carried` holds
one entry for each kind a `[[rule]]` names (`weaver-admin-Spec` section 4), and an entry
that names no kind of the trace's vocabulary refuses the enter `Malformed` before `load`
(`weaver-trace-Spec` section 3, `state-management-spec-16` TF-RULE). The
parse already judges the kind against the floor's `TRACE_KINDS`, and this is the
backstop where the two lists could part: this crate links both, and a test here pins
`TRACE_KINDS` to the trace's kinds. It parses nothing in the schema's bytes, whose
grammar sits behind the floor's `config` feature, which this crate does not take
(section 1), and carries the
bytes and their sha256 unchanged in the state channel's opener
(`weaver-coordinator-state-contract` section 2), under the serving and the `Seeding` binding
alike, holding no opinion about what it says. `Tee::open` sends that opener blocking,
under a send timeout of ten seconds, before the channel turns nonblocking
(`weaver-trace-Spec` section 11), since the schema grows it by up to 65536 bytes plus
their escapes. A send that fails, times out or returns short shuts the channel down for
both directions (`shutdown(2)`), so every clone of the descriptor, the state seam's
included, meets the end: the member never waits on half an opener and refuses what
reached it as a malformed opener, and the `restored` ask below meets the same end, so
the enter refuses before `load`. The ten seconds are spent inside admin's load bound
(`load-bound-seconds`, `weaver-admin-Spec` section 2, 900 by default), and a load bound
below the opener's timeout is the operator's to avoid. A diagnostic enter names no
schema (`weaver-admin-coordinator-contract` section 3), and its opener carries none. **Every
serving or `Seeding` enter where the member stands asks `restored` before it authors
`load`**, per `weaver-coordinator-state-contract` section 2 on the ruling of 2026-10-02 on
#58's fourth review round, the `Seeding` enter since the rulings of 2026-12-11, so a
named query of the laid schema that does not prove refuses an install as it refuses a
load, a prompt-form or state-form `Seeding` enter naming no lineage and its answer
carrying none, and a tables-form one naming the lineage it restores: the answered stamp,
the save point's digest, run, sequence and last turn, must equal the same four members
of the enter's `Lineage`, or be absent where the enter names none, the other members,
`named_at_restore` and `built_from`, being admin's resolution and never the member's to
answer, and a refusal, a miss, or a disagreement refuses the enter before it authors
`load`, through the fan-out's before-load refusal with the stream still clean, so no
`load` event names state the member did not restore. **The opener hands on the enter's
`land_changes`, and the event names what landed** (`weaver-state-Spec` section 3.1,
`weaver-trace-Spec` section 3): the answer's `changes` goes onto `load` as it came, and
one that stands where the enter asked for no landing refuses the enter the same way. **A
serving load stands only over queries that all prove** (`state-management-spec-15`
VB-QUERIES): where the `restored` answer carries `queries`, a refused row refuses the
enter there too, `ConfigInvalid` naming `queries.<name>`, and otherwise
`load.schema.queries` names each with its digest (`weaver-trace-Spec` section 3). A
`Seeding` run serves no query, so its `load` names none and it does not judge the rows
it restored. **A serving load reads the nine tables, then derives the gate's access
rule, before the raise** (`weaver-coordinator-state-contract` section 2, the `tables`
ask; `state-management-spec-15` VB-TABLES and VB-ROUTE). After `restored` answers, this
crate asks `tables` once. It runs the floor's checks of that Spec's sections 1, 2, 3, 4
and 7 on the rows and digests every `tools` row, and a failure refuses the load before
the raise, naming the table and the row. **It derives the access rule from `routes`**:
every `uid` row's uid into the allowed uids, every `group` row's gid into the allowed
gids, and the agent's own uid denied, and hands it in the raise
(`weaver-coordinator-gate-contract` section 2). A serving load whose schema declares no
`routes`, or whose `routes` holds no row, refuses before the raise, since its gate would
admit no one. So the rule the gate judges is always the routes this load read: a restore
that brings back older routes brings back their rule. A `Seeding` run asks no `tables`
and raises no gate.

**An enter naming a lineage with no member's end refuses the same way** (#99): no member
stands to have restored it and none can be asked, so the enter refuses before `load`
rather than skip the comparison. **The run holds the list of the agent's files that the
answer named**, `files`, the SHA-256 of a list whose format is
`weaver-shell-con-Spec` section 11, or none where the member stood empty. The `load`
event names it where there is one, and every `snapshot` ask of the run carries it, at
the leave and on demand, in a run without a gate too. **The `restored` answer is waited
on for 120 seconds** (`RESTORED_ANSWER_BOUND_MS`, the operator's ruling of 2026-10-08 on
#99): the member judges and seats the save point only after the opener reaches it, up to
the save point's 1 GiB bound, and answers after that, so the two seconds of the small
asks would refuse every load of a large save point. Admin's load bound
(`load-bound-seconds`, 900 by default) spends this wait with the rest of the enter.
**The reset rides the `load` event**: where the enter carries `reset`, beside its
lineage and whether or not a save point stands, resolved by admin from its clean-unload
marker per `weaver-admin-Spec` section 4, this crate copies it onto the `load` event
beside the lineage, per `weaver-trace-Spec` section 3, the prior run and the reason, the
save point reset to being the lineage's or none where the store stands empty, so a
rebuild from the record honours it, per `weaver-trace-PRD`. **Each enter ask that
returns events reaches the record as a `recall` before the open is built from it**, as
of 2026-09-26 per `weaver-trace-Spec` section 3, a recall the recorder will not take
being named in an `identity_prefix_unrecorded` fault rather than refusing the enter.
**The `restored` ask is not one**: it returns a stamp or a refusal and no event, and it
is answered before `load`, so it is recorded by the `load` event's lineage it confirms
and never as a `recall`. **Under a diagnostic binding the enter records nothing**, its
asks being setup the diagnostic record does not carry as it carries no load and no
prefix: that record opens with `replay.opened`, and the ask that feeds the model is the
replay port's. **A restoring run numbers its turns from one**, on the operator's ruling
of 2026-10-02 on
#59: a restore from a save point is a new branch and so a new run, and a turn key counts
within its run and restarts with the next, per `weaver-gate-world-contract` section 2.
The save point's last turn stays on the record as a fact of the lineage and numbers
nothing. The derived seeds of `weaver-spu-Spec` section 8.5, which fix a generation's
stream from the declared seed, the turn's reference, and the generation's key in its
turn (the decode ask's tag and its round, or for a record whose `sampling` block names
no `seed_rule`, the generation ordinal), take no run reference. A restoring run's turn
keys restart at one, so its generation keyed as one of the earlier run's was, under the
same declared seed, draws the stream that generation drew. **Where the door stands the
enter's identity ask waits on the driver's seal**, under the parked ask's bound rather
than the two seconds a member answering from holdings at rest takes, per
`weaver-coordinator-state-contract` section 2 and `weaver-state-Spec` section 4, and one
typed line on standard error names what is waited on and for how long before the ask is
written, so an operator who has not started the driver reads why the load stands still.
The door stands only under a diagnostic binding, the preload being that binding's alone,
and a short bound would refuse the enter unless the driver had sealed inside it, the
identity ask's miss being one of the two the dead-peer clause does not convert. **A
diagnostic enter therefore waits on the driver as its replay does and refuses without
one after the bound**, and the answer it opens on is the record's own. **The instrument
is perturbation, on the ordinal**: the first turn of a restoring run is numbered one,
watched to fail when the ordinal is taken from the lineage's last turn.

```graph
node: harness-restoring-run-numbers-turns-from-one
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-restoring-run-numbers-turns-from-one
```

**The column ask is written where and only where the binding is diagnostic
and the readout is elected**, per `weaver-spu-PRD` section 13.7's cadence
election and the decode contract's supplies clause, and the discipline that
a serving coordinator loop never writes it is this crate's own, watched here as that
clause named owed. The derivation reads the two facts the enter already
holds - the binding's kind and the instruction's readout election - and a
diagnostic load without the election asks nothing, the ask having no tap
to continue and the registry's second arm waiting for it. Perturbation:
derive the ask from the election alone and the serving combination writes
it. Watched under exactly that change.

```graph
node: harness-serving-writes-no-column-ask
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-serving-writes-no-column-ask
```

**The turn is loop 0's machinery, granted, and loop 1 supplies the delta and
receives the outcome.** The granted surface offers a turn call: loop 1 hands the
turn's delta as canonical messages and receives back what the generation produced,
the emission and its finish and the parse's report of any call it could not recover,
and loop 1 authors nothing. Loop 0 drives the
append-and-generate exchange, consumes the token stream, reads the close, and
authors the record, which is the sole-writer property held where the turn runs
rather than only where the load event is written. This is the custody model of
`weaver-coordinator-PRD` section 5: loop 1 is the reasoning that supplies intent, loop 0 is
the clerk that authors what happened, and the blade of section 6 is why the split
falls here, a loop 1 that authored its own events reaching the trace by a route no
seat granted. **The election flagged for the operator: the turn call authors
internally rather than handing loop 1 a lower surface it authors over.** The ground
is the blade and the sole-writer rule pulling the same direction, and the cost is
that a loop wanting an unauthored generation has none, which no chartered loop wants
and the tool workflow may reopen.

**The turn call sends the sampling set with every generation**, per `weaver-spu-Spec`
section 8 and the operator's ruling of 2026-11-11 that the turn call carries the values
and the trace records them per event. Loop 0 reads the six defaults once, at the enter,
from the instruction's `decoder.tunable_values`: `temperature`, `top-k`, `top-p`,
`repetition-penalty`, `repetition-window` and `seed`. It takes them out of the map and
forwards the rest, so no sampling value reaches the SPU at admit
(`weaver-coordinator-spu-contract` section 2). The bound it sends is the session's ceiling,
which the Open answer states as `generation_limit`. Loop 1 supplies no value in this
act. A value the world sends with a turn through the gate, or one a loop chooses, is a
later act, and each feeds this carrier.

**Under a serving binding the reader refuses a declaration that every generation would
refuse.** A missing name, or a value outside its range in `weaver-spu-Spec` section 8,
refuses the enter as `ConfigInvalid` on `tunable-values.<name>`. The refusal comes
before the SPU's admit is written, so a mistake in the declaration costs no device work.
Where the field is elected, a `top-k` above the field's depth, or zero, refuses as
`ConfigInvalid` on `spu-instruction.decoder.field-election.depth`, the field the SPU's
admit named before the carrier, with one typed line on standard error naming both
numbers (`weaver-spu-Spec` section 7.5). The SPU judges every value a generation carries
again and refuses with `SamplingOutOfRange` or `FieldBelowCutoff`. The reader's refusal
is the early one, and the SPU's is the one that binds.

**Every generation of a decode carries the same set, its tool rounds included**, the
load's set with the decode's own override, where its `sampling` names one
(`weaver-coordinator-loop-contract` section 2.2). **The decode's `adapter` runs for each of its
generations alike**: `null` is the load's adapter, or the base where it declares none,
and a name is a declared adapter, which the decode seam carries to the SPU, an
undeclared one refused there and reaching the loop as a `"refused"` halt. Until the
SPU holds a declared set and switches per generation (`weaver-coordinator-loop-contract`
section 2.2, the adapter amendment's ADP-7), only `null` decodes. The load's set is read once per residency and does not change within it, so two
generations of one decode differ only in the `generation_seed` the SPU derives and the
`round` it is keyed to (`weaver-spu-Spec` section 8.5). **Under a diagnostic binding each
re-feed carries the values its recorded generation ran under**: the six members of the
recorded `model.request`'s `sampling` block, which input identity has already required
whole (`Loops/diagnostic-replay-loop.md` section 3), and `draw`, that block's `tag` and
`round`, where it names `seed_rule` 2. It carries that generation's recorded
`input_tokens` as recorded and never recomputed, by which the SPU reads the markers in
the recorded string (`weaver-spu-Spec` section 4.6). The reader requires none of the six
there and uses none that it finds. Where the field is elected, input identity judges
each recorded `top_k` against its depth and refuses the source naming both, before any
re-feed. **The instruments are perturbation**, each watched to fail under its change: a
tool round sent with a set that differs from the turn's first generation, a re-feed sent
with the declaration's defaults in place of the recorded block, one sent with an empty
input list in place of the recorded one, an admit that forwards a sampling name, and an
input identity that passes a recorded `top_k` above the field's
depth.

```graph
node: harness-every-generation-carries-the-turn-set
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-every-generation-carries-the-turn-set
```

```graph
node: harness-refeed-carries-the-recorded-set
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-refeed-carries-the-recorded-set
```

```graph
node: harness-admit-forwards-no-sampling-name
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-admit-forwards-no-sampling-name
```

**The three model events are authored across the turn, at the submit call where
conformance is checked.** `model.request` carries the turn's rendered contribution
the answer's close splices, the delta per the ruling of 2026-08-12, the full
effective context being the accumulation the record determines. `model.output`
carries the emission verbatim, its finish, and the generation's two session
counts, the resident and the capacity this crate already reads at the same
close to answer the seat's fullness port, so the record and the loop take
one reading rather than two, and
`model.measurement` carries the measurement the close splices, each event the
coordinator loop authoring what the SPU rendered, the organ owning the content and the
trace owning the boxes per the custody model. **A fourth model event authors per
decode position where the field election stands**, as of 2026-08-21:
each `Field` intermediate of the decode seam becomes one `model.field`
event, authored as it arrives rather than accumulated, because
accumulating a generation's worth would hold megabytes to write them at
a close that has other work. It is shaped rather than spliced, per
`weaver-trace-Spec` section 3, its members being plain values this crate
holds typed on the way through.

**An unrecovered call is authored at the same answer, as `model.unrecovered_call`**, on
the operator's ruling of 2026-10-13 on #31: one event per entry of the answer's
`unrecovered` member, `weaver-types-Spec` section 4.4, in its order, rendered into the
event's spliced payload after `model.output` and before the turn's `message.assistant`,
per `weaver-trace-Spec` section 3. The assistant message is the answer's `content` as
it stands, so a fragment the parse could not recover reaches the conversation as its
`UnrecoveredCall` block, marked and as written, and never as an empty turn or as prose.
The turn call hands loop 1 the report beside the emission and its finish, so a loop
sees what the parse refused without parsing. **What the loop does about it is a loop
operation and never the SPU's**: a regeneration, a stop, or another remediation is
designed under state management (#1), on the operator's ruling of 2026-10-13, and until
that act the turn closes as it does today, with the kind and the marked message on the
record, so nothing operates past an unrecovered call unmarked.

**The load event carries the elections the enter declared**, each named individually,
per `weaver-trace-PRD` section 3.1. The coordinator loop is the party that knows them,
and they arrive by two routes rather than one: the readout, the field, and the surprisal
ride the SPU instruction, and **the tee's election arrives beside it on the enter
payload**, a sibling of the instruction rather than a member of it, per
`weaver-types-Spec` section 4. The coordinator loop authors the bracket from both, so
the record's declaration of its own posture still costs one read of what it already
holds. **The tee's election joined that declaration 2026-08-25**, per
`weaver-trace-Spec` section 3, and this clause named three elections and one route until
then. The rendered contribution and the measurement splice into their own boxes, one
member per box per the streaming ruling, and the coordinator loop checks each spliced
member's conformance to its event's accepting shape at the author call, the price the
splice's opacity is paid at. **Two members of that declaration are not elections and
arrive by a third route**, as of 2026-09-03: the composer's identity is handed to
`serve` by the binary that runs it, and a serving run's load carries beside it the wire
file and digest its enter names. Whether the state member stands is the presence of its
end on the enter, which this crate receives and no one else does. Neither is read from
the deployment, so the record cannot disagree with what ran. A third member that is not
an election joins on 2026-09-04: the declaration's digest, which admin computed at the
inventory and the enter carries, so the record names what the run was built from without
this crate reading a file, per issue #435. The load's cause joins as of 2026-10-03 (#50)
by the same route, copied from the enter, per `weaver-trace-Spec` section 3, which this
crate copies and does not compute. **No prompt digest joins them**, on the operator's
ruling of 2026-10-06 (#1): the prompt is state, and the record of it is the turnless
`message.system` event the `Seeding` run authors, the `recall` of the identity ask at
each load, and the lineage the `load` event names. **The seated prompt's digest is the
identity recall's `seated`**, on the operator's ruling of 2026-11-18 (#617), and not a
member of this declaration: every member here is copied from the enter before the member
is asked what to seat, and the digest is this crate's own, taken from the bytes the open
seats, per section 6.1.

**The `Seeding` run's prompt is authored through the identity door, one turnless
`message.system` of the enter's text**, per section 6.1 and `weaver-trace-PRD` section
5, so the record and the tee carry the prompt where it entered. **A load authors no prefix**, on the operator's ruling of 2026-10-06 (later, #1) that a session's trace and the state it loaded from are not tied together once the agent is unloaded: what it seats it was
handed by the member, the `recall` names that answer by its events' identities and the
digests of the messages seated (#617), and the prompt's text stands on the trace in its
`Seeding` run and in the save point the
load's lineage names. The event carries no turn, a prefix preceding every turn of every
residency that seats it.

**The door is `author_identity` and not `author_message`.** The message door takes a
turn key and applies the licensing rule to it, so admitting a turnless message there
would put a path with no turn inside the door every turn message uses. The second door
authors the same kind with the turn member absent, applies the same licensing rule to
the message itself, and refuses every role but system, because the only thing it exists
to write is a prefix. **A role reaching it that is not system is a defect in its
caller rather than a message to record**, and it refuses on the same reasoning the
tool-result door refuses in the message door: a door that writes what it was not built
for launders a bad line into a record that looks well formed. **It judges the four rules
of `weaver-types-Spec` section 5 itself**, the role, each block's licence, a message
carrying nothing and a text block carrying no text, in the `Seeding` run that writes the
prompt: an empty prefix is the empty turn by another route. **The system-only
rule has no exception**: the record restore of issue #432, which wrote a restored
conversation through this door as `message.restored`, retires with the operator's
rulings of 2026-10-02 on #58, and a restoring load seats the identity alone, per section
6.1, where the `load` event's lineage records where its state came from.

```graph
node: harness-identity-door-writes-system-only
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-identity-door-writes-system-only
```

**A `Seeding` run writes the install's named entries**, on the operator's ruling of
2026-12-10, whose pick on the hub reads "Admin's seed writes each entry as a write event
in its one run and publishes the save point" (`weaver-admin-Spec` section 4). Where the
enter names entries, it carries a sealed memfd holding their canonical form as its third
`SCM_RIGHTS` descriptor, after the sink and the state channel's end, the laid schema's
memfd and the act records' following it, and names its digest and count
(`weaver-admin-coordinator-contract` section 3).
**Before `load`**, this crate refuses a `count` above 8192 and a memfd past 67108864
bytes by its `fstat` before reading it, the bounds of an install in a series
(`weaver-admin-Spec` section 4.1), which hold every one-frame install's with room. It
then reads the memfd whole, judges that its seals stand, that its
bytes digest to the enter's `sha256`, and that they parse as the canonical form with the
enter's count of entries, each within the write's grammar and bounds
(`weaver-coordinator-loop-contract` section 2.2). Under the `Seeding` binding this crate
receives its recorder with turnless writes admitted (`weaver-trace-Spec` section 5), and
under every other binding refused. Any of these that fails refuses the enter
before `load`, as a prompt out of its bounds does, and nothing is authored. **After the
prompt's `message.system`**, for each entry in order, this crate authors one turnless
`state.write` with the entry's `key` and `value`, the value's spelling as the canonical
form holds it, and then asks the member a `read` of that key (`weaver-coordinator-state-contract`
section 2). The read must answer `found` true, the value spelled exactly as written, and
`written` naming this run and that `state.write`'s sequence. Only then is the next entry
written. **The read drains the tee's socket between writes**: the member answers asks
after every distillate before them, so no burst of entries can fill the send buffer and
lose the tee (`weaver-coordinator-loop-contract` section 2.2, the burst limit). The read is a
seam ask this crate makes for its own pacing and authors no event: each write already
stands on the record, and the save point carries it. A read that answers otherwise, or
`null`, or not at all within the serving ask's bound, refuses the enter after `load` and
before `Ready`, as the door's refusal does (below), and admin rolls the run back, the
seeding run publishing no save point. An install's writes open no turn, and none of
them reaches a loop: the run forks none. **An entry whose key names a declared table is written the same way**,
on the operator's rulings of 2026-12-11 that Install state sends each table as one
entry: one turnless `state.write` whose value is that table's rows, then its read,
unchanged in shape. A table that crosses as parts, on the operator's ruling of
2026-12-14, is one such write and read per part, in the entries' order, and the
coordinator loop tells no part from any other entry. An install in a series is the same
writes and reads, one of each per entry and at most 8192 of them, inside the one
enter and its bound, and the coordinator loop tells no frame from another: it reads one
canonical form. The member lands the rows in that table in the write's own
transaction (`weaver-state-Spec` section 4), so a row the table refuses leaves the read
without the write, which refuses the enter after `load` as any read that answers
otherwise does.

| State | Event | Next | Note |
| --- | --- | --- | --- |
| E0, enter received | the memfd's seals, digest, count and grammar judge | E1 | nothing authored yet |
| E0 | any of them fails | refused before `load` | nothing on the record |
| E1, `load` and the prompt authored | entries remain | W(k), entry k written | one turnless `state.write` |
| E1 | no entry remains | R, `Ready` | a prompt-form install passes straight through |
| W(k) | the read answers the value written, under this run and the write's sequence | W(k+1), or R after the last | the next write only now |
| W(k) | the read answers otherwise, `null`, or late | refused after `load` | rolled back, the seeding run publishing no save point |
| W(k) | the recorder refuses the `state.write` | refused after `load` | as an unrecordable event |

**A tables-form `Seeding` run clears, then writes, the nine tables**
(`weaver-admin-coordinator-contract` section 3, `weaver-admin-operator-contract` section
8.18). Its enter names the lineage the member restores and carries no prompt, so no
`message.system` is authored and the restored prompt stays. An enter of this form naming
no lineage or no entries refuses `Malformed` before `load`, and so does one whose
entries' keys name tables other than the nine or `routes` alone, either with or without
`queries`, a key being a table's
name or one of its parts (`tools.2`, by the floor's `table_part`) and any other key
refusing: admin judged them against the laid schema, which this crate does not parse,
and the recorder admits no other clear. **After `load` it asks `identity` once**, under
the serving ask's bound, and holds the digest of each message the answer carries as the
run's prompt, recording no `recall` since it seats nothing, so its `Left` names the
prompt the restored save point holds; a missed ask refuses the enter after `load`
`DescriptorsUnusable`. Then, before the first write, this crate authors one turnless
`state.clear` naming the nine in their order where the entries name the nine, or
`routes` alone where they name `routes` alone, which are the tables the laid schema
declares among the nine, and then `queries` where they name it. Its recorder admits it
under this form alone
(`weaver-trace-Spec` section 5). Then each table is written as an entry, as above. **The
read-back accepts only this run's own write**: `written` must name this run and that
`state.write`'s sequence, so a restored event of the same key and value never satisfies
it. A read naming another write refuses the enter after `load` as any read that answers
otherwise does.

**A `Seeding` run that wrote `queries`, in the state form or the tables form, asks
`restored` once more after the last entry's read**, and before it answers `Ready`. The
member proved the rows as they landed, and the answer names the first that does not
prove. That refuses the enter after `load`, `ConfigInvalid` naming `queries.<name>`, and
a missed answer refuses it `DescriptorsUnusable`. So the run publishes no save point
over a row that does not prove.

Invariants: no `state.write` is authored before the memfd judges, and at most one stands
unread at the member at any time; `Ready` follows the last entry's read and never comes
before it; the entries are written in the canonical form's order and nowhere else; the
`Left` reports `entries` wherever the enter named them, a count of zero included, and
only once every one read back.

**A serving or `Seeding` run records admin's queued acts first**, on the operator's word
of 2026-12-11 that every admin act on an agent writes a timed record to that agent's
trace (`weaver-trace-Spec` section 3, `weaver-admin-Spec` section 8). Where the enter names
`acts`, it carries their sealed memfd as its last `SCM_RIGHTS` descriptor, after the
sink, the state channel's end, a state-form install's entries memfd and the laid
schema's memfd, and names its digest and count (`weaver-admin-coordinator-contract` section
3). **Before `load`**, this crate refuses a `count` of 0 or above 256 and a memfd past
1,048,832 bytes by its `fstat` before reading it, then reads the memfd whole and judges
its seals, its digest, its count, and each record by the floor's `AdminActRecord`
judgment (`weaver-types-Spec` section 4.2), as it judges an install's entries, and any
failure refuses the enter before `load` with nothing authored. **Directly after
`load`**, before the identity door, an install's `message.system` or anything else, it
authors one turnless `admin.act` per record in the memfd's order, `subsystem` `admin`
and `causal_parent` the `load`'s sequence, each record's payload the floor type's own
rendering of the parsed record, never the memfd's bytes. The recorder never refuses a record the judgment passed,
since the judgment holds the recorder's bound and this crate authors each turnless, so a
recorder's refusal here is a defect, refused after `load` as any unrecordable event is. **This crate answers `Ready` only once the
writer's committed boundary has reached the last record's sequence** (`weaver-trace-Spec`
section 6), so admin's removal of the records on `Ready` never loses one still in the
writer's queue. **No act record's submit waits on the writer's queue**: they are
submitted while the queue holds at most `load`, so at most 257 records stand queued, and
the composition root constructs the writer with a depth that leaves more than 257 below
its `unload` reserve (`weaver-trace-Spec` section 6). **The wait is bounded**: directly
after the last act record, before the identity door, an install's `message.system` or
anything else, this crate calls the writer's `drain_by` with a deadline 10 seconds after
that record's submit. Where it answers
`Expired`, the sink has stopped taking writes, and the enter is refused after `load` and
before `Ready` with `DescriptorsUnusable`, the sink being the descriptor that did not take
them. Admin then rolls the run back as for any refusal after `load`, and keeps the
records queued for the next enter. **No rollback `Leave` meets this drain**: admin directs
nothing on the channel until the enter answers, so the rollback comes after the refusal,
and its leave drains under its own shared deadline (section 6). These records reach no loop and open no turn,
and no `admin.act` is authored anywhere else in a run. A diagnostic enter naming `acts` is
refused before anything.

**A diagnostic enter that names `replay` feeds the stream it was handed**
(`weaver-admin-operator-contract` section 8.21, `weaver-admin-coordinator-contract`
section 3). This crate judges the memfd's seals, size and digest and then the stream, by
the floor's `read_replay_stream`, before it authors anything, and refuses `Malformed`
where any fails. It holds the events for the run's one replay. **No state member stands,
and none is asked**: the open seats the prompt from the stream, the `message.system`
lines of no turn of the newest run that has any, which is the member's own rule
(`weaver-coordinator-state-contract` section 2), and the replay port answers the held
events, so no `recall` is authored. `show` reads the replay's place from this crate:
`done` rises when a turn was fed whole and nothing in it differed, and `outcome` is what
`replay.closed` recorded, or `stopped` where the pass ended without one.

**A serving enter whose `replay` plays on is fed before it serves**
(`weaver-admin-operator-contract` section 8.21.1, on the operator's rulings of
2026-12-30). What differs from a load, in its order:

1. **Both streams are judged** before anything is authored: the turns' stream as above,
   under the session that its own opener names, which is not the enter's, and after it the
   state's by the floor's `read_state_stream`, which must answer what `go_on` says of it.
   The enter's session is the source's.
2. **The state at the cut is landed.** The opener of the tee asks for no changes file.
   The coordinator loop announces the source's lines, sends them, and then asks
   `restored` (`weaver-coordinator-state-contract` section 2). The answer must name the
   source's run and the last line's number, and may count fewer lines than were sent,
   since a line that the schema refuses lands nowhere. `load` names what it answered.
3. **The prompt that the state seats is the one in the stream**, by the digests of the
   newest seeding, or the enter refuses `Malformed` before an engine is forked.
4. **`Ready` is answered with no gate and no loop standing.** The turns are numbered from
   the cut, so the first new one is `through` + 1.
5. **The turns are fed** by the walk of `Loops/diagnostic-replay-loop.md`, the serve
   loop's first act. This crate records none of what the walk tells it but one line,
   `replay.fed`, at an end that the walk itself reached. The fullness of each re-fed
   generation is the one that the loop's first question about its room reads.
6. **The doors stand**, by the enter's own last arm, the gate and then the loop, where the
   feeding is certified and no leave is held.

**To the loop, the run is the source's conversation gone on.** `first_turn` answers
`false` where a turn was fed, though this run holds no message yet. `recall` hands the
loop the source's turns under this run's name, since a loop takes another run's turns
for another conversation, and an older run's stay under their own. The `recall` event
names the run that wrote each line. The `loop.ask` beside it holds what the loop got.

| The run is | Event | What this crate does |
|---|---|---|
| Feeding | Every token came out again | `replay.fed`, then the doors. Serving |
| Feeding | One did not, or the stream is not what stands here | `replay.fed` with that outcome. Shut |
| Feeding | The engine refuses or faults, at a re-feed or at a cut of the source's | That record alone, under no turn. Shut |
| Feeding | The engine dies | The death as at any time. Shut, and a leave is forced |
| Feeding | `Observe` | `Active`, with `replay` at the turns done and no outcome |
| Feeding | `Leave`, `Stop` | One `Cancel` to the re-feed under way, and none to a cut. No `replay.fed`, whatever the last answer was. The leave is then carried out, and a stop is answered `AtRest`. Shut |
| Feeding | No answer of the engine's 60 seconds after that | A leave goes on forced. A stop ends service |
| Feeding | Any other directive | `OutOfOrder`, or `NotHeld` to one that names a held turn |
| Doors | One does not stand | Its refusal, recorded as an enter's. Shut |
| Shut | `Observe`, `Leave` | The outcome, and the leave. No line is served |
| Serving | A line | A turn. After the `turn.started` of the first, `replay.changed`, where the ask named a digest |

**The invariants.** A gate stands only after `certified`. A record that failed ends
service, as in every run. **No save point is taken**, at a leave or at `SavePoint`, which
is refused `OutOfOrder`; no wind-down turn runs; and `Left` says that no state is kept.
A graceful leave of a run that is not serving is not forced for the gate it never had.

**The instruments** are in `src/lifecycle/feed_tests.rs`, against a stand-in engine that
draws, differs, refuses, faults, dies or is deaf by the token it is fed. **A test has no
cgroup scope of the worker's own**, so there the doors refuse, and the turn after them is
served over a gate that the test stands.

**The door's refusal in a `Seeding` run is the enter's refusal**, naming the rule, per
section 6.1, after `load` and before `Ready`: admin rolls the run back and publishes
nothing, so no state holds a prompt the record cannot show. The
`identity_prefix_unrecorded` fault of `weaver-coordinator-PRD` section 5 keeps its one case,
the enter's `recall` the recorder would not take, per `weaver-trace-Spec` section 3; the
load authors no prefix since the operator's ruling of 2026-10-06 (later, #1) that a session's trace and the state it loaded from are not tied together once the agent is unloaded, so the hole that case once named at a
load, a prefix seated into the decode context with no event to show it, no longer exists
there.

**The stop is heard mid-stream by `poll`, which is why it joined the surface.**
While a generation streams token by token, loop 0 waits against two descriptors at
once, the decode channel for the next token and the coordination listener for an
operator who dials to stop. `poll` sleeps against both and wakes on the first
ready, the token read staying the blocking read it is and the service staying serial
with one turn in flight, per section 2.4's election. A coordination dial arriving
mid-stream is accepted and credential-checked at the accept as every dial is, and
its directive is read without wedging the turn: the accepted connection is itself
polled before its read, so a dialer that connects and then delays or sends nothing
cannot hold the streaming turn hostage, and a hangup or an error on it closes the
connection and returns the loop to the stream rather than blocking on a peer that
left. The stop it carries cancels the turn at the decode seam, the outstanding
generation answering with its partial output marked stopped and the tokens already
streamed standing in the close, and the stop then
answered on the coordination seam with the turn's fate, the announce-after-record
discipline placing the turn-close event before the answer. **The election flagged
for the operator: the stop multiplexes by polling the decode channel against the
coordination listener, rather than by a second thread or a runtime.** The ground is
section 2.4's `poll` election and the streaming ruling's rejection of the timed
rotation, and the no-runtime rule of section 1 stands, which closes section 9's
executor election in the negative rather than leaving it open: the streaming path
is served by `poll` and a serial loop, and no runtime enters.

```graph
node: harness-session-opens-at-enter
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-session-opens-at-enter

node: harness-turn-authors-the-model-events
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-turn-authors-the-model-events

node: harness-stop-polled-during-the-stream
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-stop-polled-during-the-stream
```

### 6.1.1 Diagnostic setup rollback (DIAGNOSTIC-SETUP-ROLLBACK)

This rule covers a Diagnostic Enter after the worker has adopted its sink and
state end, before it commits the Ready aggregate. Serving uses its own Enter
window. Ready commits when all elected arms have confirmed and the worker
selects the Ready outcome; delayed delivery does not undo that already established
outcome. The admin invocation lock still permits only the load's own rollback
in S1; this rule adds no operator verb or pre-Ready Stop.

Every wait in this setup hears the original lifecycle peer and the authenticated
listener: the state identity answer, SPU Admit, decode Open and elected classifier
readiness. Partial messages, pending answers and the exact Enter exchange remain
owned. Peer loss retires delivery alone. A silent new peer or a blocked answer
cannot prevent the setup owner from hearing rollback or its current deadline.
An Observe that reaches the worker during setup answers InTransition. This also
holds after an Enter refusal while partial Diagnostic resources remain held for
rollback: refusal custody is not a ready Idle run. SavePoint, Stop and other
directives refuse OutOfOrder, except a forced Leave with rollback true. The
before-load refusal that retained no run still returns to BeforeEnter and its
existing Unloaded observation. Recorder failure still bars a successful answer.

Accepting that rollback before Ready commits ends setup continuation. No further
child is forked, no new identity/Open/classifier work starts and no replay grant
is issued. The original Enter closes with NoResidency on its original exchange:
here that code means the Diagnostic aggregate was withdrawn by rollback, not
that a partially loaded device was observed empty. An earlier established Enter
refusal retains its exact code instead. An Enter reply already committed is not
replaced; a rollback after Ready follows the existing entered-run rule.

The worker retains the rollback's peer, exchange and cause and starts the
existing 150-second leave interval at its acceptance, no shell-con standing under a
Diagnostic binding. The interval includes setup
settlement, release, reap, record drain and reply delivery; entering another
phase or receiving traffic never renews it. It changes neither admin's bounds
nor escalation and run-end duties (admin Spec section 3, S1 rollback).

| State | Event | Required continuation |
| --- | --- | --- |
| Setup, no rollback accepted | An arm confirms or refuses | Continue setup or retain the exact Enter refusal under the existing aggregate rule; Ready requires every elected arm. |
| Refused setup, partial run held | Observe, SavePoint or Stop | Answer InTransition to Observe and OutOfOrder to SavePoint/Stop; retain the exact established Enter refusal and await rollback, never replay. |
| Setup, before Ready commits | Forced rollback Leave accepted | Retain both exchanges, retire setup continuation and admit the original Enter refusal above. Enter reply backpressure cannot delay cleanup. |
| Rollback, identity ask pending | Any partial or late identity answer | Close the state ask end and retain no new identity work; no SPU fork follows. |
| Rollback, Admit not completely sent | Its child exists | Close the child's ends and reap under the retained deadline; send neither a partial retry nor Release before a completed Admit. |
| Rollback, Admit completely sent and unanswered | Matching Admit terminal arrives | Drain it without Open or Ready. Only its own opener, ordinal, Close position and Admitted/refusal payload settle Admit. Then close decode and release a confirmed residency. A refused or lost Admit closes its ends and reaps the child without inventing a confirmation or sending Release. |
| Rollback, Admit still pending | Original rollback deadline expires | Close its ends, end and reap the owned child through existing failure cleanup. Never send Release ahead of Admit or report a release confirmation. |
| Rollback, Open or classifier readiness pending | Rollback owns the work | Close the corresponding work channel, retain the child and release/reap under the same deadline. Open receives no turn-scoped Cancel and no replacement Open. |
| Rollback, settlement complete | All owned resources released and record drain succeeds within the deadline | Answer the retained rollback Left with forced true, no_state true and no save point, then finish the worker. |
| Any rollback phase | Deadline or cleanup failure prevents that completion | Preserve the failure and use existing failed-run termination; answer no successful Left. Admin still owns escalation and containment. |

A late source terminal never reopens setup. Same-peer Enter and rollback replies
retain their order; on different peers each keeps its own exchange, and a blocked
or lost Enter reply cannot block the rollback. Pending delivery is retained within
the same rollback interval, never retried as another request. Later management
follows admin-coordinator contract section 4's pending-rollback rules; JoinLeave is
OutOfOrder and Observe remains InTransition.

Diagnostic setup authors no diagnostic event, including on a failed arm or
rollback. The record starts only when an admitted replay authors ReplayOpened.
Before that point operator diagnostics and the lifecycle outcome report setup
failure; they do not manufacture a Fault or a replay bracket. A failed recorder
still bars lifecycle success. This rule does not change a replay already begun,
its interruption policy or the recorder's general wait limitation.

The implementing act must exercise actual worker processes with identity,
Admit, Open and elected classifier readiness held in turn; original-peer loss,
same/new-peer rollback, pending reply pressure, partial state input, late
terminals, exact Admit attribution, the original deadline and cleanup failure.
It must prove no new fork/Open/Ready/replay after accepted rollback, no premature
Release, no pre-bracket diagnostic event, and no successful Left on failed
cleanup. Both entry consumers must use the same setup owner or receive separate
process evidence. Removing the wait integration and deadline inheritance must
break the instruments.

### 6.2 The invocation, chartered

**This subsection charters how loop 1 comes to run, per the operator's ruling
of 2026-08-12 and the charter's criterion: the seat is granted on work that
arrives owed an answer, and on nothing else.** The dataflow ground is the
decode contract's section 2 rule, nothing originating in the SPU arrives owed
work, and the composition ground is the charter's section 2, restating the
reasoning-loop boundary: the loop calls through the gate rather than
sequencing it, so the agent's outer wait is loop 0's clerking and never the
loop's reasoning.

**A second criterion stands beside it since 2026-08-31, and it is the
Gateless binding's**: under a diagnostic binding the seat is granted once,
at the run's opening, on the run itself as the work - the operator's sealed
preload is what arrived owed an answer, the certification is the answer it
is owed, and no frame ever grants this seat because no Gate exists to carry
one. The two criteria partition by binding and neither widens the other: a
serving seat still waits on the frame and nothing else, and a diagnostic
seat runs from the opening and takes no frame ever. Its entry is the
frameless form of the serving entry, and the entered-state wait under this binding spans
the coordination listener and the decode channel alone, the gate channel
having no end to poll.

**DIAGNOSTIC-INTERRUPT.** A replay grants no exemption from section 3's management
authority. The entered replay owner retains the original Stop or Leave peer, opener
and cause, its decode exchange and every owed record until they settle. Observe remains
available while waiting. A disconnected requester does not cancel that accounting.
Only an open replay turn can answer TurnAborted. Stop before any replay turn or between
turns answers AtRest and does not cancel the pass or invent a turn.

During a ReFeed, Stop and a forced or rollback Leave request that turn's Cancel once.
A graceful Leave is held under its original drain bound while the current recorded
turn finishes. An absent drain_bound retains section 3's unbounded graceful drain,
as specified by admin Spec 3's bounds and the admin-coordinator contract 3. No
cancellation timer starts merely because a graceful Leave was accepted. The management
owner continues to hear Observe and a joining force while the SPU is blocked. A declared
drain deadline or the operator's force-unload ends that wait through the forced
transition. Without either, a blocked turn can keep the graceful drain pending.
It starts no later turn or resident edit. A joining force or drain
expiry turns it forced and requests cancellation without renewing any interval. Once
Stop has been accepted against an open replay turn, or Leave against the entered pass,
that pass cannot admit a new replay.closed. An earlier accepted closing event keeps its
original author ticket and outcome and remains owed until its existing disposition.
The run never retries or resumes the unfinished replay. A later certification needs
a new diagnostic load.

The cancellation interval starts when the owner accepts the first condition requiring
the current turn to stop, before preparing or sending Cancel if a ReFeed is active.
Its duration is DIAGNOSTIC_CANCEL_BOUND_MS from the floor. It covers send pressure,
draining the ReFeed terminal and the cancel's AtRest, and recording the interrupted
turn's close. It is capped by any earlier
applicable enclosing deadline. Later progress, requester loss, Stop, Leave, JoinLeave
or phase changes cannot restart it. A graceful drain keeps section 3's existing
optional bound until it turns forced. No serving decision_wait is invented for a
Diagnostic binding.

An expired graceful-drain interval triggers the forced transition. That spent phase
bound is not the new cancellation interval's deadline. Any already running Leave
cleanup interval remains an enclosing cap and keeps its original origin.

This local interval is independent of admin's existing sixty-second Stop receive wait,
which starts at the directive. It promises no extra time to admin. Admin timing out
does not retire the worker's accepted duty. A pending Leave retains its original
cleanup deadlines. Expiry fails the unsettled operation through existing fault and
organ-cleanup paths, never a successful Stop. Left remains subject to section 3's
record, release and process-cleanup requirements, including its forced-failure rules.
Once cancellation is accepted, a stuck prefill or kernel cannot make the cancellation
owner wait without a deadline. That guarantee does not cap an undeclared graceful
drain before a forced transition.

The owner sends Cancel only for its retained active turn. At the SPU seam a Cancel
naming a foreign turn is refused OutOfOrder and leaves the active ReFeed running,
as the decode contract specifies. That valid refusal is distinct from a response
to the owner's matching Cancel or a malformed terminal naming a foreign turn.

| Replay state | Event | Required transition |
| --- | --- | --- |
| Entered, no turn open | Stop | Answer AtRest, retain the pass and its existing wait |
| Entered, no turn open | Leave or rollback | Stop admitting replay work and hand the original request to lifecycle cleanup, without a new turn or certification |
| Turn open, ReFeed active | Stop | Retain opener/cause, start the cancellation interval, send one matching Cancel, settle both decode exchanges |
| Turn open, no decode ask outstanding | Stop or forced interruption | Start the same interval, admit no further decode ask, close the turn without inventing Cancel or AtRest |
| Turn open, its turn.closed being written | Stop | Retain opener/cause without starting a cancellation interval, keep the close's own wait, answer AtRest once the close is Recorded, and continue the pass |
| Turn open, ReFeed active, no Cancel sent | Fault | Record the fault in the turn under a bound that covers only that record, close the turn stopped for the fault, and stand for the operator's Leave without certification |
| No Cancel sent, a turn open or none | Fault at a flush or an elision made again | Record the fault, in the turn where one is open, under a bound that covers only that record, close that turn stopped for the fault, and stand for the operator's Leave without certification |
| Turn open | Graceful Leave | Retain Leave and original drain origin, finish only the current turn, then give back the seat without certification. With no declared drain bound, keep the drain unbounded and management responsive until that turn finishes or a joining force arrives |
| Turn open | Forced Leave, rollback, joining force or drain expiry | Preserve earlier obligations, start cancellation only if none is already owed, settle the same turn and return the seat |
| Cancel outstanding | RefeedInterrupted | Validate original turn, consumed less than path length and checked consumed + 1 no greater than resident no greater than capacity, retain the terminal and await AtRest |
| Cancel outstanding | ReFed wins the race | Retain and record its truthful complete-generation facts, await AtRest, permit no next replay work or certification |
| Cancel outstanding | A ReFeed refusal wins the race | Record the refusal in the turn as the ReFeed's terminal, await AtRest, then close the turn stopped and settle the Stop or Leave, with no next replay work or certification |
| Cancel outstanding for the retained active turn | OutOfOrder for that matching Cancel after the ReFeed's terminal, AtRest before a ReFeed terminal, a ReFeed terminal after a refusal, a terminal carrying a foreign turn, impossible counts or duplicate terminal | Existing protocol-failure path, no completed Stop or certification |
| Interrupted turn, every owed decode exchange settled | Pending close can be Recorded | Close the original turn once, stopped for the accepted Stop or unload cause under section 3's precedence, then answer Stop or continue Leave |
| Graceful drain | Current turn finishes normally | Preserve its clean turn close and hand the original Leave to cleanup, with no next replay work or new certification |
| Any retained operation | Requester EOF | Keep accepted duties, original causes and deadlines, retire only answer delivery |
| Cancellation wait | Original interval expires, SPU fails or record fails | Preserve the first failure and partial record, allow no replay continuation, run the existing bounded failure cleanup |

RefeedInterrupted is not projected into model.request, model.output or
model.measurement. Previously received field and column events remain owed under
their original positions. The interrupted terminal remains owned through the cancel's
AtRest and the turn-close disposition. No parser or comparison receives it as a full
Generation. A successful Stop requires every owed decode exchange settled and the one
turn.closed Recorded before TurnAborted. Ordinary management refusals and joined-Leave
precedence remain section 3's. Diagnostic still has no gate, wind-down generation or
save point, and a completed Leave reports no_state.

The implementation must keep management responsive during the entered replay ask,
between recorded turns and while draining decode or trace work. The replay ask keeps
its original parked-ask deadline. An at-rest Leave ends that ask through its existing
channel-close and member-cleanup path rather than waiting for the preload to seal.
No late answer can start another turn. Pre-Ready identity admission is section 2's
separate boundary and is not granted a new interruption policy by this clause.

The process instruments cover Stop, graceful and forced Leave, rollback, joining force
and drain expiry during a real in-flight ReFeed. They retain original identities,
causes and bounds under decode/record pressure and requester EOF, test both completion
races and zero-token interruption, and include a silent SPU. Controls must fail when
Cancel duplicates, AtRest is skipped, the interval renews, a next turn starts, a
certificate appears after interruption, or Stop/Left precedes its required accounting.
The SPU seam cases in its section 4.6 are required beside the coordinator loop's
scripted-peer cases. Neither family alone qualifies a real-model diagnostic deployment.

A no-drain-bound case retains the graceful Leave beyond DIAGNOSTIC_CANCEL_BOUND_MS
without fabricating a cancellation or expiry, answers Observe, then accepts a joining
force and applies the original cancellation and cleanup intervals. Keep the foreign
Cancel refusal at the SPU seam separate from a foreign terminal for a matching Cancel
at the coordinator loop, and require the respective unchanged-drive and protocol-failure
paths.

**The entered-state wait spans three descriptors, by `poll`, serial as ever.**
Between enter and leave, loop 0 waits against the coordination listener, the
gate channel, and the decode channel at once, and wakes on the first ready.
The coordination listener's accept and credential check are section 2.3's
unchanged. The decode channel is heard at rest for one thing, the SPU's
emitted report, there being no exchange the SPU may open at all, the report
riding as the seam's one emission owed nothing back, per the decode
contract's second ruling of 2026-08-12. A report never arrives mid-stream,
the contract's ordering emitting it only while no exchange is outstanding,
so the stream's poll of 6.1 hears tokens and the close and nothing else. The
gate channel carries the raise's answer at enter, the frames between, and
the quiesce and the lower at leave. Section 2.4's `poll` election covers this wait as it
covers the stream's, one mechanism in two states, and the no-runtime rule
of section 1 stands.

**Dispatch is by payload kind, and only the frame grants the seat.** A
directive is the lifecycle interior's, served as section 3 serves it, a leave
at rest proceeding at once and a stop at rest answering nothing in flight. A report
is clerked: the coordinator loop authors the `fault` event from what it was handed,
per the fault-carrier ruling, and answers nothing, the receipt having
retired with the second ruling of 2026-08-12, and no turn opens and no seat
is granted. A frame is the one arrival owed an answer, so it and it alone
grants the seat: loop 0 enters the run's loop (section 2.5), handing the
granted surface of section 6 and the turn's content, and the entry's return
is the response the frame's exchange is answered with, the turn opened and
closed inside by the seat's pass per 6.1.

**A response that answers a turn names it and names the run it belongs to**,
per `weaver-gate-world-contract` section 3 and the client-facing ruling of
`weaver-gate-PRD` section 1. This crate composes the response, so the members
are rendered here. The turn key is the one this crate minted for that turn and
the run reference the one it was entered with, both carried rather than
rebuilt, because a second construction is a second chance to disagree with the
record.

**The closes that open no turn carry neither, and the boundary is where the
turn is minted.** A frame that does not parse is refused before the seat is
granted, and a prompt with a hole closes before it, so in both the turn key
does not exist to be rendered. **A turn that opened carries its key whatever
became of it**, refused by the seam or stopped by the operator alike, those
being the closes a client is most likely to need to name.

**The seat is granted per frame and returns by the entry's return.** At rest
no seat is outstanding, which is what leaves the leave free to proceed, and a
stop mid-turn forces what the return otherwise yields: the cancel of 6.1
closes the generation or the cancel below closes the invocation, the turn
closes stopped, and the entry returns the seat with the stopped outcome. A
leave mid-turn is held pending, per section 6 (`weaver-admin-Spec` section 3,
S3 x unload), and the seat returns by the turn's own close, the blocked tool
return of section 6 included; only a forced leave cancels the turn, as a stop
does (S3 x force-unload), so the seat is never reclaimed by force but through
the stop's own path. **The election flagged for the
operator: the seat is granted per frame
with the wait staying loop 0's, rather than lent for the run with a receive
port granted to loop 1.** The ground is the boundary rule above and the
blade of section 6, a run-long seat wanting a port to wait on, which would
hand the loop the agent's outer coordination and the scheduler's position
with it. The cost is that a loop with work of its own between turns has no
seat while idle, which no chartered loop wants and a later workflow may
reopen through the front door.

**The invocation wait spans the same descriptors as the stream's, and a stop
heard there cancels the execution, on the operator's ruling of 2026-09-22.**
Before that ruling the wait on an open execution exchange read the gate
channel alone, so a stop dialed while a tool ran was deaf until the gate
answered, which #646's characterization measured at the whole of a two-second
gate delay against under half a millisecond mid-stream, with the tool's
result fed back to the model before the stop was heard. The wait now polls
the gate channel, the coordination listener, and an accepted coordination
connection at once, by section 2.4's `poll` and the serial loop of 6.1, one
mechanism in its third state. A dial is accepted and credential-checked as
every dial is, and a stop read there sends the contract's cancel on the open
execution exchange, at the continue position, and then keeps waiting for
that exchange's close, which the gate guarantees by its answer or, where it
cannot contain the execution, by its exit, the cancel having brought the clock
forward and added none. The completion is authored from whichever of the four
contents arrives, or from this crate's own `Killed { by: fault }` where the gate
exits unanswered, a kill naming the cancel in the common case
and the tool's own words where it finished as the cancel crossed, so the
record holds the invocation's end whatever it was. The turn then closes
stopped with no generation after it: the granted result is constructed at
the exchange's completion as section 6 requires and is fed to nothing, the
calls the emission still held are not opened, and the stop is answered on
the coordination seam after the close event is placed, per the
announce-after-record discipline. An observation read at the same wait
answers `Active` as it does between tokens. **The election flagged for the
operator: the stop cancels the execution through the gate rather than
closing the turn around it.** Closing around it leaves the tool running past
a turn that no longer exists, which the characterization saw as a live
process for the length of the stop, and narrowing the promise instead would
have amended `weaver-coordinator-PRD` section 2 and apex section 6 to carry an
exception neither states. #642's detached descendant, which the gate's group
kill could not reach, is ended since #111 by the gate's kill of the
execution's cgroup (`weaver-admin-Spec` section 6.1), and this clause is
untouched by it.

```graph
node: harness-stop-polled-during-the-invocation
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-stop-polled-during-the-invocation

node: harness-stopped-invocation-feeds-no-generation
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-stopped-invocation-feeds-no-generation
```

The first claim's watch is #646's measurement inverted, and it is built so
that the route the ruling declined cannot pass it: the fixture gate holds
its answer for a delay it gives up only on a cancel correlated to the open
exchange, answering a kill by cancel then and its result at the delay's end
otherwise, so a coordinator loop that abandoned the exchange would close early with
the fixture still waiting and the completion never recorded. The watch
asserts one cancel and no second, the completion event placed before the
turn's close and the close before the stop's answer, the close well inside
the delay, and, in a second arm where the fixture answers a result as the
cancel crosses, that result recorded and the turn still closed stopped. It
fails when the coordination descriptors leave the wait, the close then
following the delay. The second claim's watch drives a two-call emission,
stops during the first, and asserts no append-and-generate after the stop
and no second execution opened, failing when the stopped check after the
completion is removed and the result feeds back. Both are authored ahead of
their code and stand uncited until the act that buys them cites them, per
Working Process section 6, and that act retires the characterization test
of issue #646, which asserts the deaf interval and must fail once the
interval is closed.

**The frame's parse is loop 0's, at the seat's threshold, and it refuses rather than
faults.** A frame's member decodes per the election of `weaver-types-Spec` section 4.1,
and the octets parse as one JSON value against the request shape `weaver-gate-Spec`
section 4 fixes: one object with its `text`, at most `conversation`, `person` and `run`
beside
it, and nothing else: a `role` member, of any value and from any dialer, is a refused
turn, on the operator's ruling of 2026-12-02 (section 6.1). What parses becomes the
turn's text, handed to the loop as the pass's `text`, roles never the client's to name.
What does not parse, the transport decode included, answers as a refused turn on the
frame's exchange, the response frame's `refused` kind with its reason, and the channel
stands: the failure is the content's and never the channel's, which is the layer split
the frame election bought and this clause spends. **A refused line takes no bracket and
leaves a `refusal`**, on the operator's approval of 2026-12-29 of the gate table: no
turn opens for it, and the record holds the exchange it crossed under and the case, by
`RefusalRecord`'s `World` arm (`weaver-types-Spec` section 4). So the record is not
blind to an admitted client that probes the mouth. The refusal is written before the
answer is sent.

**What bounds the record against a client that sends such lines without end.** A run
records `WORLD_REFUSALS_KEPT`, 1024, of them. The next one is written with the case
`more`, and that one and every later one are still answered and leave nothing further.
The count begins again with each run. **While a turn waits on a call**, 64 lines are
held for after it (`MAX_HELD_FRAMES`), and a line past those is dropped unanswered. The
first one dropped in each call leaves one `fault`, `client_connection_failed_mid_turn`,
and the later ones leave nothing, since each would say the same words. The turn in
flight goes on unharmed. A refusal of a waiting line at an unload is outside the count:
the drain's own clock bounds those.

**REPLY-ENDED: what became of a reply**, on the same approval. The world may send a
report that it holds a reply (`weaver-gate-world-contract` section 2). The coordinator
loop reads it and the gate does not. A reply is in one of these states, and it is kept
in memory for the run alone:

| State | Entered when | Leaves to |
| --- | --- | --- |
| Sent | the reply of a turn was handed to the gate. The coordinator loop keeps its exchange ID, its turn and the account that dialed | Delivered; Forgotten |
| Delivered | a report names it, from the same account, in the same run | none |
| Failed | the send to the gate failed | none |
| Forgotten | it is no longer among the last 1024 replies kept (`REPLIES_KEPT`), or the run ended | none |

| The report comes | What the coordinator loop does |
| --- | --- |
| at rest | writes `reply.ended`, then answers `noted` |
| during a turn, or while the service holds the agent | nothing until that ends. It waits in its place among the requests, and counts among the 64 lines that may wait |
| before a graceful unload, and is still waiting | the same as at rest, in the drain, and not the refusal that a waiting request gets |
| into a forced unload | records it refused with `unloading`, as every frame met there |
| for another run | refuses it, `report_other_run` |
| for a reply that is Delivered, Failed, Forgotten or never sent, or that went to another account | refuses it, `report_unknown`, with one reason for all of them, so that the answer tells an account nothing of another's replies |

Invariants: a reply has at most one `reply.ended`. A report opens no turn, moves no
turn's number, reaches no loop and no model, and changes nothing but the record. The
event is written before `noted` is sent, and where the record has failed nothing is
answered. A `noted`, and a refused line's close, are no turn's reply, so a report of one
is `report_unknown`. **What the account check does not do:** all of one client's people
share its account, so one of them can report another's reply. The channel gives nothing
finer.

**A reply that cannot be handed to the gate** leaves `reply.ended` with `failed`: the
send failed, or the gate died in the turn and none stands to send to. Where the send
finds the gate dead, the event is written before that death is met. Where a loss inside
the turn ends service, the turn's close stands and its reply is never sent, so the event
is written before service ends. A close that names no turn is no reply and leaves none.
**An answer past `MAX_ENVELOPE_BYTES`** is such a reply: `reply.ended` is written with
`failed`, the dialer gets the stopped close that says so (`weaver-gate-world-contract`
section 3), and the run serves on. The turn's own close stays `clean`. The stopped close
is not kept as a reply, since the turn's reply has its end, so a report of it is
`report_unknown`.

```graph
node: harness-parse-refuses-not-faults
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-parse-refuses-not-faults
```

**What this subsection does not elect, named so the deferral reads as the
corpus's.** The frame's interior closed on 2026-08-12, `weaver-types-Spec`
section 4.1 electing base64-carried octets by argument, and the parse
closed the same date with the turn-half act, the clause above spending what
the election bought. The entry is `LoopArm::pass(&mut self, seat, text)`
(section 2.5).

**The crossing is single and named, per the architecture seat's directive of
2026-08-13.** Loop 0 calls one named function, the loop arm's pass (section
2.5), hands it the granted seat and the turn's text, and receives the turn's
outcome, and that call is the whole of the traffic across the dev boundary: no
reach by the coordinator loop into the loop's internals, no loop reach back into its
state except through what the seat grants. The loop is a process of its own and holds
nothing of the coordinator loop but its end of the relay's pair.

```graph
node: harness-frame-grants-the-seat
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-frame-grants-the-seat

node: harness-idle-report-authors-without-a-turn
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-idle-report-authors-without-a-turn
```

### 6.3 A fork beside the run

On the operator's approval of 2026-12-31 (`weaver-admin-operator-contract` section
8.23). A run that serves is set aside, a side run plays on from a cut on the same model,
and the real run then goes on.

**What stands through a fork:** the worker, the SPU with its weights, the classifier,
the gate's process with its door, and the state member. **What the side run has of its
own:** its recorder and sink, its session's name and numbering, the second set of
tables, the decode context, and the loop's process.

**A loop's process never spans the two.** It lives as long as its run and may hold
values of its own between two turns. So the real run's is ended when it is set aside, a
new one stands for the side run, and a new one stands again for the real run.

**The states.** The real run is `Entered` in all of them.

| # | State | Real run | Tables that lines reach | Decode context | Loop |
|---|---|---|---|---|---|
| F0 | No fork | serves | the real ones | its own | its own |
| F1 | Making: judged, nothing dropped yet | set aside | the real ones | its own | its own, at rest |
| F2 | Feeding | set aside | the second set | the side run's | none |
| F3 | Side run at rest | set aside | the second set | the side run's | the side run's |
| F4 | Side run in a turn | set aside | the second set | the side run's | the side run's |
| F5 | Shut: not certified, or a door that did not stand | set aside | the second set | the side run's | none |
| F6 | Ending | set aside | the second set, then the real ones | dropped, then the real run's new one | ended, then the real run's new one |

**A line that waits is judged where its turn would open**, by the run that serves then
(`weaver-gate-world-contract` section 2). So one that names the side run and waited
through F6 is refused, and so is one that names the real run and waited through F1.

**The steps of F1**, each before anything of the real run is lost:

1. The directive's streams are judged as a play-on's are (section 6.1).
2. `fork.opened` is written on the real run's trace. **It comes before the switch of the
   next step**, since the recorder's tee brings it to the member as every line, and it
   is the real run's.
3. The member makes the second set (`weaver-coordinator-state-contract` section 2,
   `fork`). A refusal of it is the directive's.
4. The prompt that the second set seats is the one in the stream, by its digests.
5. The side run's recorder opens on its sink and writes `load`.
6. `Reopen` gives the side run a new context (`weaver-coordinator-spu-decode-contract`
   section 2). **This is the first step that cannot be undone.** With its answer the
   real run's loop is ended, and F2 begins.

A failure of steps 1 to 5, or a `Reopen` that is refused with the old session standing,
leaves F0: the second set is dropped where it was made, and then `fork.closed` is
written where `fork.opened` was, its `outcome` `context_kept`. So the trace never shows
a fork that stays open.

**The steps of F6:** the side run's loop is ended; its `unload` is written and its sink
drained within `SIDE_DRAIN_BOUND`, 10 seconds; the member drops the second set and
answers that it did; `Reopen` gives the real run a new context with the prompt that the
run was opened with, which it holds, so nothing is asked of the member; **a `flush` says
that the old context was emptied**; `fork.closed` is written; and the real run's loop
stands.

**The `flush` is a line and no ask.** The SPU made a new context and cut none. The line
is what a replay, a play-on and a second fork go by, and without it they would feed the
turns after the fork onto the old context. `resident_before` is the count that the run
held for its context, and `resident_after` the one that `Reopen` answered. Where no turn
had asked the model since the load the run holds no count, and no `flush` is written
(`weaver-trace-Spec` section 3). The run then holds the new count as after any flush, so
the loop reads the talk back.

**The events.** A cell names the next state. An event that a state does not show is
answered as in a run that serves.

| Event | F1 | F2 | F3 | F4 | F5 | F6 |
|---|---|---|---|---|---|---|
| A line at the gate that names no run, or the side run | waits | refused | F4 | waits | refused | waits |
| A line at the gate that names another run | waits | refused | refused | waits | refused | waits |
| The feeding ends `certified` and the loop stands | - | F3 | - | - | - | - |
| It ends otherwise, or the loop does not stand | - | F5 | - | - | - | - |
| The turn closes | - | - | - | F3 | - | - |
| `Stop` | F0, refused | F5, outcome `stopped` | nothing to stop | the turn is cancelled, F3 | nothing to stop | nothing to stop |
| `EndFork` | `OutOfOrder` | the feeding is cancelled, F6 | F6 | `ActivityNotAtRest` | F6 | `OutOfOrder` |
| `Leave`, graceful | F0, then the leave | the cut (below) | the cut | the turn ends, then the cut | the cut | the cut, or F6's end where the new context is already asked for |
| `Leave`, forced, or a join | F0, then the leave | the cut | the cut | the turn is cancelled, the cut | the cut | the cut |
| `SavePoint` | `OutOfOrder` | the same | the same | the same | the same | the same |
| The side sink fails | F0, refused | F6 | F6 | the turn ends in a fault, F6 | F6 | goes on, the rest is `lost` |
| The real run's sink fails | service ends, as in every run | the same | the same | the same | the same | the same |
| The loop's process dies | F0's rule for its own | - | F5 | the turn ends broken, F5 | - | goes on |
| The gate dies | F0's rule | service ends by the cut | the same | the same | the same | the same |
| The SPU dies | F0's rule | service ends by the cut | the same | the same | the same | the same |
| The member dies | F0's rule | service ends by the cut, with no save point | the same | the same | the same | the same |
| The worker dies | the next load restores the last save point and lands the real run's changes file | the same | the same | the same | the same | the same |

**The cut** is a fork's end with no way back: the side run's turn and loop are ended,
its `unload` is written and drained within the same 10 seconds, the member drops the
second set, `fork.closed` is written, and no context is made. No `flush` is written: no
new context stands for it to count, and no turn follows. The leave then takes its
save point from the real tables. **No wind-down turn runs after it**, in a graceful
leave too: there is no context to run it in, and a new one would hold the prompt alone,
so its summary would tell of a talk that the model cannot see. The feeding of that
context is saved with it.

**A `Reopen` that fails in F6 ends service** as the SPU's death does, and the leave
takes its save point: the real talk is whole, and only the model's context is gone.
`fork.closed` is written and no `flush`, as in the cut.

**The invariants.**

- FK1. From `fork`'s answer to `end_fork`'s, no line and no ask reaches the real tables
  or the real run's changes file.
- FK2. No save point is taken of a second set, and none at all while one stands.
- FK3. The side run writes nothing on the real run's sink. The real run writes
  `fork.opened`, the `flush` where one is owed and `fork.closed`, in this order, and
  nothing else between the first and the last.
- FK4. The real run's turns are numbered on as if there had been no fork, those lines
  count for nothing in `idle_since`, and its conversations are what they were.
- FK5. A side run serves only after `certified`.
- FK6. Every `fork.opened` has one `fork.closed`, but where the worker itself dies.
- FK7. No process, context or value of the loop's crosses from one run to the other.
- FK8. No line at the gate that names one run is ever a turn of another, or lands in its
  tables.
- FK9. A turn of the real run after a fork stands on what its record says. Where the old
  context was dropped, a `flush` says so before the turn, and `context_kept` says that
  it was not.

**The instruments** come with the code. Each invariant has a test that fails where it is
broken, and each row of the table a case. That a context made after another gives the
same tokens as a first one is proved on a real card alone: in one load a long talk, a
new context, and then a source that must be `certified`. **FK9 is proved there too**: a
talk, a fork, its end and two more turns, and then a replay of the real run through the
last of them, which must be `certified`.

## 7. The failure vocabulary

```rust
pub enum ChannelFault {
    Truncated { bound: usize },
    Undecodable,
    Closed,
    SocketPathUnusable { errno: i32 },
    WrongPeer { uid: u32 },
}

pub enum Outcome {
    Left,
}
```

**Five faults, and the split from refusals is principled.** A refusal is a
typed answer on an exchange, and every refusal this crate issues or carries is
a `lifecycle-refusal`, the floor's type, drawn and never twinned. A channel
fault is a failure below the exchange layer: a truncated read, octets that do
not decode to an envelope and so cannot be attributed to any exchange for a
refusal to answer, closure, which `weaver-organ-channel` section 2 rules is
observed as death and never synthesized into an answer, a coordination name
that could not be bound, and a dialing peer refused at the accept before any
byte. **The last two arrive with the socket inversion of 2026-08-05 and this
block stood at three until it was read against the enum**, the bind and the
credential check being the clauses of section 2.3 that inversion landed. Neither
can be answered on
an exchange, there being no exchange yet in either case, which is the same
ground the first three stand on. `Outcome` names the one way service ends
ordinarily, the leave answered, so the composition root branches on a value
rather than a guess. **The split is review's by election and the outcome enum
is a type property.** A test can watch
a refusal answer where a fault should have ended the service, which is the reach
this suite declines while `weaver-gate-Spec` section 5 and `weaver-spu-Spec`
section 9 adopt the same split from their own sides, and the enum's one case is
exhaustive so a second reaches every caller loudly. **The split grounds in
apex section 5.3 and the outcome enum does not.** A contract naming the errors
it can return is what makes its refusal set closed, so a failure below the
exchange layer sits outside that set by construction rather than by taste, and
dressing one as a refusal would put a case on the wire the vocabulary clause
never drew. `Outcome` crosses no seam and is drawn by no contract, and its
exhaustiveness serves this crate's own caller.

**`Undecodable` stays one case, and the operator channel names what
refused.** The decoder's own error carries the specifics - an instruction
from a newer floor refuses on `unknown field: column-permission`, naming
the exact member the two builds disagree about - and the map to the closed
case discarded it, so a mixed-version deployment died saying nothing an
operator could act on and the diagnosis cost an hour it should have cost a
second, per issue #404. The decode that maps a failure to `Undecodable`
first prints a typed line on the operator channel naming the channel and
the decoder's detail. The enum does not widen: the wire carries the case,
per the paragraph above and `weaver-types-Spec` section 4.2's arithmetic,
and the specifics belong to the journal the operator reads - which the
clause of section 2.2 now also carries into the record where the death is
an organ's.

```graph
node: harness-undecodable-names-its-detail
kind: assertion
tag: perturbation

edge: asserts
from: weaver-coordinator
to: harness-undecodable-names-its-detail
```

**The outcome record is `harness-outcome-one-case` and was
`harness-outcome-two-cases`.** The slug said two over an enum of one variant
while section 3 argued the one case correctly on its own page, so the identifier
moved, with its two source headers and the doc comment that names it, rather
than the enum moving to meet the slug. The old spelling stands in the audit of
2026-09-13, which is a dated record of a reading and not a citation.

```graph
node: harness-fault-below-the-exchange-layer
kind: assertion
tag: review

edge: asserts
from: weaver-coordinator
to: harness-fault-below-the-exchange-layer

edge: grounds
from: harness-fault-below-the-exchange-layer
to: axiom-contract-is-a-complete-interface

node: harness-outcome-one-case
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-coordinator
to: harness-outcome-one-case
```

## 8. What is enforced, and by which instrument

Per apex section 11. The threat walks are stated with their mechanisms, per
the threat-anchoring rule of the external review of 2026-08-01, and each test
below is a walk made executable.

**The reference walk: a rogue elected tool reaches for the trace.** The
adversary is the agent's own tool surface, a subprocess the gate forks per
call (#111), running as the agent uid with the shell (`sh`, #29) as the reference case. The attack
is inheritance: without close-on-exec every tool subprocess holds a writable
handle to the trace and edits its own account through a descriptor requiring
no path and passing no check, or an end of the member's channel and seats
itself as a second peer on that seam, the second capability the receive has
carried since the ruling of 2026-08-26. The mechanism is the one receive site
of section 2.3 asking for `MSG_CMSG_CLOEXEC` in the receive itself. The test
forks a child and confirms it holds no trace handle and no state end, watched
to fail when the flag is removed from the receive, which is the test
`weaver-trace-Spec` section 10 owed this document, landed and widened.

**The second walk: the same tool inherits a channel end.** The attack is an
inherited end handing the tool surface a capability that varies by which end
it got: a residency or gate end carries a lifecycle directive, a release
above all, and a decode end carries a resident session's traffic, which is a
different capability rather than a smaller one. The mechanism is the atomic
`SOCK_CLOEXEC` of section 2.2, no window between creation and flag. The test
forks a child and enumerates its descriptors, confirming that each organ fork
carries exactly the ends that organ is owed, two at the SPU's, and one at the
gate's with the handle on `tools/` beside it (section 2.2, #111), and that nothing crosses a tool fork, watched to fail when the atomic
flag is dropped to a later `fcntl`.

**The third walk: a same-uid process attaches.** The attack reads or drives
the worker's descriptors through `ptrace` or `/proc/[pid]/fd`, no tool fork
required. The mechanism is the dumpable flag cleared at adoption, per
`weaver-admin-coordinator-contract` section 2, which reparents the proc entries
to root and refuses the attach. The test confirms the flag is clear after
`adopt` and clear again in a forked child's parent, watched to fail when the
clearing is removed.

**The fourth walk: the model reaches its own record through the prompt.** The
adversary is the model eliciting its measurement and custody events into
context, the recall-shaped breach `weaver-coordinator-PRD` section 2 names. The
mechanism is section 5's kind filter at the read site. The test assembles a
prompt from a structure holding measurement and lifecycle events and confirms
none of their content appears, watched to fail when the filter widens.

**Enforced by the compiler.**

- The run state's options make the partial fan-out representable and the
  unwind a checked match, so a forgotten arm is a compile error in the leave
  path rather than a leaked residency.
- The floor's three wire enums are exhaustive, so every directive, answer, and
  refusal case added later reaches this crate's matches loudly.
- Descriptors are owned types end to end, so a handle that escapes its owner
  is a move the borrow checker sees, not an integer copied silently.

**The record holds, or service ends, by the latch's readers** (section 4, #116).
Each reader has a test that drives it with a record whose writer failed, or with one
latched by a submission refused on its own while the writer is sound. Each test is
watched to fail when its reader's read is removed. The latch is pinned the same way,
and fails when it is never set.

**The hold is read at a turn's start** (section 4). A test hands the worker a socket
pair as its sink, writes `hold` on the far end, and sends a frame through a double gate:
no turn begins until the test writes `go`, a turn already running closes, and a line
that is neither is a `fault` record. It is watched to fail when the flag is never read.

**The in-run event table is enforced by a decision function and its table**, on the
operator's agreement of 2026-10-09 recorded on #1, owed by the lifecycle act's code.
`weaver-admin-Spec` section 3's transitions for events inside a run (state x dialer
request, tool return, turn close, a missed save point leg, a death) are this crate's
decision: one pure function from the run's position and the event to what this crate
does and records, an exhaustive `match` with no wildcard arm, so a new position or
event does not compile until it has a row: a compile-time pin. It is paired with a
table-driven test transcribed row for row from that table, which fails when any row's
expected act or record changes. **The I/O paths take the decision's result and do not
decide**: the gate's refusals, the record's authoring and the save point's legs are
given what the function returned, and are tested by integration cases over those
paths, not one per row.

**Enforced by compile-fail tests, because the property is an absence.**

- One constructor: code constructing a `Coordinator` other than through `listen`
  fails to compile, the fields being private and no second path existing.
- No path-taking surface: doctests handing `channel.rs` a `&str`, a `String`,
  and a `PathBuf` where it takes owned descriptors each fail to compile,
  three named shapes with the general prohibition staying review's, per the
  split the floor Specs make. **The split is two assertions rather than one,**
  the pinned shapes here and the prohibition itself at the section 2.3 clause
  that argues it: a single record tagged for the mechanical half would claim
  the doctests for the whole, which is the overclaim this corpus refuses in
  prose and has no reason to admit in a graph.

**Enforced by the manifest.** The internal dependency set is exactly the two
floor links, the trace seam, and the diagnostic mechanism section 1 counts as the
fourth, read against the graph under gate H2. No async runtime, no logging crate,
and no HTTP client in the resolved external tree, by the build-time `cargo tree`
assertion the floor Specs share.

**Which invariant each claim serves, and why most serve none.** Nineteen of the
seventy-one carry a `grounds` edge and one of the nineteen carries two, so the edges
number twenty: ten to `axiom-floor-is-vocabulary-behavior-is-socket`, four to
`axiom-harness-integrates-by-the-loop`, three to
`axiom-join-key-travels-with-the-work`, and three to
`axiom-contract-is-a-complete-interface`. **`axiom-organ-and-submodule` takes
nothing from this crate,** which reads oddly for the hub that invariant names and
is right: the hub property is topology, which crate holds a two-initiator channel
with which, and this document sources no topological record. The charter sources this
crate's node, its parent edge, its floor links, and its declared seams, per
section 0, and everything below that line is this crate's interior or its
channels' mechanics. A crate is an organ or is not by a test read against the
apex, and no claim here is that reading. **That 5.4 still takes nothing while 5.5
takes four is the two sections' own division working rather than an inconsistency.**
5.4 fixes the topology and the charter is where the topology is stated, so a Spec has
nothing to add to it. 5.5 is the work the topology exists for, and a Spec saying how
the loop stands the organs up and takes them down is arguing exactly that work.

**The test applied is whether the axiom is the reason the claim exists, or whether
the claim is a precondition of the axiom's own stated reason,** the second relation
per Document Format section 4. Remove the socket invariant and this crate has
no reason to bound a receive, to demand that one write arrive as one read, to flag a
descriptor before an exec, to create a pair before a fork, or to keep a loop from
minting a port, so those ground in it. Remove it and `nix` is still the OS crate,
descriptors are still owned types, the child's ends still land at 3 and 4, and the
fork still runs a bounded call list, so those ground in nothing. **Fifty-two claims
grounding in no invariant is the expected result and not a gap**, per Document
Format section 4: most of what a Spec elects is a format, a name shape, a count, or
an ordering of its own interior, and representation is what the invariants are not
about. **Both figures in this paragraph read against the seventy-one**, the
disclosure below covering the narrative below it and not this one, which is the
reading two findings of the audit of 2026-09-13 reached opposite answers on. The
numerator has not moved since it was written and the denominator had, so the
paragraph read as a live count and was one, wrong by eighteen in both terms.

**Four calls are worth stating rather than left to be read.** The descriptor
numbering is ungrounded on the apex's own words, 5.1 leaving how a far end
travels to the contract governing that seam, so the number and the order are
contract material while the flag on the end is the invariant's. The dumpable
flag is grounded where a process-hardening set might have been passed over,
because 5.1 rests possession-as-authentication on no third party reaching an
unaddressed socket and `/proc/[pid]/fd` is that address. The authorship claims
of sections 2.3, 3, and 4 ground in 5.2 while their neighbours do not, who
stamps and who authors being the sole-writer half and what an event carries
being content. And conformance to one contract clause draws no edge, or every
citation in this document would draw one: what 5.3 grounds is completeness, so
the channel state's totality carries an edge while left-follows-drain and
announce-after-record do not.

**The fifth invariant reaches four claims here, and the scope limit is what keeps
it to four.** 5.5 binds what crosses between domains and leaves what happens inside
one to the organ, so a claim reaches it only where the reason cannot be stated
without naming a second organ's ordering. The gate pair's wait on confirmed
residency is the plainest, one organ's readiness gating another's construction. The
run state's options are the same fact held as data, the loop knowing across domains
what it must later undo across them. The thread the organ forks run on is a timing
property the gate relies on and cannot hold from where it sits. The port blade is
the fourth and takes a second edge rather than a moved one. **Three near misses are
worth naming, because the crate this invariant names is where a wide reading would
do the most damage.** Left-follows-drain reconciles the drain against admin's
answer and the drain is this crate's own domain, so one organ is named and not two,
and the reverse unwind order its paragraph opens with is argued at the gate pair's
wait instead. Announce-after-record is that same shape at the stop. The descriptor
numbering stays declined for the reason the labelling pass gave, 5.1 delegating how
a far end travels to the contract governing the seam, and 5.5 does not take it back:
where an organ finds its end is contract material the organ presents rather than an
ordering the loop reconciles.

**Two records landed 2026-09-02 and are counted by this sentence rather
than folded silently into the totals below**, which predate them: the last
word of section 2.2 and the named detail of section 7, both perturbation.

**Where the assertion records sit, and which of these bullets another crate
declares.** The records are at the clauses that argue the claims, across
sections 1 through 7, rather than gathered here, per Document Format section 6:
this section sorts by instrument and the arguments are elsewhere, so a block
here would sit apart from the prose that earns it. One record is the exception
and sits at the end of this section, the doctest pinning of the three
path-taking shapes, whose argument is nowhere else and whose general
prohibition is section 2.3's. Seventy-one records in all, measured from the records,
re-measured 2026-09-15 at sixty-eight, and joined by section 6.1's three on
2026-11-12 with the sampling carrier, where the narrative below
reads forty-eight as of the inversion of 2026-08-05 and did not move with the acts
since, which is named here rather than restated. **The disclosure reaches the
narrative below this sentence and never the paragraphs above it**, stated because
it was read both ways: the grounded and ungrounded figures above are live counts
and are re-derived from the records. Forty-eight as of the inversion of
2026-08-05, which retired the adopted end's close-on-exec, that end no longer
existing, and added the coordination bind, the accept's credential check, and
the bind's refusal to unlink, all three of section 2.3. Twenty come from this
section's sorting with the four walks counted in and twenty-eight from the
elections outside it, the elections taking nodes because gate H1 would
otherwise leave the largest decisions in this Spec untraceable. Two of the
twenty carry a review tag rather than a mechanical one, the path-taking
prohibition and the child handoff's unconditional flag clear, each being the
half a split divided out of a bullet this section already carried, and a
divided half counts with the bullet it came from, per Document Format section
3. **One bullet above is a claim another crate argues,** and carries no record
here: the floor's three exhaustive wire enums, which are `weaver-types-Spec`
section 4.2's. **Three of the claims sorted here discharge owings that Specs
other than `weaver-types-Spec` filed against this document,** the three that
Spec files being the paragraph below's, and each record sits at the clause
that argues it rather than at the sorting: the first walk's close-on-exec test
that `weaver-trace-Spec` section 10 owes, at section 2.3, the licensed
combinations that `weaver-traits-Spec` section 7 owes, at section 4, and the
second walk's descriptor placement with the fork discipline that
`weaver-gate-Spec` section 0 cites as this document's, at section 2.2.

**Five claims this crate asserts are declared by another document, and
`src/replay.rs` is where they are held.** `weaver-diagnostic-Spec` sections 3.3
and 4 argue that the record identifies itself at the open, that an absent
identity is not invented, that an outcome is not manufactured, that a divergence
position is the resident length at the draw, and that an unaccounted input is
refused at identity. This crate is the author and that one the mechanism, per
`weaver-diagnostic-PRD` section 1, and the instrument for each stands in this
crate's suite, so each of the five carries an `asserts` edge from here beside the
one from the crate whose record it describes. The instruments are the in-file
suite of `src/replay.rs`, eight tests carrying nine citations across the five, and
the file's own header cites all five for the module. **The seventy-one above does
not move**, no record landing here, and `weaver-diagnostic-Spec` section 7 is the
authority on the five claims' wording, on their sorting by instrument, and on why
the edge crosses at all.

**`src/replay.rs` carries fourteen citation lines and every one of them names a slug
this crate does not prefix**, which is why the file is named here rather than
left to section 1's layout. They cross because the mechanism and its author are
two crates by the charter's own division rather than because a header reached for
the wrong slug, and the second edge is what makes that checkable from the graph
rather than by noticing a prefix. **No instrument compares a citation's slug
against the crate of the file carrying it**, so a later crossing is found by a
reader and not by a gate. The reading that would have closed that was
`act-20-census-readings` of issue #569, which closed under the ruling of
2026-09-27.

**`weaver-types-Spec` section 5 files three owings against this document, and
all three now carry a record.** The truncation half of the pair test has been
this crate's since the Spec was cut, argued and recorded at section 2.1. The
boundary half of that same test, one envelope write arriving as one envelope
read, was unnamed here until this act, filed as issue 35 and landed at the
section 2.1 clause that argues it with its perturbation named below. The
out-of-order refusal is the third: it was stated at section 3 and sorted by no
instrument, filed as issue 32, and it lands at that clause on the shape
`weaver-gate-Spec` section 6 settled for the gate, the compile pin holding that
the refusal reaches a match arm and the perturbation holding what the arm then
does. Each record is this crate's side of an owing and no other organ's, so
issue 35 closes on the pair-creating crates together while issue 32 stays open
for the organs whose side is unwritten.

**Requiring a perturbation-verified test, beyond the four walks.**

- Truncation is a fault: an envelope over the 64 kibibyte bound produces
  `Truncated` and no directive, confirmed by watching a silently shortened
  directive decode when the `MSG_TRUNC` check is removed.
- One write is one read: two envelopes are written back to back on a created
  pair and both writes complete before either read, and two reads return
  exactly one envelope each, confirmed by watching the first read return both
  when `SOCK_SEQPACKET` is changed to `SOCK_STREAM` at the `socketpair` call.
  **Two messages are what make the watch reachable.** A single small envelope
  crosses a stream socket whole, so a one-message test would pass under the
  substitution and pin nothing, which is the never-failing perturbation apex
  section 11 counts as worse than no test. The truncation bullet above cannot
  see the substitution at all, which is why the boundary the type was elected
  to buy needs a watch of its own, per section 2.1.
- A directive out of order is refused and not queued: a leave arriving before
  any enter answers `OutOfOrder` and reaches no unwind, and a directive
  arriving after a leave answers the same, the left position being terminal,
  but for `Observe`, answered `InTransition` while a leave is pending and
  `Unloaded` once it is left, and `JoinLeave` while a leave is pending, the one
  join the envelope admits. The compile pin of section 3 holds that the refusal reaches a match
  arm rather than a flag check, and this holds what the arm then does, an arm
  being free to queue or to answer the wrong refusal while compiling exactly as
  well. Confirmed twice, by watching the early leave reach the unwind path when
  the before-enter arm stops refusing it, and by watching a left channel accept
  an enter when the terminal arm is collapsed into the entered one. The refusal
  is owed to each organ by `weaver-types-Spec` section 5, which enforces it
  nowhere, and this discharges this crate's side of that owing alone.
- The unload's tool interrupt and the first outcome (`weaver-admin-Spec` section 3,
  the graceful unload step 2 and S4 x tool return; section 6 item 2), owed by the
  lifecycle act's code: with a tool call out when a leave is heard, this crate sends
  `ToolInterrupt` before `Quiesce`; a result that crossed the interrupt is recorded
  completed with its result, delivered to the turn and not re-runnable, and only a
  call the interrupt ended is recorded `Killed { by: unload }`. Confirmed by watching
  the test fail when the crossed result is recorded interrupted, and when `Quiesce` is
  sent ahead of the interrupt.
- The declared bounds turn the leave forced (`weaver-admin-Spec` section 3, the bounds;
  section 6), owed by the lifecycle act's code: under an enter carrying `drain_bound`
  and `wind_down_bound`, a drain or a wind-down past its bound turns the leave forced
  from where it stands, `Left.forced` true, the `unload` event naming no `forced_by` and
  keeping the graceful caller's `cause`; under an enter carrying neither, the same
  stand-in turn is waited for; under an enter carrying `drain_bound` alone, a drain past
  it turns the leave forced and the forced leave runs no wind-down, while under
  `wind_down_bound` alone the drain is waited for without a bound and a wind-down past
  its bound turns the leave forced. The bounds are read from the enter alone. Confirmed by
  watching the test fail when the coordinator loop ignores the enter's bound, when it
  writes a `forced_by`, when a lone bound is applied to the other phase too, and when a
  leave the drain bound turned forced runs the wind-down.
- `Observe` answers `InTransition` while a leave is pending (`weaver-admin-Spec`
  section 3, `show` in S4 to S7 and S10; section 4), whether a turn runs or not, owed by
  the lifecycle act's code: an `Observe` heard in the drain with a turn running, and
  one heard in the wind-down's save point legs with none, each answers `InTransition`
  and authors nothing. Confirmed by watching the test fail when the drain's answer is
  `Active`.
- `unload` is the run's terminal event (`weaver-admin-Spec` section 3, I9; section 6
  item 6), owed by the lifecycle act's code: with a stand-in SPU that dies in its
  release, the record carries the `fault` and then `unload`, whose `release.spu` reads
  `Unconfirmed`, and no line follows `unload`; with both organs releasing cleanly,
  `release.spu` reads `Confirmed` and `release.member` reads `Closed`; and with a
  recorder whose queue crosses its high-water mark at the `unload` submit, no pressure
  `fault` follows `unload`. Confirmed by watching the test fail when the release is
  moved after `unload`, the fault then landing past the terminal event, and when the
  depth check runs after `unload`, a pressure report landing past it.
- Announce-after-record: a stop's answer follows the close event's placement,
  confirmed by watching the answer precede the record when the two are
  reordered.
- The scoped refusal account: a refusal before the `load` event leaves the
  stream empty, and one after it leaves a bracket with no `unload`, each
  confirmed by watching the account degrade when the authoring point moves.
- The licensed combinations: an `Assistant` message carrying a `ToolResult`
  block is refused before submit, confirmed by watching it reach the recorder
  when the check is removed, and an `Assistant` message carrying an
  `UnrecoveredCall` block is admitted, confirmed by watching it refused when the
  acceptance arm is removed, per `weaver-traits-Spec` section 7.
- An unrecovered call is authored at the answer and handed to the loop, per section
  6.1, owed by the code act that answers #31: an answer whose `unrecovered` report
  holds two entries authors two `model.unrecovered_call` events in its order, after
  `model.output` and before `message.assistant`, whose `UnrecoveredCall` blocks hold
  the same fragments, and the turn call's outcome carries the report to loop 1.
  Confirmed by watching the test fail when the authoring is removed, when it moves
  after `message.assistant`, and when the report is dropped from the outcome. The
  event's payload is `weaver-trace-Spec` section 10's watch.
- An `UnrecoveredCall` block opens no execution exchange, per section 6: an emission
  holding one recovered call and one unrecovered opens exactly one exchange,
  confirmed by watching a second opened when the dispatch takes every block that is
  not `Text`.
- The elected tools alone cross, per section 6: a `run_python` call closes `Refused`
  in this crate where shell-con's grant names `write_file` alone, and crosses where
  the grant names it and no shell is granted. Confirmed by watching the first open an
  exchange when every shell-con tool is elected by the grant's presence, and the second
  close `Refused` when the send keeps the shell's condition.
- Each tool's clock as sent, per section 6: `sh` at 30 s beside a shell-con,
  `run_python` at the declared maximum, and `write_file` at 30 s or the maximum where
  lower, on both sides of 30 s. Confirmed by watching a row fail under one clock for
  every call, under the maximum for every shell-con call, and under 30 s for every
  `write_file`.
- The oversize call, per section 6: a call whose opening envelope is 65,536 bytes
  crosses whole, and one of 65,537 closes `Refused` with nothing sent and the turn going
  on, after a leave was heard as well. Confirmed by watching the turn lost when the
  judgment is removed, the call of exactly 65,536 refused when the comparison is `>=`,
  and the call read `Killed { by: unload }` when the judgment moves past the leave's
  branch.
- The turn's tool time, per section 6, on a clock the test drives: each call is sent on
  its own clock while the turn holds more, and on the remainder where it holds less; two
  calls of one round and of two rounds and two decodes spend one sum, containment time
  and the gate's refusals included; a call with 1 second left is sent and one with a
  millisecond less is refused with nothing sent, the turn going on to its answer; a
  refusal of this crate's own spends nothing; a new turn starts whole; after a leave the
  call reads `Killed { by: unload }`; and a kill at the remainder is worded apart from a
  kill at the call's own clock. Confirmed by watching a row fail when the greater is
  taken, when a call's time is not added, when the sum outlives its turn or is reset by
  a decode, when the least is moved by a millisecond, and when the two kills share their
  words.
- The elected schemas alone are assembled, per section 5, for every set of the three
  tools, each with its arguments, and they are the floor's text line for line, which is
  what admin prints. Confirmed by watching a case fail when the assembly ignores the
  grant, and when it changes a word of a schema. **The next bullet's tests, and those of
  a schema's clock, the turn's tool time and answer bound, stand in the floor with the
  text**
  (`weaver-types-Spec` section 5).
- The bounds a schema states, per `weaver-types-Spec` section 2.2: 60,000 bytes of code
  in `run_python`'s schema and of content in `write_file`'s; 60,000 bytes of plain text
  crosses beside the longest path, and the costs stated for escaped characters are the
  encoder's; and the path's limits are shell-con's own constants, read from its source,
  since no crate links shell-con. Confirmed by watching a row fail when either schema
  states another number, and when a limit differs from shell-con's.
- The answer's bound, per section 6 and `weaver-types-Spec` section 2.2: each schema
  states its own grant's `answer_bytes`, at two numbers and with the two grants apart;
  the words set before an outcome's text take at most the floor's 100 bytes and the
  longest takes them all; and each of this crate's own refusals and kills is at most
  1,024 bytes as a JSON string spells it, a name of control characters refused with
  every tool elected among them. Confirmed by watching a row fail when a schema's number
  is a constant or the other grant's, when a word is made longer, and when the name is
  quoted by `echoed` alone.
- The refusal's quote, per section 6: a long name is cut on a character boundary at 256
  bytes with the cut marked, on the record and in the tool-result turn. Confirmed by
  watching it fail when the name is quoted whole.
- Deterministic assembly: one working structure assembles one prompt,
  byte-identical across runs, confirmed by watching the comparison fail when
  iteration order stops being sequence order.
- The order of parts: a prompt assembled from an identity, one message, and one
  schema renders the three in that order, confirmed by watching the assertion
  fail when the render puts the schemas before the messages, and again when it
  puts the identity last. **The determinism bullet above sees neither move**,
  both reorderings being deterministic, which is why the order carries a watch
  of its own rather than riding the comparison. Retagged from `review` here,
  the election having named this test as the one not bought while the suite
  held it.

```graph
node: harness-path-shapes-pinned-by-doctest
kind: assertion
tag: compile-fail

edge: asserts
from: weaver-coordinator
to: harness-path-shapes-pinned-by-doctest
```

## 9. Open elections

Each names what settles it, and none is this Spec's to settle alone.

- **The executor, closed 2026-08-11 in the negative.** Loop 1's seat and the
  decode surface it composes against are chartered at section 6.1, and the
  runtime question they carried is answered by the streaming ruling of that
  date: the streaming path is served by `poll` waiting against the decode
  channel and the coordination listener, with the service serial and one turn
  in flight, so no runtime enters and section 1's no-runtime rule stands.
  Recorded as closed rather than deleted, this list naming what settled each
  entry, and the latency measurement of `weaver-traits-Spec` section 6 remains
  owed as a number rather than as a question that could reopen the rule.
- **Stop mechanics at the decoder is closed.** The stop lands at the token
  boundary, ratified at the token workflow's charter act of 2026-08-02 and
  carried at `weaver-spu-PRD` section 13.5, with the family's turn terminator
  made resident before the answer returns. Recorded as closed rather than
  deleted, this list naming what settled each entry.
- **The seat's criterion under a Gateless binding, closed 2026-08-31.**
  Section 6.2 carries the second criterion: the seat granted once at the
  run's opening, on the run itself as the work, the sealed preload having
  arrived owed its certification. The two criteria partition by binding and
  neither widens the other. `diagnostic-replay-loop` section 2 was the
  creditor and its entry clears with this act.
- **The tee back-pressure election, settled 2026-12-17 and recorded here as closed.**
  The weaver-admin service holds the stream for Weaver Web and, past its buffer, holds
  new turns or marks the gap, as Weaver Web set it (`weaver-admin-operator-contract`
  section 8.5.2), and section 4 reads the hold. The buffer's default is unmeasured: a
  measurement against a real consumer at a real rate stays owed, taken with the queue's
  high-water mark of `weaver-trace-Spec` section 12.
- **The fault payload's shape is closed.** The case set closed across all
  three organs on 2026-08-02 and the shape landed at `weaver-trace-PRD`
  section 3.2 as the floor's `fault-report`, so section 3's fault path is
  shaped and ungated.
- **The diagnostic recorder's surface, settled 2026-08-27 and recorded here as
  closed.** A diagnostic run authors a diagnostic-trace through
  `weaver-diagnostic`, this crate being the sole writer under either kind and the
  kind selecting the mechanism, per apex section 6 as ruled 2026-08-24. The shape
  this item held open is elected in `weaver-diagnostic-Spec` section 5: the member
  mirrors `weaver-trace`'s receive and submit surface and shares no type with it, so
  one call site here serves both mechanisms and the binding's kind selects the arm.
  What this Spec owes against that election is the arm itself, which the code act
  carries, this section holding the election rather than the implementation. An
  earlier form of this item had the measurement relayed outward to an assembler
  outside the agent, which the ruling replaced with the member composed inside.
- **The config read.** No chartered workflow reads the declaration from this crate, and
  the crate links no parser: admin reads the file at its inventory and what this crate
  receives is the enter, the sink's descriptor, and the loop's path on the worker's
  vector, per `weaver-admin-Spec` section 4. The tool set returns as the shell's
  grant and shell-con's on the enter (#29, `weaver-types-Spec` section 2), admin
  reading the declaration, and the permission mode is retired.
  **The sink half of this item closed the same date, per issue #311**, and the
  declaration names no sink since the operator's approval of 2026-12-17
  (`weaver-types-Spec` section 2). The coordinator loop never resolves a trace path: the
  descriptor is a connection admin's start step opens to the weaver-admin service's
  intake, and it crosses the coordination socket with `SCM_RIGHTS` (`weaver-admin-Spec`
  section 5).
- **Registered-service dispatch.** Blocked with `tool-trait`, per `weaver-traits-PRD`
  section 3.1. The shell's dispatch is chartered (section 6) and its election and
  confinement are #29's, and the permission-mode enforcement point is retired with the
  mode.
- **The satellite types.** `AdoptionFault`'s case set, `OrganChannel`'s
  exchange-surface spelling, `SpuChannels`' name, the licensing error's shape,
  `DecodeChannel`'s token send and receive surface, now chartered in section
  6.1, and the channel-state enum's name. Identifier and shape choices with no
  cross-crate consequence, listed so what this Spec leaves to a builder is
  complete rather than implied.
