# weaver-admin / operator - contract

**Status:** MERGED. In `main` and the source of truth. Written on the human's
ruling of 2026-08-01: the two external boundaries take contracts before any Spec is
written, this document and `weaver-gate-world-contract` in one act, and both are
blockers on the Spec phase. One party is an external principal rather than a crate,
which is the seam category `weaver-admin-PRD` section 10 held open, settled by that
same ruling.

**Date filed:** 2026-08-01
**Document ID:** `weaver-admin-operator-contract`
**Parent:** `weaver-agent-PRD`, invariant 5.3
**Editorial:** Per the Working Rules.
**Landing PR:** #533

---

## 0. What this document is

The agreement over the program's outward boundary, as the operator's rulings of
2026-10-03 on #50 draw it: the `weaver-admin` command lines a caller may run and the
answer each prints, how the program's one output leaves it and where it lands, and the
trace's way out to Weaver Web through the service (section 8.5). It is read alongside
`weaver-admin-PRD`, whose section 8 names the interface.

It carries no representation beyond the two format rulings of sections 2 and 3. Those
are stated here rather than in a Spec because the party on the far end is outside the
program and builds against this page and nothing else. What a field list contains is
the Spec's. What shape a message takes on the wire is this document's.

**The filename carries the `-contract` suffix like every contract, on the human's
correction of 2026-08-01.** A contract is named as one whatever its parties, per
Document Format section 2, and the external category is carried by the party prose
below and by the party-edge category the Format is owed per section 9, never by a
withheld suffix. An earlier form of this document withheld it as an
exclusion-by-naming mark and was corrected the same day.

```graph
node: weaver-admin-operator-contract
kind: document

edge: party
from: weaver-admin-operator-contract
to: weaver-admin
```

The second party is the operator, one person in the operator role, per
`weaver-admin-PRD` section 7: at a root shell a human holding sudo, and through a sudo
rule the operator installs, the service `weaver-admin-service` acting for that person
under the weaver-admin account, a system account and never the operator's, at the ask of
the box's admin-con (section 8). Human and machine accounts stay separate, on the
operator's ruling of 2026-10-03 on #50: the service holds only fixed lines, so it can
write none of the operator's files, and WeaverWeb's audit names the person while the
box's record names the service uid sudo reports. **One weaver-admin account serves every
agent on the box**, `weaver-admin`, on the operator's rulings of 2026-11-26, which move
the rule and the reader off the box's admin-con account, `weaver-admincon`, of the
rulings of 2026-11-10. It holds the fixed lines of each agent whose sudo rule names it,
and the service under it is the custodian of that agent's trace (section 8.5). The
admin-con account holds no rule, no group of an agent's and no role of its own, and
reaches the agent through the service's socket alone. Neither is in any gate rule, the
box's gate-con account being the one caller `weaver-gate-world-contract` section 1
names, so no account reaches another's door. Least privilege holds of what the
weaver-admin account can do and not of how many agents it reaches: it holds the agents'
fixed lines and their traces until Weaver Web takes them, and nothing else, for the
reason `weaver-admin-Spec` section 2 states. An agent laid before the gate's door,
whatever its rule names, has no gate group and is made again (`weaver-admin-Spec`
section 6). The graph carries no node for a principal outside the program, so the party
is named in prose and the missing category is registered rather than improvised.

## 1. The boundary

**This contract binds two crossings: the command lines and the trace's way out.** **The
command lines** are `weaver-admin <verb> <agent>` run as root, at a root shell or
through a sudo rule the operator installs as the box's own boundary, which names the
weaver-admin account and the exact command lines for this agent and allows no
caller-chosen argument, per `weaver-admin-Spec` section 2. An executed program is no
seam by the Working Process test, and what this contract fixes is which lines exist and
what each prints. **The wire between WeaverWeb and admin-con is no seam of the agent**
(`weaver-link-PRD`):
WeaverWeb sends admin-con an abstract verb, admin-con asks the service for it on the
service's socket (section 8), the service runs the one fixed command line it names, and
no command crosses a network. **The trace's way out** is a real crossing, on the
operator's approval of 2026-12-17: admin hands the program a connection to the service
as its sink and the program writes its record through it, the service holds the record
as its custodian, and the connector carries it to Weaver Web, which never calls in.
Neither side sees the other's interior (section 8.5, `weaver-admin-Spec` section 5).
**Section 8 states a third, the service's socket**, on the operator's rulings of
2026-11-26: the command lines and the trace's way out stand behind it, the service being
the caller of the one and the custodian of the other. None is network ingress, and none
breaches anything Gate holds, on the grounds `weaver-admin-PRD` section 3 states.

## 2. What crosses in

**A granted command line, and nothing else from the caller.** The verbs are `show`,
`validate`, `load`, `unload` and `stop`, each with the agent's name, on the operator's
rulings of 2026-10-03 on #50, and, as of A3.2 on the operator's rulings of 2026-10-06 on
#1, `save-point`, which takes a save point of the running agent and publishes it at
once, `restore`, which names the save point the next load restores, the one the caller
names on its standard input since version 4 (section 8.12), and `force-unload`, the
unload that stops the work and keeps the state: it waits for no turn and runs no
wind-down, takes the leave save point all the same, and comes down without it, the loss
recorded, only where it cannot be taken, per section 4 and `weaver-admin-Spec` section
3, the forced unload. **Which lines a caller may run is the rule the operator
installs**: an observer's rule grants `show`, and an operator's adds `validate`, `load`,
`unload`, `stop`, `save-point`, `restore` and `force-unload`, the role split of #50
mapped onto command lines. Since the Python loop's act, on the operator's words of
2026-11-29, an observer's rule also grants `read-loop`, and an operator's `install-loop`
(section 8.9). Since the gate-con act, on the operator's rulings of 2026-11-25, an
operator's rule also grants `gate-request` and `gate-adopt` (section 8.11), and an
observer's neither. Since the administrative path's act, on the operator's ruling of
2026-12-02, an operator's rule also grants `seed`, and both roles' rules grant
`read-prompt` and `list-save-points` (section 8.12). Since the precision act, on the
operator's ruling of 2026-12-09, an operator's rule also grants `check-model` (section
8.13), and an observer's does not. Since the declared schema's act, on the operator's
rulings of 2026-12-11, `seed` is renamed `install-state`, and an operator's rule also
grants `install-state` and `lay-schema`, beside `seed`, which stays `install-state`'s
alias while the service speaks version 8 to 12 (section 8.16), and an observer's
grants none of the three. Since the held turn's act, on the operator's ruling of
2026-12-16, an operator's rule also grants `release-turn` and `refuse-turn` (section
8.17), `install-tables` (section 8.18) and `set-conversation` (section 8.19), and an
observer's none of the four. Since the named loops' act, on the operator's approval of
2026-12-17, an operator's rule also grants `remove-loop` (section 8.9), and an
observer's does not. Since the replay's act, on the operator's rulings of 2026-12-30, an
operator's rule also grants `replay` (section 8.21), and since the act of the save
points kept, on the operator's approval of 2026-12-29, `keep-save-points` (section
8.22), and an observer's neither. Since the fork's act, on the operator's approval of
2026-12-31, an operator's rule also grants `fork` and `end-fork` (section 8.23), and an
observer's neither. Nothing else crosses in: no argument the caller
chooses, no standard input but `install-loop`'s, which carries the loop's text in
section 8.9's
frame, `gate-adopt`'s, which carries the console's answer in section 8.11's,
`install-state`'s and its alias `seed`'s, which carry the prompt's text or the agent's
state in the frames of sections 8.12, 8.14 and 8.16 or the series of section 8.20,
`lay-schema`'s, which carries the
schema file's bytes in section 8.16's, `restore`'s, which carries the save point's name,
and `release-turn`'s and `refuse-turn`'s, which carry the held turn's run and turn in
section 8.17's line, `install-tables`'s, which carries the nine tables in section 8.18's
frame, `set-conversation`'s, which carries the channel and its conversation in section
8.19's line, `remove-loop`'s, which carries the loop's name in section 8.9's line,
`replay`'s, which carries a finished run's turns in section 8.21's frames,
`fork`'s, which carries the turns of the run that stands or of a finished one in the
same frames (section 8.23),
`keep-save-points`', which carries a number or one mark in section 8.22's line, and
no claim of who asked. **The cause the record carries is the uid sudo
reports**, and which person asked is WeaverWeb's record and never the agent's. **The
rule opens no login session for these lines**, on the operator's confirmation of
2026-10-03 on toddwbucy/WeaverWeb#15: sudo's `pam_session` is off for the rule's user
(`Defaults:weaver-admin !pam_session`). Since the operator's ruling of 2026-11-07 on
#166 the placement is admin's own step, which leaves any session's containment, so a
session would no longer break the agent's lifetime. It stays off because none is needed
and the granted rule does not change. A requirement on the boundary is declared and
checked: **every constituent sits inside the agent's own root-owned delegated scope,
which admin makes for the load**, in the agent's containment admin makes beneath it, and
the invoker verifies after a load that every constituent `show` names sits there. **The
host must let admin make that scope, delegated, root's, and admitting a child
containment that root makes**, or the load refuses `BoundaryUnverified`. Root's means
owned by root, the scope and every containment above it, so no account but root can move
the agent's processes out of the agent's containment (#166's guard, the operator's
ruling of 2026-10-15). Admin makes the scope the same way whoever invoked the load, so a
load from the service's unit stands as an operator's does. Every loaded agent stands
only as long as the service does, which holds its record: a stop or restart of the
service ends every loaded agent's run (section 3). This reverses #166's guarantee that
the service's restart ends no agent. Where the scope stands, its slice, and the request
that makes it are `weaver-admin-Spec` section 6.1's. No work prompt, turn, task, or run
crosses, per apex section 6. The system prompt is state, and it crosses only as
`install-state`'s input or its alias `seed`'s. The turns that `replay` carries are a
finished run's record, generated again and compared, and none of them is work.

**The invoker's execution context reaches admin and the agent it starts**, whatever
cgroup they run in: a move changes no privilege, capability, namespace, mount, filter
or resource limit. So the invoker's context must leave the program what it needs: no
`NoNewPrivileges`, under which sudo cannot gain root, a capability bounding set that
does not narrow root's (or one the operator has measured to suffice, the scope's
request included), no system call filter, an address family filter that admits
`AF_UNIX`, no private or read-only view of `/sys/fs/cgroup`, `/run`, the agent's
territory, the admin config root or the stack's prefix, and resource limits sized for
the agent, model loading included, or unset. The invoker's cgroup limits no longer
contain the agent, which runs in its own scope. That is the invoker's install's to
provide (the operator's ruling of 2026-11-09 on #166).

**On a trace connection, two kinds of line**: `from`, naming the first line of the
agent's feed the connector wants, and `taken`, naming the last line Weaver Web has
stored (section 8.5.3). Neither reaches the agent.

The record is one-way by construction, so what an operator decides after reading it
re-enters by a command line rather than by answering on this boundary.

## 3. What crosses out, and its format

**The output stream, which is the program's one output.** Per the human's ruling of
2026-08-01: the program tees the exact content of the working structure to an NDJSON
stream, one event per line, authored against the durable event schema `weaver-trace`
owns. On the operator's approval of 2026-12-17 the stream goes to Weaver Web, its one
customer, through the service (section 8.5). **Durability is Weaver Web's and not the
program's**: retention, indexing, persistence and every view built on the record are
Weaver Web's, and the decision to keep a trace is the operator's, made there. The
program holds no trace on disk, and every agent sends its trace.

**What the program promises is the tee, and the promise states its own bounds.** What
reaches the stream is in order and identical in content to what the working structure
holds. What can fail to reach it is bounded and named, and section 8.5.5 lists every
case. The writer's queue trails the working structure and its tail is forfeited to
process death, per `weaver-trace-PRD` section 4.2, an abrupt exit covering nothing the
queue still held. And the service holds the lines Weaver Web has not taken in RAM alone,
so a service that stops, or a machine that loses power, loses them (section 8.5.5). When
Weaver Web falls behind, the agent holds by default and loses nothing while the service
stands, but at an unload that outlasts its deadline (section 8.5.5), or, where Weaver
Web set `mark_gap`, drops what does not fit and marks the gap (section 8.5.2). Nothing
is ever shed silently: a stream that lost events says so in the stream, so a record with
no marks and a record that lost something are never confusable, and a silent drop is a
broken build rather than a policy.

**Where the stream lands is fixed, and no declaration names it.** Admin connects the
stream to the service under root, the role's principal, at every load
(`weaver-admin-Spec` section 5): the program writes the stream and holds no opinion
about what stands behind the handle. The declaration names no sink, and one that still
names `trace-sink` refuses. **The declaration itself lives in the agent's territory**,
root's, on the operator's ruling of 2026-10-07 on #1: the operator writes it, the
weaver-admin account reads it and never writes it, and admin reads it only as part of
the territory it has judged. Its path, how the operator edits it and how each party
reaches it are `weaver-admin-Spec` section 9's.

**Custody survives the ruling and survives the recut.** The agent principal does not
reach the stream once written: the service holds it under its own account, and sends the
worker nothing of it (`weaver-admin-Spec` section 5), so the record's exclusion of the
agent does not depend on who persists it. What the recut of 2026-08-05 changed is the
principal holding the handle, from a service account to root, which narrows the set of
parties that can reach the record rather than widening it. What it did not change is the
direction of the exclusion: the agent writes through a handle and reaches nothing behind
it.

**For a command line, one answer object on standard output**: one `lifecycle-answer` or
one `lifecycle-refusal` in the floor's rendering, the exit status agreeing with it, per
`weaver-admin-Spec` section 2. `read-loop` alone writes more: its object on one line
and, where the object names a laid loop, exactly the file's bytes after it
(`weaver-admin-Spec` section 4). That pair, the granted lines and the output each
prints, is this repository's interface to a connector, and nothing else is. **Its bounds
are named.** The object is at most 64 KiB. Exit 0 is an answer and 1 a refusal, and any
other status, or a status with no object, is a fault the caller answers by reading the
next `show`. **`show` names the run's constituents** where a run holds the agent's run
lock, on toddwbucy/WeaverWeb#15: the process id of every one of them, the worker and the
state member, so a caller can check that each sits in its own containment at every load.
They are absent where no run stands. **`Unloaded` means nothing resident**, and `show`
prints it only once the run lock is free and no process of an ended run still stands
(`weaver-admin-Spec` section 6.1), printing `InTransition` naming them where one does.
While any constituent still holds it and no worker answers, a run that never entered or
one ending, `show` prints `InTransition` with the constituents named
(`weaver-admin-Spec` section 5), in the answer's optional `constituents` field
(`weaver-types-Spec` section 3.1). Standard error carries human-readable diagnostics no
caller parses. A `load` answers once the agent is up or refused, within admin's own
bound of 900 seconds by default on the agent's start, which a caller's bound must
exceed, after any publication of recovered files from an unclosed run, which is bounded
by their size and not by time. A load whose agent does not start inside that bound rolls
back before it answers, within the rollback's bound `weaver-admin-Spec` section 3 states
(a load's rollback), which includes the wait for the agent's processes to end. **An
invocation finishes even when its caller disappears**, its outcome recorded in the
agent's `admin.log`, so a caller that gives up reads the outcome from the next `show`.

**`show` also says two things of the agent's files**, each beside the members above and
absent where it does not apply (`weaver-gate-shell-con-contract` section 6). Of a loaded
agent with a shell-con, `files` is what shell-con told of its store at the lay or at its
last save, whichever came later: `{"list":"<64
hex>"|null,"folder":n,"store":n,"limit":n,"room":n}`, counts in bytes, `limit` being
`store-bytes` and `room` what one more save may add. It is absent where shell-con's file
of them does not stand in that form. Where the latest save point names a list and the
declaration elects no tool of shell-con's, `files_not_laid` is that list's SHA-256 in
lowercase hex, whether the agent is loaded or not.

**`show` also says how far behind the drive is in writing state's changes**, on the
operator's approval of 2026-12-29 (`weaver-state-Spec` section 3.1). The answer has the
member `changes`, on every version of the service, beside the members it has:

```json
{"kind":"state","state":"idle","load":{...},"constituents":[...],"changes":{"bytes":18204,"count":31,"oldest_ms":420}}
```

- `bytes` and `count` are what landed in state's memory and is not on the drive yet.
  Both are 0 where the drive has everything.
- `oldest_ms` is the age of the oldest change that waits, in milliseconds. It is absent
  where none waits.
- `stopped` is there only where the writer has stopped, and says why, for a person to
  read. **Nothing more of that run reaches the drive before the next save point**, and a
  crash before it loses what landed since.
- **`changes` is absent during a turn**, since no turn waits for a figure, and where the
  state member keeps no changes file or did not answer. Its absence says nothing of the
  drive.

**`validate`'s answer carries the words that tell the model its tools**, on the
operator's ruling of 2026-12-25 that the seated system prompt carries them and admin
prints them. An agent whose declaration elects a tool answers:

```json
{"kind":"validated","tool_text":"{\"description\":\"...\",\"name\":\"sh\",\"parameters\":{...}}"}
```

- **`tool_text` is one JSON string, and the text is that string decoded**: a reader
  parses the object and takes the member's value, never the escaped bytes of the line.
  The decoded text is what is seated, byte for byte.
- **It holds one line for each elected tool**, in the order `sh`, `run_python`,
  `write_file`: one JSON object with `name`, `description` and `parameters`. One line
  feed stands between two lines, and **none stands after the last**. It is ASCII with no
  other control character, so a prompt may hold it as it is (section 8.12).
- **It carries this agent's numbers**, the ones its declaration resolves to: each call's
  clock, the tool time one turn's calls share, the most text a call may hold and the
  most of an answer the model is given.
- **The member is absent where the declaration elects no tool**, so that answer is
  `{"kind":"validated"}`. A reader takes `kind` and never compares the whole object.
- **It is admin's answer on every version of section 8**, whose `ran` carries the object
  untouched (section 8.4): no ask, grant or version is added for it.
- **Its size** is under 4 KiB for all three tools as the answer spells it, against the
  64 KiB the object may take. It counts toward the prompt's 32768 as any text does.
- **It is the tools' schemas and no more**: how a model writes a call, and any marks its
  family's template puts around its tools, are not in it (`weaver-types-Spec` section
  2.2).
- **Whoever writes the prompt puts it in**, and admin puts nothing in and checks
  nothing: a prompt installed without it is accepted, and the model then is told of no
  tool. Where the declaration's bounds change, or a new stack is installed, the prompt
  still says the old words until the text is read and the prompt installed again.
- `admin.log` names the text by sha256 and byte count and never holds it, its outcome's
  `kind` `validated` as before.

**The agent's lifetime is its own scope's**, on the operator's ruling of 2026-11-07 on
#166, which replaced the binding to the containment a load ran in (the rulings of
2026-10-03 on #72 and of 2026-10-14 on #111): the root-owned delegated scope admin makes
for the load (section 2, its making `weaver-admin-Spec` section 6.1's). It is enforced
by that scope, and the program depends on no supervisor for it. The agent lives until
`unload`, `force-unload`, root stopping its scope, or its own processes ending. The
invoker's end ends neither the agent nor a start step already in its scope, so the
binding under which stopping an agent's admin-con stopped that agent
(toddwbucy/WeaverWeb#15) is reversed, and a connector's restart ends no agent. **The
service's stop or restart is the one end that does**, on the operator's approval of
2026-12-17: the service is the custodian of every loaded agent's record, so its end
fails each run's next record, and that run's service ends unclean, as an organ death
ends it, answering no `Left` (section 8.5.5). This reverses #166's guarantee that the
service's restart ends no agent. **The install refuses to restart the service while any
agent is loaded**, on the operator's answer of 2026-12-17: `update-stack.sh` names each
loaded agent and restarts nothing, and the operator unloads first, which also lets
Weaver Web take each agent's trace. A unit per agent stays later fleet work. A dropped
invocation still runs to completion, per the bound above. Three consequences are the
invoker's to build against: a stop of the scope is an unclean stop whose next load
resets to the latest save point, the invoker's execution context reaches the agent
(section 2), and the invoker's cgroup limits do not. Admin sets no resource limit on the
scope, so the host's defaults apply, and a limit across the agents' scopes is later
fleet work. The service's units are act one's code stack's (section 8.4 states what they
must meet).

**On a trace connection, the agent's feed**: its lines in number order, each chained to
the one before by sha256, the record's own events among them byte for byte, with `gone`
and `idle` as section 8.5.3 states. A line stays held until Weaver Web reports it taken.
A reader places an act of its own by the trace's own events, the act's event.

**The stream is also the program's one fault carrier,** per the fault-carrier
ruling of 2026-08-01. A fault the worker survives rides it as the `fault` event of
`weaver-trace-PRD` section 3.1, in order with everything else, and the operator's
tooling keys on the fault fields for its own purposes. There is no second alert
path anywhere in the program, and tooling that decides a fault warrants action
comes back by running a verb, per section 6.

## 4. Ordering

- The stream is ordered by the writer's queue and trails the working structure, with
  no cadence to elect and no window to tune.
- The stream's order is independent of any invocation's lifetime. An operator's verb
  answers and its process exits while the stream continues, because the writer is
  the worker's and the stream is held by the service (section 8.5).
- The request-ordering rules this section carried retired with the socket. What
  ordered two asks was one connection serving them in turn, and what orders them now
  is that each is a process the operator starts, per `weaver-admin-Spec` section 3.

### 4.1 What each command line answers, in each state of the agent

**The agent's lifecycle is the lifecycle state table** approved by the operator on
2026-10-09, recorded on #1, which `weaver-admin-Spec` section 3 holds: its states S0 to
S11 and invariants I1 to I9 are that section's, cited here by their ids. This
subsection is the table read from the caller's side: what each granted line prints in
each state. Where it and the table disagree, the table holds. A caller never names a
state; it reads `show` and acts on what it prints.

| State | `load` | `unload` | `force-unload` | `save-point` | `restore` | `show` | `install-state` |
|---|---|---|---|---|---|---|---|
| S0, down, clean | the load's answer, or its refusal | `Unloaded`, nothing to do | `Unloaded`, nothing to do | `OutOfOrder` | `RestoreNamed` | `Unloaded` | the install's answer, or its refusal |
| S0d, down, a run ended without closing | as S0, the load recording the reset, or `AgentRunning` naming them where processes of the ended run are still standing (`weaver-admin-Spec` section 6.1) | ends any process of the ended run still standing, then publishes the save points the run left as recovered, then `Unloaded`, or `SavePointNotTaken` naming `published` where that fails. The marker is left as it stands, and the next load records the cause it carries (`NoCleanUnload` where the run was left open, `ForcedUnload` where a force closed it) | ends them and publishes the same way, then `Unloaded`, or refuses as `unload` does. The marker is left as it stands, a force on an agent already down having ended no run, and the next load records the cause it carries | `OutOfOrder` | publishes the save points the run left as recovered first, as `load` does here, then `RestoreNamed`, so no recovered save point outranks the name; `AgentRunning` or `SavePointNotTaken` naming `published` as `load` and `unload` refuse here | `Unloaded`, or `InTransition` naming the processes of the ended run still standing | as S0, the install first publishing the save points the ended run left as recovered, as `load` does here, ending nothing, or `AgentRunning` naming the processes of the ended run still standing, as `load` refuses |
| S1, loading | `InvocationInFlight` | `InvocationInFlight` | `InvocationInFlight`, a load being no unload to join | `InvocationInFlight` | `InvocationInFlight` | `InTransition` | `InvocationInFlight` |
| S2, serving at rest | `AgentRunning` | the graceful unload, below | the forced unload, below | `SavePointTaken` | `AgentRunning` | `Idle` | `AgentRunning` |
| S3, serving, a turn in flight | `AgentRunning` | the graceful unload, after the turn | the forced unload, the turn cancelled | `ActivityNotAtRest` | `AgentRunning` | `Active` | `AgentRunning` |
| S4 to S7, a graceful unload in progress | `InvocationInFlight` | `InvocationInFlight` | joins, below | `InvocationInFlight` | `InvocationInFlight` | `InTransition` | `InvocationInFlight` |
| S8a, an unload concluding | `InvocationInFlight` | `InvocationInFlight` | waits for the unload to finish, then answers as `show` would: `Unloaded` once nothing of the agent stands | `InvocationInFlight` | `InvocationInFlight` | `InTransition` | `InvocationInFlight` |
| S8b, the worker gone with no answer (it died), a process still holding the run | `AgentRunning` until the run ends, then as S0d | ends what still holds the run, then publishes what the run left as recovered. The next load records `NoCleanUnload` | the same as `unload`, the marker left as it stands | `OutOfOrder` | `AgentRunning` until the run ends, then as S0d | `InTransition` with the run's processes named while a process holds the run, and after that while any process of the agent stands, naming those. `Unloaded` only once none does | `AgentRunning` until the run ends, then as S0d |
| S9, an unload stopped at its save point | `AgentRunning` | retried: the save point, then down | the forced unload | `SavePointTaken` | `AgentRunning` | `Idle`, the gate lowered | `AgentRunning` |
| S10, a force in progress | `InvocationInFlight` | `InvocationInFlight` | `InvocationInFlight` | `InvocationInFlight` | `InvocationInFlight` | `InTransition` | `InvocationInFlight` |
| S11, a silent worker being ended | `InvocationInFlight` | `InvocationInFlight` | `InvocationInFlight` where a force is ending it; beside an `unload` ending it, joins, below, and ends it beside the unload, the second ending changing nothing | `InvocationInFlight` | `InvocationInFlight` | `InTransition` | `InvocationInFlight` |

**The table is for one command at a time** (`weaver-agent-PRD` section 6.1, the
operating envelope): a caller issues one command and waits for its answer, the one
admitted overlap being `force-unload` joining an `unload`. **A command killed
mid-command is outside the envelope** and gets no takeover: the run finishes or dies on
its own, and a later command finding the agent's lock free mid-transition answers
conservatively (`weaver-admin-Spec` section 3, outside the envelope): `load` refuses
`AgentRunning`; `unload` refuses `OutOfOrder` where a leave is already in progress, or
ends a run whose agent no longer listens; `force-unload` ends whatever stands, marking
it forced where it ended a live agent mid-unload, and leaving the marker as it stands
where the agent had already died (S8b), the crash and not the force having ended the run; `save-point` refuses `OutOfOrder`. The next load recovers any save point
left in the room, and its reset may be conservative but is never clean where the state
was not kept.

`restore` names the save point the next load restores while the agent is down, and
answers `AgentRunning` while a run holds the agent (S2, S3, S9, and S8b until the run
ends), since the run's own leave would publish over the name; the live restore is A5's.
**`install-state` is answered only while the agent is down** (S0 and
S0d), since it stands a run of its own under the `Seeding` binding and holds the run
lock for it (sections 8.12 and 8.16, `weaver-admin-Spec` section 6), and its alias
`seed` answers as it does in every state. **`lay-schema` is answered only while the
agent is down, as `install-state` is**: it takes the invocation lock and the run lock,
refuses `InvocationInFlight` and `AgentRunning` wherever `install-state` refuses them,
stands no run, publishes nothing and changes no state of the table (section 8.16).
**`install-tables` is answered only while the agent is down, as `install-state` is**:
it takes the invocation lock and the run lock, refuses `InvocationInFlight` and
`AgentRunning` wherever `install-state` refuses them, and stands a `Seeding` run that
publishes a save point, as `install-state`'s does (section 8.18). From S0d it first
publishes the save points the ended run left as recovered, as `install-state` does
there, so none of them outranks the save point it publishes.
**`keep-save-points` is answered in every state where no invocation holds the lock**, a
run standing or not: it takes the invocation lock alone, refuses `InvocationInFlight`
where the table shows one holding it, and changes no state of the table (section 8.22).
`stop` and `validate` take the invocation lock as every
line does but `show`, which takes a shared hold, and `read-loop`, `read-prompt`,
`list-save-points`, `release-turn` and `refuse-turn`, which take none, so each refuses
`InvocationInFlight` wherever the table shows an
invocation holding it (S1, S4 to S7, S8a, S10, S11); a `stop` in S9 answers `AtRest`,
and in S8b, where no invocation holds it, both take the free lock: `stop`, no worker
listening, refuses `Unanswered` once the dial's bound passes, and `validate` answers as
it does in any state, starting nothing. The
lock is taken before the state is read, so a line that meets a held lock refuses
`InvocationInFlight` whatever the state behind it. `install-loop` takes the invocation
lock as `validate` does, so it refuses `InvocationInFlight` wherever the table shows an
invocation holding it, and lays the loop in every other state. A running agent goes on
with the loop its load read, and the next load runs the one laid. `remove-loop` takes
the invocation lock as `install-loop` does, refuses `InvocationInFlight` where it does,
removes the loop named in every other state and changes no state of the table: a
running agent goes on with the loops its load read. `set-conversation`
takes the invocation lock as `install-loop` does, refuses `InvocationInFlight` where it
does, keeps its setting in every other state and changes no state of the table
(section 8.19). `gate-request` and
`gate-adopt` take the invocation lock as `install-loop` does, refuse
`InvocationInFlight` where it does, and change no state of the table. `check-model`
is answered only while the agent is down, as `install-state` is:
it takes the invocation lock,
refuses `InvocationInFlight` where an invocation holds it and `AgentRunning` wherever
`install-state` refuses it, and changes no state of the table (section 8.13). `read-loop` takes no
lock and answers alike in every state. Beside an install it reads the file from before
the install's rename or from after it, whole. **`release-turn` and `refuse-turn` take no
lock, read no state and change no state of the table** (section 8.17). Each dials the
worker, and its answer is what the dial meets, in any state. A worker holding the turn
(S3) answers `TurnReleased` or `TurnRefused`. A worker that holds no such turn answers
`NotHeld`, and so does a refusal of the dial `OutOfOrder`, as while a leave is pending
(`weaver-admin-coordinator-contract` section 2), the leave having refused any hold. Where no
worker accepts the dial or replies within 10 seconds, the agent down among them, it
refuses `Unanswered`.
`show` alone reads the agent's lifecycle beside a holder, and
what it prints is one ladder (`weaver-admin-Spec` section 3): `InTransition` at once
where another command holds the agent; otherwise the agent's own word where it answers
(`Idle` or `Active`, or `InTransition` while an unload is in progress); `Unanswered`
where it accepts and does not answer in time, a worker wedged; `InTransition` with the
run's processes named where no agent listens and a process still holds the run, a run
that never started or one ending. It prints `Unloaded` only once nothing holds the run
and no process of the agent stands. **Every `Unloaded` this section names is printed only once
nothing of the agent stands** (`weaver-admin-Spec` sections 3 and 6.1): where its
processes do not all end within the containment bound, the command refuses
`WorkerWouldNotExit` in its place and publishes nothing (section 5).

**`unload` drains, winds down, saves, then goes down** (`weaver-admin-Spec` section 3,
the graceful unload). It may take the length of the turn in flight and one generation
more: from its first step the agent takes no new request, each one it had admitted and
not started refused on its own connection with `Unloading`, "the agent is unloading" (S4
x dialer request); the turn in flight finishes what it can without further input, and a
tool call it has out is interrupted, its return recorded interrupted by the unload and
re-runnable after the reload, unless its result was already on its way, which stands, is
delivered and is never re-run (S4 x tool return); the agent then writes one wind-down
turn summarizing where the work stands, for the reload (S5); then the gate closes and
the leave's save point is taken. The `unload` holds the invocation lock throughout (I1).
It prints `Unloaded` with the marker closed, so the next load records no reset; or,
where the unload stayed graceful to the miss, `SavePointNotTaken` naming the leg the
save point missed, `files` with its word where the save of the agent's files missed, the
run left standing at rest with its gate closed, for a retried `unload`, a `save-point`
and then an `unload`, or a `force-unload` (S9), while one that turned forced, by
`weaver-admin-Spec` section 3's definition of `forced` (directed forced, joined, a
declared bound passing, or a dead gate or SPU), comes down without it, prints `Unloaded`
with the marker `Forced`, and the next load records `ForcedUnload`; or
`SavePointNotTaken` naming `published`, the run ended and its save point standing
unpublished, so the next load records `NoCleanUnload` and recovers the file (S0d).

**The graceful unload has no time bound unless the agent declares one**, on the
operator's ruling of 2026-10-09 recorded on #1: the drain and the wind-down are
unbounded by default, and `force-unload` is the caller's recourse (I3). An agent may
declare `drain-bound` and `wind-down-bound`, in seconds, in its declaration's
`[lifecycle]` table, per `weaver-types-Spec` section 2; past a declared bound the leave
turns forced, the record naming no `forced_by` and keeping the `unload`'s caller as the
leave's cause, and the `unload` concludes as a forced leave does. With no bound
declared, or one alone, the `unload` waits for the agent's answer with no deadline, and
a caller's own timeout must allow for that; with both declared it waits their sum and
the leave's bound, 150 seconds or 270 where the agent elects a shell-con tool, then
escalates as `weaver-admin-Spec` section 3 states. The escalation's waits, the wait for
the agent's processes to end at the run's end (`weaver-admin-Spec` section 6.1) and the
publication after the answer come on top, their total stated once in `weaver-admin-Spec`
section 3. **For an agent that elects a shell-con tool `load`, `save-point` and `unload`
may each take 120 seconds longer**, and `force-unload` at most 352 seconds in place of
232, the publication apart (`weaver-shell-con-Spec` section 12.3), so a caller's timeout
for such an agent allows for it.

**`force-unload` always ends the run, alone or joining an `unload`** (I3).
- **Alone** (S2, S3, S9): the gate closes at once
  and every request it holds is recorded refused and its connection closed; the turn in
  flight is cancelled and recorded as a stop for the unload; no wind-down runs; the
  leave save point is taken as at any unload. It prints `Unloaded`, or, where the agent's
  processes do not all end within the containment bound, refuses `WorkerWouldNotExit`,
  publishing nothing and answering no state. Where the save point
  published, the marker closes and the next load records no reset; where it could not
  be taken, the marker stands `Forced` and the next load records `ForcedUnload`; where it
  was taken and did not publish, the force has still ended the run, but it refuses
  `SavePointNotTaken` naming `published` with the marker left open, so the next load
  records `NoCleanUnload` and recovers the file (I4).
- **Beside a graceful `unload`** (S4 to S7): it joins without the lock, turning the
  pending leave forced from where it stands, and the record names both callers, the
  `unload`'s as the leave's cause and, as `forced_by`, the first force's that turned it
  forced while it was still graceful (I2), a later force, or one joining a leave a
  declared bound already turned forced, named nowhere. Every caller the agent answers concludes
  the same way (`weaver-admin-Spec` section 3, the conclusion): the `unload` holding the
  lock first, publishing and closing the marker, and the force after it, finding the run
  concluded and changing nothing (I1); each prints only once the run lock has freed,
  never on the agent's answer alone, so `Unloaded` means no process of the agent still runs. From
  S7 on, the leave's outcome being fixed, the join adds nothing to it and concludes the same way,
  and once the agent no longer listens it waits for the unload to finish: at most the
  leave's bound and then the escalation while the agent's processes still hold the run,
  and
  with no deadline once they are gone and the unload is publishing, a publication taking
  as long as its copy does. It then answers as `show` would, `Unloaded` where nothing
  of the agent stands, nothing being resident: ending the run was its job, and whether the unload's save point
  published is the unload's own answer and the marker's, for the next load.
- **Beside any other command** (a load in S1, its rollback included, a `save-point`,
  another force): it refuses `InvocationInFlight` and takes over nothing, one command
  at a time being the caller's to keep (`weaver-agent-PRD` section 6.1). **It knows the
  command by the verb the lock's holder records beside the lock**, never by guessing
  from the agent's answers (`weaver-admin-Spec` section 3, the invocation lock). A `show`'s
  brief shared hold is waited out, as by every command.
- **On a worker that answers nothing** (S11): a join unanswered within the leave's bound
  ends
  the run's processes without the lock (I3), and only then writes the marker `Forced`,
  by `weaver-admin-Spec` section 4's marker-write rule. The `unload` holding the lock is answered no `Left`,
  so it concludes nothing and releases the lock, and the marker stands `Forced`, the
  escalator's. The force prints `Unloaded`, or `LockHolderUnknown` or `WorkerWouldNotExit`
  where the escalation cannot end the run, per section 5.

**A caller whose invocation is killed mid-command is outside the envelope**
(`weaver-agent-PRD` section 6.1): no later command takes over its work. The run finishes
or dies on its own, `force-unload` ends whatever still stands, and the next load
publishes any save point left in the member's room as recovered and records the reset
the marker carries, `NoCleanUnload` where the state was in fact kept being a
conservative label with nothing lost (`weaver-admin-Spec` section 3, outside the
envelope).

## 5. Failure

**At the sink, two failures.** A sink that cannot be opened, the service not standing or
refusing the intake, refuses the load `DescriptorsUnusable` naming the service
(`weaver-admin-Spec` section 5). A sink that fails mid-run, the service stopping or
dying, fails the run's next record, and its service ends (`weaver-coordinator-Spec` section
4): a run does not serve on without its record. So a stop or restart of the service ends
every loaded agent's run (section 3). A Weaver Web that falls behind is neither: the
agent holds or marks the gap, as Weaver Web set it (section 8.5.2).

**At a command line, the floor's refusals**, per `weaver-admin-Spec` section 3: a verb
arriving while another invocation holds this agent's invocation lock refuses
`InvocationInFlight` before touching anything, `force-unload` alone excepted, which
joins, waits or escalates per section 4, and `show` then answers by the ladder above. A
second `load` of a running agent answers `AgentRunning` and touches nothing, a load
never ending an existing run, whether or not that run ever entered. **A part that the
agent needs and that is not there yet refuses `NotReady`**, on the operator's approval
of 2026-12-30: a disk, the card's driver or a card, named in `missing`, with `needed`
and `found` beside `card` (`weaver-admin-Spec-vm-environment` section 1). Nothing was
started, and the same ask may go through once the part is there. A reader made before it
meets a refusal of a kind that it does not know. **A further model that the declaration
names and that does not stand refuses `ConsultRefused`**: `name` is its entry under
`consults` and `reason` the refusal that the same failure of the decoder gives, as
`{"kind":"consult_refused","name":"second","reason":{"kind":"device_cannot_admit"}}`.
The load is rolled back, and a reader made before it meets an unknown kind as well. A
declaration that still names `trace-sink` refuses `ConfigInvalid` naming `trace-sink`.
An `unload` or a
`force-unload` that finds the run lock held by no process of the agent's scope signals
nothing and refuses `LockHolderUnknown`, saying on standard error how root finds the
holder, and one whose worker still holds the run lock after the escalation refuses
`WorkerWouldNotExit` and answers no state. An `unload` whose leave save point was
reported and did not publish refuses `SavePointNotTaken` naming `published`, admin's own
leg, and leaves the marker open for the next load's reset, per `weaver-admin-Spec`
section 3: unlike every other leg, the run has ended and the save point stands
unpublished in the member's room. A `save-point` whose publication does not land refuses
`SavePointNotTaken` naming `published` too, the run still open, and so does one whose
report names another run than the one the marker stands open on: its file is published
as recovered, never as this run's save point, so no save point of this run was published
(`weaver-admin-Spec` 3.0, the `save-point` verb's publication; #140, S17).
**`SavePointTaken` is the hash-confirmed write** (#157): the verb answers it only once
the save point's published copy has been read back through the territory's
`save-points/` and digests to its manifest line, the digest the answer's report carries,
and a copy that does not read back refuses `SavePointNotTaken` naming `published`, as
does an `unload` whose leave save point fails the same read-back; a `load` whose
publication meets one refuses `BoundaryUnverified`, as on any save point left in the
room. The read-back proves the published file's bytes, as the kernel serves them, digest
to the line; durability on the device rests on the syncs `weaver-admin-Spec` section 6
makes before it. **A member's room past 4096 finished names refuses
`BoundaryUnverified`** at every verb that publishes (a `load`, an `unload`, a
`save-point`), until the operator clears it (`weaver-admin-Spec` section 6; #140, S16).
**Containment refuses in these ways** (`weaver-admin-Spec` section 6.1, #111). A `load`
on a box without a containment that admits a child made by root and ends all of its
processes at once (the floor is `weaver-admin-Spec` section 6.1's), one for which admin
cannot make the agent's scope and read itself inside it within the bound
`weaver-admin-Spec` section 6.1 states, or one whose scope is not delegated, not root's,
or admits no child, refuses `BoundaryUnverified`, naming what is missing. A `load`
meeting processes of an ended run still standing, in the agent's scope or its
containment, refuses `AgentRunning`, naming them, for `unload` to end. An `unload` or
`force-unload` whose agent's processes do not all end within the containment bound
refuses `WorkerWouldNotExit`, naming them, and answers no state. Any verb after a load
that finds, in the recorded place, a containment other than the one that load made
refuses `BoundaryUnverified`, naming both, and acts on nothing. A recorded containment
found gone was already removed, so a `load`, an `unload` or a `force-unload` clears the
stale record and goes on, and `show` reads it as nothing standing and leaves the record.
Where clearing it fails, an `unload` or a `force-unload` concludes and leaves the
record, and a `load` refuses `BoundaryUnverified`, naming the record. A record of the
containment that does not read refuses `BoundaryUnverified` too, and so does a load that
finds a containment where the agent's would be made that is not root's. A run's end
whose containment cannot be removed refuses `BoundaryUnverified`, naming it, and
publishes nothing. `force-unload` takes the leave save point as `unload` does and ends
the run whether or not it can be taken, refusing `SavePointNotTaken` naming `published`
where it was taken and did not publish, per section 4.1. A `stop` or a `show` whose
answer does not arrive within its bound refuses `Unanswered`, and so does a `load`
meeting a run whose worker is silent, each leaving the run as it stands for `unload`.
**Recovery from a killed invocation is the caller's**: admin-con asks `show` through the
service, reads its facts and asks `unload`, which ends whatever holds the agent's run,
then `load`, per `weaver-admin-Spec` section 3. A line a caller's rule does not grant
never reaches the program, sudo refusing it, so it has no refusal here. **On a trace
connection, the service's refusals** are section 8.2's and section 8.5.3's: every uid
but the connector's refused at accept, and a malformed `from` or `taken` refused
`ask_malformed`.

The ask-side cases this section enumerated until 2026-08-05 travelled with the socket to
`weaver-admin-PRD` section 8 and its Spec: the malformed request, the unknown agent, the
request carrying work, and the config's registered-field failure are all still refusals,
typed as `lifecycle-refusal` and returned by the invocation. The peer predicate is not
among them anywhere, the service admitting the connector's uid alone and the command
lines judging nothing of the caller. An organ refusing a field it registered is still
not on any of these lists: that refusal is the organ's, travels back through the
coordinator loop on its own seam, and reaches the operator inside the aggregate.

## 6. Prohibitions

**On admin.** It carries no work inward, however an invocation frames it. It reads
nothing from a caller but the granted command line. It hands the stream to the service,
which holds it for Weaver Web and sends it to the connector alone, and it repairs,
reconciles, and adjudicates nothing on the way through, per `weaver-admin-PRD` section
2. The service does nothing with the record but number, chain, hold and send it.

**On the operator's tooling.** Nothing behind the sink reaches back to the agent: the
service sends the worker only `hold` and `go`. The stream is one-way, and tooling that
wants to act on what it reads comes back by running a granted command line. **On a
connector.** It maps WeaverWeb's verbs to the service's asks locally, and its identity
at the socket is the uid the kernel supplies and nothing it asserts. The `principal` a
verb ask names (section 8.4) is a claim for the record, which authorizes nothing. It
reads the record through the service's trace connection, reports each line Weaver Web
has stored as taken, and fans it out, if at all, on WeaverWeb's side and never the
box's. The monitoring is the outside's job and the verb is admin's, per the basic loop's
section 2.

**On the service.** It is no invoker an agent outlives: it holds every loaded agent's
record, so whoever stops or restarts it ends every loaded agent's run, unclean (section
3).

## 7. Vocabulary

**Drawn from `weaver-types`:** `lifecycle-refusal` and `lifecycle-answer`, which a
command line prints, and `peer-identity`, which the service reads from the kernel at
accept. The trace door's vocabulary, `trace-stream`, retired with the door on the
operator's approval of 2026-12-17: the feed's lines are this contract's own (section
8.5.1). `authorization-predicate` stays undrawn: the service admits one uid per purpose,
not the allow-and-deny rule the gate's client boundary and the coordination seam share.

**Drawn from `weaver-trace`:** the durable event schema, as the content of the
output stream. It is drawn as published format rather than as a linked type, which
is the contract-coupled reading `weaver-admin-PRD` section 8 states.

**Drawn from `weaver-traits`:** nothing. The clause is present with that answer
because `weaver-types-PRD` section 5 asks for it even when it is empty.

The directive draws left this clause with the asks at the recut and stay out: the verbs
enter as a command line's arguments, which `weaver-admin-PRD` section 8 governs. The
answer and the refusal are drawn because each command line prints one.

**The clause above is stated in edge form here**, per Document Format section 4, which
makes `draws` the vocabulary clause a query can walk and is what turns G4 from a
reading into a query. The block sits at the clause it argues rather than in section 0
beside the party edge, per that format's section 6.

```graph
edge: draws
from: weaver-admin-operator-contract
to: lifecycle-refusal

edge: draws
from: weaver-admin-operator-contract
to: lifecycle-answer

edge: draws
from: weaver-admin-operator-contract
to: peer-identity

```

**The draw from `weaver-trace` takes no edge and the reason is stated rather than
left to be inferred.** What crosses here is the durable event schema as published
format rather than as a linked type, per `weaver-admin-PRD` section 8, so the clause
names a format an external reader consumes and not a vocabulary node this contract
binds a party to. An edge would assert a coupling the contract spends a paragraph
denying. Whether G4 wants a form for a published-format draw is a question for that
gate rather than a defect in this clause.

## 8. The service's socket

**On the operator's rulings of 2026-11-26**, the sudo rule moves from the admin
connector to the weaver-admin account, under which a standing service runs, and the
connector asks that service four things on one local socket: which verbs are granted,
run this verb, the trace from this position, and the admin log's lines (his answer 77
(f), the second shape, with two conditions this section carries). The four exchanges
are those the WeaverWeb seat filed as WeaverAgent issue 645, and this section takes or
answers each of them. **Act one's code stack builds it**: the binary and its install
beside the other members in the stack's fifth child, and in its sixth the socket and
service units that stand it, `weaver-admin.socket` and `weaver-admin.service`, with the
owner, mode and account section 8.1 names and the kill mode section 8.4 requires. Both
stack scripts lay them, and enable and start them where the weaver-admin account and the
connector's account stand, since the socket names both and fails at boot without them;
the first agent's creation makes those accounts, then enables and starts them. They stand
until the box's take-down: `decommission.sh`'s purge, where it removes either account the
units name, first disables and stops both, then removes the two unit files, each kept in
the archive and named on its purge list, and has systemd read its units again before
the accounts go. A purge that keeps those accounts leaves the units, and so does an agent
taken down alone. The service's
unit is `Type=exec`. After a settle, each script reads every unit it started or
restarted, both where it started both, active, and the service among them restarted by
systemd no time in the settle, so a service that exits at once is a refused step, never a
start. Sections 0 to 3 name the service, under the weaver-admin account, as the
rule's caller and the trace's reader. **Version 2 adds two control asks, the loop
in and out** (section 8.9), on the operator's words of 2026-11-29, and the grants name
the two root lines that serve them. **Version 3 adds two control asks, gate-con's
enrollment** (section 8.11), on the operator's rulings of 2026-11-25, and the grants name
two more root lines. **Version 4 adds four control asks, the prompt and a previous
state** (section 8.12), on the operator's ruling of 2026-12-02, and the grants name three
more root lines. **Version 5 adds one control ask, the model's check at pairing**
(section 8.13), on the operator's ruling of 2026-12-09, and the grants name one more
root line. **Version 6 adds one control ask, the agent's state seeded** (section 8.14),
on the operator's ruling of 2026-12-10, through the `seed` line version 4 granted.
**Version 7 adds two members to the final lines, the run's time** (section 8.15), on the
operator's word of 2026-12-11, and no ask and no grant. **Version 8 adds two control
asks, the schema laid and Install state** (section 8.16), on the operator's rulings of
2026-12-11, and the grants name two more root lines, `seed` staying granted as
`install-state`'s alias. `seed`'s removal moves to a later version, not yet named.
**Version 9 adds three control asks, a held
turn released or refused** (section 8.17), **the nine tables installed alone**
(section 8.18) **and a channel's conversation set** (section 8.19), on the operator's
rulings of 2026-12-16, and the grants name four more root lines. **Version 10 names
the loop** (section 8.9), on the operator's rulings of 2026-12-16: `install_loop` and
`loop` name one of several laid loops, one control ask lists them, under `read-loop`'s
grant, and one removes one, `remove_loop`, under the grants' one more root line,
`remove-loop`, the twenty-third (section 8.3). **Version 11 is the trace feed** (section
8.5), on the operator's approval of 2026-12-17: a `trace` opening is answered with the
feed in place of the relay, and one control ask, `trace_full`, sets how the agent's
buffer meets a full room. It adds no root line, so its grants are version 10's
twenty-three. **Version 12 adds one control ask, the install in a series** (section
8.20), on the operator's approval of 2026-12-24: an install of state crosses as a
series of frames into the one run `install-state` stands, so a whole library's
documents table fits. It adds no root line either, so its grants are the same
twenty-three. **Version 13 adds one control ask, `replay`** (section 8.21), on the
operator's rulings of 2026-12-30: a finished run is generated again and compared,
through one more root line, `replay`, the twenty-fourth. **Version 14 adds one control
ask, `keep_save_points`** (section 8.22), on the operator's approval of 2026-12-29: how
many save points an agent keeps, and which are marked to stay, through one more root
line, `keep-save-points`, the twenty-fifth. **Version 15 adds two control asks, `fork`
and `end_fork`** (section 8.23), and the side feed (section 8.5.6), on the operator's
approval of 2026-12-31: an earlier turn talked on from while the agent stays loaded,
through two more root lines, `fork` and `end-fork`, the twenty-sixth and the
twenty-seventh.

**Three things carry the name, and this section says which one at each site.** The
**weaver-admin account** is the system account `weaver-admin`. The **service** is
`weaver-admin-service`, a binary of the admin crate that systemd keeps standing from
boot under the weaver-admin account. The **root program** is `weaver-admin`, run as root
at a root shell or through the sudo rule, one fixed line per verb, which sections 1 to
6 call admin. The service is the root program's invoker: it runs the fixed lines through
sudo, so section 2's obligations on the invoker's execution context are the service's.
**The service runs without no-new-privs**, because sudo gains root by its set-user-id
bit and under no-new-privs every verb would fail. `weaver-admin-Spec` section 2 gives
the reason.

### 8.1 Admission

- **The socket** is one path, `/run/weaver-admin.sock`, made by systemd before the
  service starts. It is owned by the weaver-admin account, grouped to the admin
  connector's own group, `weaver-admincon`, which holds no member but the connector's
  account, and is mode `0660`. A process outside the group cannot connect.
- **The peer is judged at accept**, by its uid from `SO_PEERCRED`. Two uids are
  admitted. The connector account's, `weaver-admincon`, opens `control`, `trace` and
  `log`, and `side-trace` from version 15 (section 8.5.6). Root's opens `intake` alone,
  and `side-intake` from version 15, the purposes by which the root program's start step
  hands a run's record to the service (section 8.5, `weaver-admin-Spec` section 5); the
  operator at a root shell runs the root program directly and opens nothing here. Each
  uid's opening of another's purpose is refused `purpose_unknown`. Every other uid is
  refused. A refused peer reads no byte, its connection is closed, and the service's
  own log names the uid.
- **Connections are bounded per agent and in all.** For each agent, at most one log
  connection and one trace connection stand, and one side connection (section 8.5.6):
  the newest of each replaces the older when it opens, and the service closes the older
  once the line being written to it
  finishes, within 10 seconds (section 8.5). At most 8 control
  connections stand for each agent. The service holds at most 1024 connections in all,
  those still awaiting their opening line included. Any connection past 1024 is answered
  `refused` `full` before its opening line is read, and a control connection past 8 for
  its agent in answer to the opening line that names the agent. Either is then closed.

### 8.2 The opening line, and the framing

**Every message is one JSON object on one line, ending in a newline,** externally
tagged: its one member names the message, and that member's object is the message's
body. This framing holds for the opening line and its answer, and for every line on a
control or log connection. **On a trace connection, after `open`, the framing is the
feed's** (section 8.5.3), so a line there is never read by this paragraph. **One form
carries raw bytes**, section 8.9's frame: a line whose body names `length` and `sha256`,
followed by exactly `length` raw bytes. Version 2 uses it both ways, on the
`install_loop` ask and on the `loop` answer, version 3 on the `gate_adopt` ask, at its
own bound (section 8.11), version 4 on the `install_prompt` ask and the `prompt` answer
(section 8.12), version 6 on the `seed_state` ask, at its own bound (section 8.14),
version 8 on the `lay_schema` and `install_state` asks, each at its own bound (section
8.16), version 9 on the `install_tables` ask, at its own bound (section 8.18), and
version 12 on each frame of an `install_series`, whose own line names no `length`
(section 8.20). A
service refuses an opening above its own version `version_unknown`. An ask whose body
names `length` is refused `ask_malformed` on a version 1 connection, in any ask but
`install_loop` on a version 2 connection, in any ask but `install_loop` and `gate_adopt`
on a version 3 connection, in any ask but those two and `install_prompt` on a connection
of version 4 or 5, in any ask but those three and `seed_state` on a connection of
version 6 or 7, and in any ask but those four, `lay_schema` and `install_state` on a
connection of version 8, and in any ask but those six and `install_tables` on a
connection of version 9 or later. A frame's line of an open series names `length` and
is no ask (section 8.20).

**Each connection opens with one line from the connector**, at most 4096 bytes with its
newline, within 10 seconds of the connect:

```json
{"weaver_admin":{"version":1,"purpose":"control","agent":"a1"}}
```

- `version` is the contract version the connector speaks, a positive integer. Version 1
  is this section without sections 8.9, 8.11, 8.12, 8.13, 8.14, 8.15, 8.16, 8.17, 8.18,
  8.19 and 8.20, version 2 adds section 8.9's two asks, version 3 adds section 8.11's
  two asks to version 2's, version 4 adds section 8.12's four to version 3's, version 5
  adds section 8.13's one to version 4's, version 6 adds section 8.14's one to version
  5's, version 7 adds section 8.15's two members of the final lines to version 6's,
  version 8 adds section 8.16's two asks to version 7's, version 9 adds the asks of
  sections 8.17, 8.18 and 8.19 to version 8's, version 10 names the loop and adds
  section 8.9's `loops` and `remove_loop` to version 9's, version 11 replaces the trace
  connection with section 8.5's feed and adds its `trace_full` ask to version 10's, and
  version 12 adds section 8.20's one ask to version 11's, and the `series` an intake's
  opening may name. At versions 1 to 10 a `trace` opening is refused `relay_unreachable`
  (section 8.5).
- `purpose` is one of a closed list, `control`, `trace`, `log` and, from version 15,
  `side-trace`, which only an amendment of this contract extends. The service's own
  `intake` and `side-intake` are not on it: root's alone, they are the root program's
  (section 8.1).
- `agent` is the agent's name, judged by the root program's own name rule
  (`weaver-admin-Spec` section 4): non-empty ASCII letters, digits, `-` and `_`, with
  the reserved suffixes and names refused. The name `admin` joins the names refused in
  act one's code stack, on the operator's ruling of 2026-11-26, since an agent of that
  name would own `weaver-admin`, the service's account.

**The service answers it with one line**, before any purpose's exchange begins, at
most 4096 bytes with its newline and within 10 seconds of the opening line's arrival.
That time holds the log's judging of section 8.6, which is cut off 8 seconds after the
opening line, and one not done by then is refused `log_unread`, so the refusal itself
arrives within the 10 seconds. Either
`{"open":{"version":1,"instance":"<16 hex>"}}`, and the purpose's exchange follows, or
one `refused` line and the close. The `version` of `open` is the version the opening
line named. `instance` is drawn by the service at each start of
its own and names that start (section 8.4). A side connection's is the side feed's, and
its `open` has `beside`, which names the service's (section 8.5.6):

```json
{"refused":{"word":"purpose_unknown","detail":"...","purposes":["control","trace","log"]}}
```

Every refusal of the service's, on every purpose, is one of the words below. A
refusal of the opening line closes the connection. On a control connection a refusal
leaves it standing, except `ask_malformed` and `ask_outstanding`, which close it. On a
log connection `log_behind` and `ask_malformed` close it.

| Word | Where | Cause |
| --- | --- | --- |
| `opening_malformed` | opening | the line is past 4096 bytes, ends without a newline (the connection ends before one arrives, with bytes before it or none), does not parse, lacks a member, names a version that is not a positive integer, or, for `intake` at version 12 or later, names a `series` that is not exactly `bytes` and `entries`, each an integer in section 8.20's range |
| `opening_late` | opening | no complete line within 10 seconds of the connect |
| `version_unknown` | opening | the version is above the service's own, or is 12, which is written ahead of its code (section 8.20). The answer names `versions`, every version it speaks |
| `purpose_unknown` | opening | the purpose is not on the peer's own list at the version named: the connector's is `control`, `trace` and `log` at every version, with `side-trace` at version 15 or later, and root's is `intake` at version 11 or later, with `side-intake` at version 15 or later, and empty below version 11. The answer names `purposes`, that list |
| `name_refused` | opening | the name fails the root program's rule |
| `log_unread` | opening | the purpose is `log`, and the agent's `admin.log` cannot be opened or judged, or the bytes just before its length cannot be read (section 8.6) |
| `relay_unreachable` | opening | the purpose is `trace` at a version from 1 to 10, whose relay is retired (section 8.5) |
| `full` | opening | the connection is past a bound of section 8.1. Past the 1024 in all, sent before the opening line is read. Past the 8 control connections of an agent, sent in answer to the opening line that names the agent |
| `ask_unknown` | control | the ask's member is not an ask of the version opened. The connection stands, so a newer connector reads it as "not here yet" |
| `ask_malformed` | control, trace, log | a line past 4096 bytes, one that does not parse, an ask whose body names `length` where section 8.2 refuses it, an `install_loop`, a `gate_adopt`, an `install_prompt`, a `seed_state`, a `lay_schema`, an `install_state` or an `install_tables` whose frame is of another shape or whose bytes do not all arrive within 10 seconds of its line (sections 8.9, 8.11, 8.12, 8.14, 8.16 and 8.18), a `restore_named` whose save point is of another shape, a `held_turn` whose `answer`, `run` or `turn` is of another shape (section 8.17), a `set_conversation` whose `channel` or `conversation` is of another shape (section 8.19), an ask of any version whose line names a member twice in any object (#833), a principal of another shape, any byte sent on a log connection, a `trace_full` with a member other than `on_full` and `buffer`, or an `on_full` other than `hold` or `mark_gap` (section 8.5.4), no `from` within 10 seconds of a trace connection's `open`, or a line on a trace connection that is not a `from` or a `taken` of section 8.5.3's shapes, a `from` above the next line's number, or a `taken` above the highest line sent, an `install_series` (version 12 or later) whose `frames`, `bytes` or `entries` is of another shape or out of its range or whose line names a member twice, or, while its series is open, a line that is not its next frame's, a frame whose bytes do not all arrive within 10 seconds of its line, no frame's line within 10 seconds of `started` or of the last `fed`, or a series whose last byte has not arrived within 120 seconds of `started` (section 8.20), or a `keep_save_points` with none or more than one of its three members, or with a value of another shape or out of its range (section 8.22) |
| `ask_outstanding` | control | a line sent while an ask is outstanding |
| `grants_unread` | control | the grants of the version opened are not all read within 10 seconds (section 8.3) |
| `verb_unknown` | control | the verb is not one of the eight. The connection stands |
| `not_granted` | control | the grant read of the verb, or of an ask's root line, answers not granted (sections 8.4 and 8.9) |
| `grant_unread` | control | that grant cannot be read within 10 seconds |
| `busy` | control, opening | another run of the agent stands, a `show`, a `read-loop`, a `read-prompt` or a `list-save-points` excepted. The answer names it as `run`. On an `intake` it answers the opening line where an intake of the agent stands, and names no `run`, since an intake has none. Where that intake's worker has closed, the service first waits up to 5 seconds for its run to end. It also answers a `trace_full` that changes `on_full` from the intake of a series' run to that run's `end` (section 8.5.4), and a `fork` while the last side run's lines are not all taken (section 8.23), and names no `run` there either |
| `side_feed_closed` | control | the ask is a `fork` and no side connection of the agent stands (section 8.23). The connection stands |
| `no_run` | opening | the purpose is `side-intake` and no intake of the agent's own stands for the side run to stand beside (section 8.5.6) |
| `stopping` | opening | the purpose is `intake` or `side-intake` and the service is stopping (`weaver-admin-Spec` section 5) |
| `buffer_full` | opening, control | the purpose is `intake` or `side-intake`, or the ask is a `trace_full` that changes `on_full`, and the agent's buffer has no room for the service's own lines until lines are taken (section 8.5.2). On a control connection it changes nothing, `buffer` included, and the connection stands |
| `buffer_short` | control, opening | the ask is an `install_series`, or the purpose is `intake` and the opening names a `series` (each version 12 or later), the agent's setting is `hold`, and the room in its buffer is less than the series needs (section 8.20). The answer names `needs`, `room`, `buffer` and `ceiling`, in bytes. On a control connection no run started, and the connection stands |
| `not_started` | control | sudo could not be started on the root program's line, or its output could not be read, or an `install_loop`'s, a `gate_adopt`'s, an `install_prompt`'s, a `seed_state`'s, a `lay_schema`'s, an `install_state`'s, an `install_tables`'s, a `restore_named`'s, a `held_turn`'s or a `set_conversation`'s input could not be fed (its feed did not start), so nothing ran |
| `buffer_refused` | control | a `trace_full`'s `buffer` is not an integer from 33554432 to the service's ceiling (section 8.5.4). The answer names `ceiling`. The connection stands |
| `agent_unknown` | control | the ask is a `trace_full` and no agent of the name stands: its root is no folder under the base (section 8.5.4). It changes nothing, and the connection stands |
| `log_behind` | log | 1 MiB stands unsent (section 8.6). Best effort: a connector that does not read may never receive it |

**A service answers every version at or below its own as that version was written**, so
a newer connector reads `version_unknown` or `purpose_unknown` as "not here yet", and
the exchanges of an older version never change, but for the exceptions section 8.8
names. The `refused` line, its `word` and its `detail` are one shape on every
connection: a refusal of the service's own is always this line, and never an exit code
or a part of the root program's object.

### 8.3 The grants

On a control connection, the ask `{"grants":{}}`, which names nothing beyond the agent
the opening named.

- **The service reads the grant of each root line of the version opened** (section 8.4
  states the read) and answers `{"grants":{"verbs":[...]}}`, naming the granted lines in
  the list's order. At version 1 the list is the eight verbs: `show`, `validate`, `load`,
  `unload`, `stop`, `save-point`, `restore`, `force-unload`. At version 2 it is ten: the
  eight, then `install-loop` and `read-loop`, the lines section 8.9's two asks run. At
  version 3 it is twelve: the ten, then `gate-request` and `gate-adopt`, the lines
  section 8.11's two asks run. At version 4 it is fifteen: the twelve, then `seed`,
  `read-prompt` and `list-save-points`, the lines section 8.12's asks run beside
  `restore`. At version 5 it is sixteen: the fifteen, then `check-model`, the line
  section 8.13's ask runs. At version 6 it is the same sixteen, since section 8.14's ask
  runs the `seed` line, and at version 7 the same sixteen again. At version 8 it is
  eighteen: the sixteen, then `lay-schema` and `install-state`, the lines section 8.16's
  asks run, `seed` staying among the sixteen as `install-state`'s alias. At version 9
  it is twenty-two: the eighteen, then `release-turn` and `refuse-turn`, the lines
  section 8.17's ask runs, then `install-tables`, the line section 8.18's ask runs, then
  `set-conversation`, the line section 8.19's ask runs. At version 10 it is
  twenty-three: the twenty-two, then `remove-loop`, the line section 8.9's
  `remove_loop` runs. At version 11 it is the same twenty-three, since section 8.5's
  feed and its `trace_full` ask run no root line, and at version 12 the same again,
  since section 8.20's ask runs the `install-state` line. At version 13 it is
  twenty-four: the twenty-three, then `replay`, the line section 8.21's ask runs. At
  version 14 it is twenty-five: the twenty-four, then `keep-save-points`, the line
  section 8.22's ask runs. At version 15 it is twenty-seven: the twenty-five, then
  `fork` and `end-fork`, the lines section 8.23's two asks run.
- **A read that does not answer is not a guess.** Where any of the reads does not
  answer (an exit other than 0 or 1, a read that does not start), or they are not all
  read within 10 seconds of the ask, the answer is `refused` `grants_unread`, never a
  shorter list.
- **A verb left out is one whose read exited 1**: not granted, or a rule sudo could not
  read (section 8.4). An empty list therefore says that no verb's read answered granted,
  and the cause, a rule that grants nothing or one sudo could not read, is in sudo's
  standard error, which the service's own log keeps for each such read.
- **The answer is the connector's ceiling for Weaver Web and never the service's
  authorization.** Nothing in it is read again at a verb.

### 8.4 A verb

On a control connection, one ask names the verb and the principal:

```json
{"verb":{"verb":"load","principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
```

- `verb` is one of the eight. Any other name is refused `verb_unknown`, and the
  connection stands.
- `principal` is `{"kind":"server"}` or `{"kind":"person","person_id":"pe-<16 lowercase
  hex>"}`, and any other shape is refused `ask_malformed`. **It is a claim for the
  record and never an authorization input**: it reaches no decision of the service's,
  and never the root program's arguments.

**The grant is read in the request.** On every verb ask, after the ask has arrived, the
service reads whether the machine grants that verb on that agent, and runs nothing
until that read answers granted. Nothing sent earlier counts, on this connection or
another, a grants answer included, so a grant removed after a grants answer is refused
at the verb. **In act one the read is `sudo -n -l` run by the weaver-admin account on
the exact fixed line** (the root program's path as the rule names it, the verb, the
agent), the read the connector makes today:

| The read | The answer |
| --- | --- |
| exit 0 | granted |
| exit 1 | `refused` `not_granted`, nothing run. Exit 1 means not granted, or a rule sudo could not read |
| any other exit, a read that does not start, or none within 10 seconds of the ask | `refused` `grant_unread`, nothing run |

A rule that asks a password is not a grant, since sudo runs with `-n`. **sudo exits 1
both where the rule does not grant the line and where it could not read a rule**, and
the service makes no decision from sudo's standard error, so the two read alike.
**The service's own log keeps sudo's standard error** for every read that did not
answer granted, here and in section 8.3, so the operator finds the cause where Weaver
Web shows a verb not granted. Both refusals are the service's own, and the root program
never runs to produce them.

**Then one run at a time per agent.** A granted verb starts unless a run of the same
agent stands, in which case it is refused `busy`, the answer naming that run's id as
`run`. Two overlaps are admitted, the two the root program admits (section 4.1). **A
`show` starts beside any run**, since the root program's `show` reads the agent's
lifecycle beside a holder, and it holds the agent for no other ask. **A `force-unload`
asked while an
`unload` of the same agent stands is started beside it.** The grant is read before this
rule, so a verb not granted is `not_granted` whatever stands. The refusal:

```json
{"refused":{"word":"busy","detail":"...","run":"0123456789abcdef"}}
```

`run` is the id the service drew for the run that holds the agent, as a `run` answer
lists it, whether or not sudo has started on its line yet and whether or not its
`started` line reached any connector. Where an `unload` and a `force-unload` stand, it
is the `unload`'s.

**A run stands from its grant, is named once started, then answered.** The service
draws the run's id when machine A takes the run (section 8.8), once the grant's read has
answered granted and before sudo starts on the root program's line. From that moment
the run stands: a `run` answer lists it, and a `busy` names it. Once sudo is running on
that line, the service sends `{"started":{"run":"<16 hex>"}}` with that id. Where sudo
cannot be started, the run is refused `not_started`, and nothing ran. **What the service sees of the
start is sudo's**: it starts sudo on the fixed line, and `started`, here and in section
8.8, means sudo is running on it. The service cannot see past sudo, whose exit 1 reads
alike for a refusal of its own and a root program's. A grant removed between the read
and the run makes sudo start and run nothing, and that run ends as a `fault`, kept as
`ended` as any run that ends without its object, and the next `show` reads that nothing
changed. `not_started` is the answer where sudo itself does not start, or where the
service cannot read its output and so starts nothing. The run then leaves `standing`,
and nothing is kept as `ended` in its place. When it ends, one final line:

```json
{"ran":{"run":"...","verb":"load","exit_code":0,"answer":{...},"stderr":"...","stderr_cut":false}}
```

- **`ran`** where it exited 0 or 1 with one JSON object on standard output, at most 64
  KiB, in UTF-8. `answer` is that object, carried untouched: a `lifecycle-answer` at 0
  or a `lifecycle-refusal` at 1, so a refusal of the root program's travels inside the
  object at exit 1, never as a `refused` line. `stderr` is its standard error, at most
  the first 16 KiB with any byte that is not UTF-8 replaced, `stderr_cut` true where it
  was longer. Neither is parsed by the service. A `show`'s `answer` so carries `files`
  and `files_not_laid` (section 3) as the root program printed them.
- **`{"fault":{"run":"...","verb":"...","detail":"..."}}`** where it ended any other
  way: another exit, a signal, no object, more than one value, past 64 KiB, or not
  UTF-8. Whether it acted is read with the next `show`.
- **On a connection of version 7 or later both lines carry the run's time**,
  `started_ms` and `elapsed_ms`, after `verb` (section 8.15). On an older connection
  they carry neither.

**A run goes on when its connection closes.** A close before the grant's read answers
starts nothing. Once the read answers granted, machine A takes the run, and the service
goes on to start sudo on the root program's line whether or not the connection still
stands. A `run` ask on a new connection names the run from that moment. From the moment
sudo is started on that line, the run goes on to its end and is kept, whether or not
`started` reached the connector. **The service's own end ends no root program it started**, as an invocation finishes when its caller disappears (section 3). It does end every loaded agent's run, whose record it holds (section 8.5.5). That
is a requirement on the service's install, which act one's code stack meets with
`KillMode=process` in the service's unit: a stop or restart of the service ends the
service's own process and signals no root program it started, whose sudo and root program stand in the service's containment until a load
moves into the agent's scope (section 2). An install that does not meet it leaves a verb
killed mid-command, outside the envelope (section 4.1). A new control connection asks
`{"run":{}}` and is answered:

```json
{"run":{"instance":"<16 hex>","standing":[{"run":"...","verb":"unload","started_ms":1795651200000}],"ended":{"ran":{...}}}}
```

`standing` lists the agent's runs standing, a `show`, a `read-loop`, a `read-prompt` or a `list-save-points` excepted, each with
its `run`, its `verb` and `started_ms`. **`started_ms` is when sudo started on its
line**, the moment `started` names, in milliseconds since the Unix epoch by the
machine's clock, and `null` for a run machine A holds on which sudo has not started yet.
`ended` is the final line, `ran` or `fault`, of the last run that ended, a `show`, a
`read-loop`, a `read-prompt` or a `list-save-points` excepted, or `null` where none has ended since the service started. **A
`show`, a `read-loop`, a `read-prompt` or a `list-save-points` is never listed in
`standing` and never kept as `ended`**, so one
that ends later never hides the outcome of the verb a connector asked before a drop. A
`show` whose connection closed is not named,
and the next `show` reads the state.

A service that restarted knows no run of before: the root program's own invocation lock
then refuses a second verb inside its object, and the outcome is in `admin.log` and the
next `show`. **`instance` names the service's own start**, as its `open` lines do, and
bounds what a connector reads from a `run` answer after a drop:

- **Another `instance`:** the service no longer knows that ask. Its run may never have
  started, a restart while the grant was read, or may have started and been forgotten.
  The connector reads it as unknown, and `admin.log` and the next `show` settle it.
- **The same `instance`, the run's id held, the run neither standing nor `ended`:** it
  did not run, where the connector asked no other verb of the agent meanwhile. Only the
  last run that ended is kept, so a later verb's end replaces it, and a connector that
  asks one verb at a time keeps that reading true. Otherwise it reads as unknown, and
  `show` settles it.
- **The same `instance`, no run id held**, after a drop before `started`: the connector
  reads its run as standing where a standing run names its verb, and as ended where
  `ended` names its verb and a `run` that is not the id of the last run it learned had
  ended. Otherwise it did not run. An `ended` naming that last id is the outcome of an
  earlier ask, never told as new. This rests on every final line naming `run` and
  `verb`, and on a connector that asks one verb at a time and keeps the id of the last
  run it learned had ended.

**The cause is the service's account.** The root program reads sudo's `SUDO_UID`, so
the cause `admin.log` and the trace record is the weaver-admin account's uid (section
2). **The principal is recorded in the service's own log**, one line per run naming the
run's id, the agent, the verb, the principal and the outcome, and in Weaver Web's own
audit. It is never in `admin.log` or the trace.

**One ask at a time on a connection.** The connector sends its next ask once the
previous one's final line has arrived. A line sent while an ask is outstanding is
refused `ask_outstanding` and the connection is closed, a run machine A already admitted
going on. The frames of an open series are no such line: the series' ask is outstanding
while they cross (section 8.20). An unknown ask is refused `ask_unknown` and the
connection stands. A line past
4096 bytes, or one that does not parse, is refused `ask_malformed` and closes it. A
connection with no ask outstanding may stand idle without limit.

### 8.5 The trace (version 11)

**On the operator's approval of 2026-12-17, the trace streams to Weaver Web, its one
customer, and is no file on the agent's machine.** The service is the trace's custodian:
it holds each agent's trace in RAM, numbers and chains its lines, and keeps each line
until the connector reports that Weaver Web has stored it. Weaver Web decides what is
kept. The agent has no switch that turns its trace off, no sink that discards it and no
retention setting. **The connector dials the service, and the appliance dials Weaver
Web**: Weaver Web never calls in. How the connector carries the lines to Weaver Web is
the connector's. This section states what the service sends and what it reads.

**Versions 1 to 10 read the trace from a relay, which is retired.** At those versions a
`trace` opening is refused `relay_unreachable`, which a connector of those versions
reads as a closed door. This is the one exception to section 8.2's rule that an older
version's exchanges never change, besides those section 8.8 names. Version 11 is this
section.

#### 8.5.1 The feed

**Each agent has one feed for the life of the service's instance.** The feed is a
sequence of lines numbered from 1, each one JSON object on one line, chained to the line
before it by sha256. The feed begins at the agent's first run after the service starts
and spans every run of the agent until the service stops. A new `instance` (section 8.2)
begins a new feed at 1, its chain starting again from line 1's `prev` of 64 zeros, on
the operator's answer of 2026-12-17: the service keeps nothing on disk, and Weaver Web
joins one agent's instances in order in its catalog.

**Every line of the feed has the same three members, in this order:**

```json
{"n":17,"prev":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","event":{...}}
```

- `n`: the line's number, an integer from 1. Each line's is one more than the line
  before it's, with no number skipped.
- `prev`: the sha256 of the line before it, 64 lowercase hex digits. **A line's hash is
  the sha256 of its bytes as sent, without its newline.** Line 1's `prev` is 64 zeros.
- one body member, which names what the line is. The bodies are listed below, and a
  version of this contract adds a body only by amendment. A catcher that meets a body it
  does not know keeps the line and its place in the chain.

**The bytes are the record.** The service writes each line once, with no whitespace
between members, and sends the same bytes every time it sends that line. A catcher
checks the chain by hashing the bytes it received, never a line it parsed and wrote
again. A break in the numbers or the chain is a line lost or changed after the service
sent it.

**The bodies:**

| Body | Written | Value |
| --- | --- | --- |
| `feed` | as line 1 alone | `{"agent":"a1","instance":"<16 hex>"}`: the agent and the service's instance |
| `run` | where admin's start step opens a run's intake (`weaver-admin-Spec` section 5) | `{"started":"2026-12-17T20:00:00Z","on_full":"hold","buffer":67108864}`: the wall time to the second, the full-buffer setting in force, and the buffer's size in force for the run, in bytes (section 8.5.2) |
| `event` | for each line the worker writes | the worker's line itself, one JSON object, byte for byte: the record's event in its canonical form (`weaver-trace-Spec` section 2) |
| `malformed` | for a line the worker writes that is not one JSON object, or that is past 16,777,216 bytes | `{"bytes":17000000,"sha256":"<64 hex>"}`: the line's length and its sha256, without its newline. Its bytes are not carried |
| `gap` | where lines were dropped under `mark_gap`, or read and not kept where the service closed the run's intake (section 8.5.2): before the run's next line of the worker's kept, or before its `end` where none is kept. The count is the run's and never passes to the next run, and neither a `run` nor an `on_full` line is a line kept | `{"lines":3,"bytes":12345}`: how many of the worker's lines were dropped, and their bytes without their newlines |
| `on_full` | where the full-buffer setting changes (section 8.5.4) | `"hold"` or `"mark_gap"`: the setting in force from this line on |
| `end` | where a run's intake ends | `{"reason":"closed"}` where the intake closed, by the worker's end or by the service's (a flow line not taken, section 8.5.2), `{"reason":"broken"}` where a read of it failed, or `{"reason":"stopping"}` where the service stops with the run's intake open |

**A run's lines lie between its `run` and its `end`**, the worker's own record of the
run among them in its order, opening with the run's `load` event (`weaver-trace-Spec`
section 1), or, where `mark_gap` dropped it or the service closed the intake before
keeping it (section 8.5.2), with the `gap` that counts it. An `on_full` may fall inside
a run or between runs, and a `gap` falls inside its run. One run's `end` comes before
the next run's `run`, since a run's intake opens only while no other run of the agent
stands.

**The chain's hash at a run's end is the hash of the run's `end` line.** It joins the
hashes Weaver Web records at each unload, on the operator's ruling of 2026-12-12. A run
whose `end` never arrived ended with the service's instance, and section 8.5.5 says what
that loses.

#### 8.5.2 The buffer

**The service holds each agent's untaken lines in a fixed buffer in RAM**, counted as
the bytes of the lines held with their newlines. A line is held from the moment it is
numbered until the connector reports it taken (section 8.5.3). **Weaver Web sets the
buffer's size for each agent** (section 8.5.4), on the operator's pick of 2026-12-17, at
least 32 MiB and at most the service's ceiling. The ceiling is the service's own
configuration, `--trace-buffer` (`weaver-admin-Spec` section 1), at least 32 MiB and at
most 1 GiB, **64 MiB where it is not set**, and an agent whose size Weaver Web has not
set has the ceiling. A service given a ceiling outside that range writes why to standard
error, takes no connection and exits non-zero. **A size is in force from the next run's
intake**: the service
fixes it as a run's intake opens and names it on the run's `run` line, and a change
while a run stands waits for the next. The default ceiling is unmeasured, and the
measured run sets it. The reasoning behind it is:

- A turn's record is the lines one turn authors. The recorder bounds no line of its own
  but a `loop.ask`, at 1 MiB. The largest line it writes today is a model event that
  carries part of a decode seam message whole, `model.request` or `model.measurement`,
  or the generation's text on `message.assistant`, each part of a message bounded at 8
  MiB (`weaver-types-Spec` section 4.4), so a line of up to 8 MiB and its event's
  envelope. The feed carries a line of up to 16,777,216 bytes (section 8.5.1), on the
  operator's answer of 2026-12-17, so no line the recorder writes today is `malformed`.
  An ordinary line is under 1 KiB.
- 64 MiB holds the largest line about seven times, and hundreds of ordinary turns. At a
  person's pace that is many minutes of Weaver Web away before the agent holds.
- Eight agents' buffers full at once at the default ceiling are 512 MiB of RAM, which an
  appliance that holds a model has to spare. The ceiling bounds every agent's size, so
  the appliance's operator bounds what the trace can take of its RAM, whatever sizes
  Weaver Web sets.

**Hold is the default.** When the bytes held pass the buffer's size less 8 MiB, the
service sends the worker `hold` on its intake (`weaver-admin-coordinator-contract` section
5), and the worker takes no new turn until it reads `go`. The service sends `go` when
the bytes held fall to half the buffer's size. The 8 MiB are left for the turn already
running. **Where even they fill, the service stops reading the worker**, so the worker's
writes wait in the kernel and in the recorder's queue, and the turn waits with them. **A
flow line the worker does not take within 10 seconds closes its intake**, and the run's
`end` follows, so no run stands with its `hold` or `go` lost. A line the service had
read and not yet kept is counted in a `gap` before that `end`, and lines the worker
wrote that the service had not read are lost.
Nothing else is lost while the service stands, but at an unload that outlasts its
deadline (section 8.5.5). **A run whose agent's buffer is already past the mark when its intake
opens is held from its start**: the service sends `hold` at once. So is a run whose new,
smaller size the lines still held already pass, and under `mark_gap` that run's lines
are dropped until room returns. Its load still writes
admin's act records, and where the sink does not take them within 10 seconds the load is
refused `DescriptorsUnusable` (`weaver-admin-coordinator-contract` section 6), as for any
sink that does not take them. The minimum of 32 MiB keeps the two marks apart: `hold` at
24 MiB, `go` at 16 MiB.

**`mark_gap` is the other setting.** The service never sends `hold`. Where a line of the
worker's does not fit, the service reads it whole and drops it, counting it. When room
returns, the next line it keeps is preceded by one `gap` line naming the count. The
agent never waits.

**The service's own lines are held in the same buffer**: `feed`, `run`, `on_full`, `gap`
and `end` count among the bytes held, so the ceiling bounds them too, and the marks of
`hold` and `go` count them as well. A worker's line is kept only where it fits the
buffer's size together with the `gap` line it brings. The service's own lines have a
fixed room of 64 KiB above the size: above the largest size among the run standing and
the runs whose lines are still held, and 64 KiB alone where there are none. **A run's
`run`, `gap` and `end` always fit.** The service opens a run's intake only where the
feed's first line, the `run`, one `gap` and the `end` fit that room at their longest,
and it holds the room for them from the `open` to the `end`. The worker's lines stop at
the size, and an `on_full` line, which has no space of its own, is written only where it
fits the size and the room beside what is held for them. An intake that would not fit is
refused `buffer_full` (section 8.2), and one that names a series is judged for the
series' room too (section 8.20), and the load is refused `DescriptorsUnusable`
(`weaver-admin-coordinator-contract` section 6). An `on_full` change that would not fit is
refused `buffer_full` and changes nothing until lines are taken (section 8.5.4). An
agent's buffer so holds at most 64 KiB more than the largest size among the run standing
and the runs whose lines are still held.

#### 8.5.3 The exchange

**A trace connection opens as every connection does** (section 8.2), at version 11 or
later, naming the agent. The service answers `open` at once: no relay is dialed. **One
trace connection stands for each agent**: the newest replaces the older when it opens,
and the service closes the older once the line being written to it finishes, within 10
seconds. Until then the newer is already sent lines, so for that moment both
connections receive the feed.

**The connector sends `from` first**, within 10 seconds of `open`, naming the first line
it wants:

```json
{"from":{"n":1}}
```

The `n` of a `from`, as of a `taken`, is an integer from 1. The service sends the feed's
lines from that number, those it holds first and then each
new line as it is numbered. **Where the number is below the oldest line held**, the
lines below were all taken already, and the service sends one `gone` line first and
the lines from the oldest it holds:

```json
{"gone":{"oldest":4096}}
```

Where every line is taken and none is held, the oldest is the next line's number. Where
the number is above the next line's, the line is malformed. **A `from` may be sent
again at any time** to ask again for lines still held. The service finishes the line it
is writing and goes on from the number named.

**The connector reports what Weaver Web has stored**, as often as it likes:

```json
{"taken":{"n":17}}
```

It means Weaver Web holds every line through 17 and the service may let them go. The
service frees them at once. A `taken` is the agent's, not the connection's: a later
connection finds them gone. **Taking is the catcher's to report**, so a line is taken
only when Weaver Web holds it, and never when it was only sent. **A `taken` above the
highest line sent on this connection is malformed**, judged first and whatever an older
connection was sent, so a catcher on a new connection sends `from` and receives a line
before its first `taken`. Otherwise a `taken` at or below the agent's last `taken` frees
nothing and is ignored.

**When nothing was sent for 250 milliseconds, the service sends `idle`**, naming the
number the next line will take:

```json
{"idle":{"next":18}}
```

While still nothing is sent, it sends one more every 5 seconds. A line or a `gone` it
sends, and a `from` it reads, start the 250 milliseconds again. So a verb that waits for
the `idle` waits for no longer than it must, and the lines of one act, which come close
together, bring one `idle` after the last of them and none between.

A connector that reads `idle` with `next` one past the last line it holds is caught up.
An agent with no feed yet reads `idle` with `next` 1. The service judges the name by
the rule of section 8.2 alone, so a name that is no agent's opens too, reads `idle` with
`next` 1, and keeps no entry once its connection ends.

**Every line the service sends is written whole.** One not taken whole by the connector
within 10 seconds of its first byte closes the connection. The feed is not touched:
every line stays held until it is taken.

**A line from the connector** is at most 4096 bytes with its newline. One that is not a
`from` or a `taken` of exactly these shapes, with no other member, names a member
twice, or is malformed as above, is
refused `ask_malformed`, and the connection is closed.

#### 8.5.4 The full-buffer setting and the buffer's size

**Weaver Web owns the setting and the buffer's size for each agent, and the agent only
obeys them.** The connector sets them, or reads them, on a control connection of
version 11 or later:

```json
{"trace_full":{"on_full":"mark_gap","buffer":134217728}}
```

The service answers
`{"trace_full":{"on_full":"mark_gap","buffer":134217728,"ceiling":268435456}}`, naming
the setting now in force, the size it holds for the agent's next run, and its ceiling
(section 8.5.2), so Weaver Web can show all three. **It names them only for an agent
that stands**, one whose root is a folder under the base: the service keeps no entry for
a name of no agent (section 8.5.3), so a `trace_full` for one, a read included, is
refused `agent_unknown` before its `buffer` is judged, changes nothing, and leaves the
connection standing. A connector names only agents it made, so it meets the word only
where an agent was taken down under it. The size in force for a run standing is on that
run's `run` line. An ask may carry `on_full`, `buffer`, both or neither, and one with
neither, `{"trace_full":{}}`, reads them and changes nothing. An ask with any other
member, or an `on_full` other than `"hold"` or `"mark_gap"`, is refused `ask_malformed`,
and the connection is closed. A `buffer` that is not an integer from 33554432 to the
ceiling is refused `buffer_refused`, naming the ceiling, and changes nothing, `on_full`
included. A change of `on_full` writes one `on_full` line into the agent's feed and
takes effect from the next line the worker writes, and a change from `hold` to
`mark_gap` sends the worker `go` where it is held. A change from `mark_gap` to `hold`
sends `hold` at once where the bytes held are past the mark, and a count of dropped
lines still pending is written as its `gap` as before. An agent with no feed yet has no
line written, since its first run's `run` line names the setting in force. An `on_full`
that names the setting already in force is no change and writes no line. A change whose
line would not fit the room for the service's own lines (section 8.5.2) is refused
`buffer_full` and changes nothing, `buffer` included, until lines are taken. **A change
of `on_full` waits for the end of a series' run** (section 8.20): from the step that
admits an intake whose opening names a `series` to that run's `end`, it is refused
`busy` and changes nothing, `buffer` included, and the connector asks again after the
`end`. So the setting the run's room was judged under is the setting it ends under, and
its `run` line stays true. **The wait starts at the intake and not at the ask**: a
change between the two is taken as at any time, since the intake judges the room anew
under the setting it finds, and a series at a root shell has no ask. **A run left
standing by a leave refused `SavePointNotTaken` keeps the setting** until an `unload` or
a `force-unload` ends it, and that needs no change to `mark_gap`, since the room was
judged for the run's every line. The refusal meets a connection of any version, and no
other run brings it. A change of `buffer` alone never waits: it is answered at once,
writes no line and takes effect from the next run's intake, whose `run` line names it.
**Both are held in the service's RAM**: every agent is `hold` with the ceiling when the
service starts, so a connector sends them again whenever it reads a new `instance`. The
ask runs no root line, and no grant names it.

#### 8.5.5 What is lost

**With no trace on disk, a line not yet taken lives in RAM alone.** These lose it:

- **The worker dies** (a crash, a kill): the lines still in the recorder's queue are
  lost, as they always were (`weaver-trace-PRD` section 4.2). Lines the worker already
  wrote reach the service, since the kernel keeps them for the reader. The run's `end`
  says `closed`, and the missing `unload` event says the run did not end cleanly.
- **The service stops or dies** (a crash, a restart, an update): at a stop, the service
  first writes each open run's `end` `stopping` and waits up to 30 seconds for the
  connector to take every line held (`weaver-admin-Spec` section 5), so a connected
  catcher that takes every line within those 30 seconds receives that `end`. Then every
  line of every
  agent not yet taken is lost, and so are the lines the worker had written that the
  service had not read. A run standing loses its sink: its next record fails, and its
  service ends, or, where the service held it, its service ends at the sink's end
  (`weaver-coordinator-Spec` section 4). The connector reads a new `instance`,
  whose feeds begin again at 1. Weaver Web knows the old instance's lines after its last
  `taken` are lost. So every loaded agent's run ends unclean at a service stop or
  restart, which reverses #166's guarantee that the service's restart ends no agent
  (section 3). **The install refuses to restart the service while any agent is loaded**,
  on the operator's answer of 2026-12-17: `update-stack.sh` names each loaded agent and
  restarts nothing, and the operator unloads first, which also lets Weaver Web take each
  agent's trace.
- **The machine loses power, or its kernel or virtual machine stops**: everything above,
  for every agent.
- **`mark_gap` while Weaver Web is away**: the lines dropped, each counted by a `gap`
  line.
- **An unload under `hold` while Weaver Web is away**: the service has stopped reading
  past its full buffer, so the leave's drain cannot write the run's last records. Past
  the leave's shared deadline, its bound less what its own legs took, the records
  still in the recorder's queue are forfeited, `unload` among them, and the leave is
  refused `DescriptorsUnusable` (`weaver-coordinator-Spec` section 6, `weaver-trace-Spec`
  section 6). **The operator sees** the `unload` refused `DescriptorsUnusable`. Admin
  publishes nothing, so the leave's save point is not published, the marker stays
  `Open`, and the run's processes are ended. **The service drops nothing**, on the
  operator's ruling of 2026-12-18: the lines the service holds stay held, and the lines
  the worker wrote stay in the kernel's socket buffer, which the service still reads as
  room returns. So the run's intake stands until Weaver Web has taken lines enough for
  the service to keep the run's last lines and read its end, and **the next load is
  refused `busy`** until then: the service answers its intake `busy` after the 5 seconds
  it waits for a run whose worker has closed (section 8.2), and the start step refuses
  the load `DescriptorsUnusable` naming `busy`. Weaver Web therefore sees loads of that
  agent refused until it takes lines. **The save point the leave took stands finished
  in the state member's room, and the first `load`, `unload` or `install-state` after
  it publishes it as recovered** before it asks for the intake, a load refused `busy`
  among them (`weaver-admin-Spec` sections 3.0 and 6). Once Weaver Web has taken
  lines, the feed's `end` says `closed` with no `unload` before it, and a load
  proceeds and resets `NoCleanUnload` to the latest save point published, the
  recovered one where no newer stands (`weaver-admin-Spec` section 3), since the
  marker stayed `Open`. A load then can still meet `buffer_full` where the lines taken
  left no room
  for the run's own lines (section 8.5.2), until more are taken. **`mark_gap` is the
  setting that lets an unload finish while Weaver Web is away:** set before the unload,
  it sends the worker `go`, and the drain finishes at the cost of a marked gap.
- **A line past 16,777,216 bytes**: the feed carries it as `malformed`, its length and
  sha256 and not its bytes (section 8.5.1). The bound is twice the decode seam's 8 MiB,
  so no line the recorder writes today passes it (section 8.5.2). A line that did would
  lose its content, though its place and digest stand.

Under `hold`, at most one buffer's bytes per agent with the 64 KiB of the service's own
lines, plus the line the service has read and not yet numbered, the rest of its last
read, the recorder's queue and the kernel's socket buffer, are lost at any one of these
events. **The service reads a line whole to learn its length**, so where it stops
reading the worker it holds that one line in hand, up to 16,777,216 bytes, and up to 64
KiB of the read that carried it, until the line fits. **This is a real limit of a
trace with no disk**, and it is the operator's choice. Weaver Web shortens it by taking
lines promptly.

#### 8.5.6 The side feed (version 15)

**A side run has a feed of its own** (section 8.23), on the operator's approval of
2026-12-31. Two open runs in one feed would break the chain on which a catcher's checks
stand. Everything of sections 8.5.1 to 8.5.5 holds for it but what stands here.

- **It has an instance number of its own**, and its first line names the main one:
  `{"feed":{"agent":"a1","instance":"<16 hex>","beside":"<16 hex>"}}`. The `open` answer
  of a side connection names both in the same two members, so a connection that goes on
  from a later line knows them too:
  `{"open":{"version":15,"instance":"<16 hex>","beside":"<16 hex>"}}`. So does the
  `open` of its intake.
- **It is opened by a purpose of its own**, `side-trace`, at version 15 or later. One
  side connection stands for each agent beside the one trace connection, and in each of
  the two the newest replaces the older. **A connector that does not know side feeds
  never asks for one**, and its own feed holds no line of a side run.
- **Its buffer is its own**, of the agent's size and with the agent's full-buffer
  setting, and it is taken when the first fork begins. A change of the setting writes an
  `on_full` line into each of the two feeds that has begun, and one that has no room in
  either is refused `buffer_full` and changes neither. A side run that nobody takes
  holds up the side run and never the real one.
- **One side feed stands for each instance of the service**, and one run at a time in
  it. Its numbers go on over later side runs, each between its `run` and its `end`. An
  intake for the next one is answered `busy` until the one before has its `end`.
- **Root alone opens its intake**, by the purpose `side-intake`, while the agent's own
  intake stands. Where that one does not, it is refused `no_run`. It hands the
  connection to the worker with the fork's directive.
- **A restart of the connector changes nothing of it.** The feed is the service's, so a
  side connection that opens again finds the same instance, while the fork stands and
  after it, and goes on from the number that it asks for, as the main one does.
- **Before the first fork** a side connection reads `idle` with `next` 1, as an agent
  with no feed does. The side feed's number is fixed when that connection opens.

What section 8.5.5 loses, it loses of a side feed too. The service's stop ends the real
run and the side run alike.

### 8.6 The log

On a log connection, the service sends each line appended to the agent's `admin.log`
from the length it reads just before it answers `open`, with no history before it.
Every line appended after `open` is sent. A line appended in the moment between that
read and the send of `open` may be sent too, since the service cannot separate the two
without the root program, which writes the log and coordinates nothing with the
service:

```json
{"log":{"line":{...},"through_service":true}}
```

- **`line`** is the appended line's object. A line that is not one JSON object is sent
  as `{"log":{"text":"...","through_service":false}}`, any byte that is not UTF-8
  replaced. A line past 8 KiB is sent as `{"log":{"oversized":<its length>}}` and not
  carried.
- **`through_service` is judged from the line alone**: true where an invocation's line
  names the weaver-admin account's uid as its caller, and false otherwise. The service
  runs the root program only on a control connection's ask, so that uid names exactly
  the acts that came through this socket. An operator's own act carries the uid sudo
  reported, the operator's, or 0 where no sudo set one, and never the weaver-admin
  account's, so it is false. An act that gives the service a run of its own amends this
  rule.
- **A truncation or a replacement of the file** is sent as
  `{"log":{"discontinuity":"truncated"}}` or `"replaced"`, and the service then reads
  the file from its start. A replacement is a new file at the path. A truncation is
  seen where the file is shorter than the service has read, or where the last bytes it
  read before its reading point are no longer the file's, so a file cut and grown past
  that point between two looks is seen too. A file rewritten with those same last bytes
  in place is not seen, and the log is append-only, so nothing the stack does writes
  one.
- **A line appended reaches the connection within 1 second where the connector takes,
  within that second, what is queued ahead of the line.** A connector that takes bytes
  more slowly than they queue holds a new line behind that queue past the second, and
  each small write it takes restarts the stall measure below, so the bound is not
  enforced against a slow reader, only against one that takes nothing. A connector that pauses holds back what queues behind it, and the service
  waits for it without a bound while less than 1 MiB stands unsent. Where 1 MiB stands unsent
  to a connector that does not read, the service closes the connection, sending
  `refused` `log_behind` first where the connection takes it. That line is best effort,
  and a connector that does not read may never receive it. A connector that does not
  read is one that takes no byte for 1 second while 1 MiB stands unsent, the 1 second
  being this section's promise that a line appended reaches the connection within it.
- **Any close of a log connection is a discontinuity for the connector**, with or
  without `log_behind` before it, which it marks as it marks a replacement today.
  Resending toward Weaver Web stays the connector's.
- **The newest log connection of the agent replaces the older when it opens**, and the
  service closes the older, as for a trace connection (section 8.5.3).
- **The log is judged before `open`**: it is opened and judged by every check
  `weaver-admin-Spec` section 8 makes of a log, a non-blocking open of a regular file
  among them. Which groups let the weaver-admin account pass the territory and read the
  log is act one's code stack's. One that does not open or judge is refused `log_unread`
  in place of `open`, and so is one whose bytes just before the length the service reads
  cannot be read, since they say whether that length ends inside a line.
- **While a log cannot be opened, every opening is refused `log_unread`**, so the lines
  appended meanwhile are never sent. A log connection carries lines from the length the
  service reads just before its own `open`, never a history from before that read, and
  the connector marks a discontinuity when an opening is answered `open` again.

### 8.7 Limits

| What | Number | At the limit |
| --- | --- | --- |
| Control connections standing for one agent | 8 | `refused` `full`, closed |
| Log connections standing for one agent | 1 | the newest replaces the older when it opens, which is closed |
| Side connections standing for one agent, from version 15 | 1 | as a trace connection, and neither replaces the other |
| Trace connections standing for one agent | 1 | the newest replaces the older when it opens, which is closed once the line being written to it finishes, within 10 seconds |
| Connections standing at the service | 1024 | `refused` `full`, closed |
| The opening line | 4096 bytes with its newline | `refused` `opening_malformed`, closed |
| The opening's arrival | 10 seconds from the connect | `refused` `opening_late`, closed |
| The service's answer to the opening | 4096 bytes with its newline, within 10 seconds of the opening line, the log's judging included | a judging not done 8 seconds after the opening line is `refused` `log_unread`. A connector bounding its read here reads past it as a fault |
| A connector's line on a control connection | 4096 bytes with its newline | `refused` `ask_malformed`, closed |
| Asks outstanding on a connection | 1 | `refused` `ask_outstanding`, closed |
| The grants of the version opened read | 10 seconds from the ask | `refused` `grants_unread` |
| One verb's grant read | 10 seconds from the ask | `refused` `grant_unread` |
| Runs standing of one agent | 1, with any `show` or `read-loop` beside it, or an `unload` and a `force-unload` beside it | `refused` `busy`, naming the run |
| The root program's object | 64 KiB | `fault` |
| The root program's standard error kept | 16 KiB | cut, `stderr_cut` true |
| A line the service sends on a control connection | 256 KiB: a 64 KiB object, 16 KiB of standard error at most 96 KiB escaped, and the members | a connector bounding its read here reads past it as a fault |
| A run's length | none at the service. The root program's own bounds hold: 900 seconds on a load's start by default (section 3) | the connector's own bound, then `run` |
| Runs remembered per agent | those standing, and the last ended, until the service restarts | `ended` is `null`, under a new `instance` |
| A trace connection's `from` | 10 seconds from `open` | `refused` `ask_malformed`, closed |
| A connector's line on a trace connection | 4096 bytes with its newline | `refused` `ask_malformed`, closed |
| A line of the feed (section 8.5.1) | the worker's line at most 16,777,216 bytes without its newline, with the three members around it | a longer line is recorded `malformed`, its bytes not carried |
| A line the service sends on a trace connection | written whole within 10 seconds of its first byte | the connection closed. The feed keeps every line held |
| `idle` on a trace connection | after 250 milliseconds with nothing sent, then every 5 seconds while nothing is | none |
| An agent's buffer of untaken lines | Weaver Web's size for the agent, at least 32 MiB and at most the ceiling, `--trace-buffer`, which is 64 MiB where it is not set, at least 32 MiB and at most 1 GiB; the ceiling where Weaver Web has set none (sections 8.5.2 and 8.5.4) | `hold`: the worker takes no new turn, and past the last 8 MiB the service stops reading it. `mark_gap`: the line dropped, and a `gap` line once room returns |
| The service's own lines in an agent's buffer | 64 KiB above the size (section 8.5.2) | an intake, or an `on_full` change, that would pass it refused `buffer_full` |
| A log line carried | 8 KiB | the `oversized` marker |
| A log line's delay | 1 second from its append, where the connector takes what is queued ahead of the line within that second | none: the service's promise, which a connector that reads more slowly than lines queue does not receive |
| A log connection's unsent bytes | 1 MiB | closed, `refused` `log_behind` sent first where the connection takes it |
| A frame's bytes (section 8.9) | 1 to 262144, with their sha256 | an `install_loop` framing outside it is `refused` `ask_malformed`, closed |
| An `install_loop`'s bytes | 10 seconds from its line | `refused` `ask_malformed`, closed, nothing started |
| An `install_prompt` frame's bytes (section 8.12) | 1 to 32768, with their sha256; the root program bounds the escaped length at 32768 too | an `install_prompt` framing outside it is `refused` `ask_malformed`, closed |
| A `gate_adopt` frame's bytes (section 8.11) | 1 to 65536, with their sha256 | a `gate_adopt` framing outside it is `refused` `ask_malformed`, closed |
| A `gate_adopt`'s bytes | 10 seconds from its line | `refused` `ask_malformed`, closed, nothing started |
| A `seed_state`, `install_state` or `install_tables` frame's bytes (sections 8.14, 8.16 and 8.18) | 1 to 262144, with their sha256 | a `seed_state`, `install_state` or `install_tables` framing outside it is `refused` `ask_malformed`, closed |
| A `lay_schema` frame's bytes (section 8.16) | 1 to 65536, with their sha256, `version` and `origin` | a `lay_schema` framing outside it is `refused` `ask_malformed`, closed |
| An `install_prompt`'s, a `seed_state`'s, a `lay_schema`'s, an `install_state`'s or an `install_tables`'s bytes | 10 seconds from its line | `refused` `ask_malformed`, closed, nothing started |
| An `install_series`'s frames (section 8.20) | 1 to 256, each of 1 to 262144 bytes with its sha256, and 1 to 67108864 bytes in all | a line or a frame outside it is `refused` `ask_malformed`, closed |
| An `install_series`'s entries | at most 8192 in all, and at most 32 in one frame | a line that names more is `refused` `ask_malformed`, closed. A frame that holds more than 32 is the root program's refusal, `PromptRefused` naming `entries`, answered `ran` |
| The bytes of an install in force for an agent | the agent's `install-bound-bytes`, 262144 to 67108864, and 67108864 where the operator has set none, so the key only lowers it (`weaver-admin-Spec` section 4.1). Past 56623104 bytes an install may need a trace buffer larger than the default (section 8.20) | the root program refuses a series past it `PromptRefused` naming `bound` at the series' line, before it reads a frame, answered `ran`, nothing written. The connection is then closed, unless the last frame was fed already (section 8.20). A key that does not read or is out of that range refuses a series `ConfigInvalid` naming `install-bound-bytes`, answered the same way |
| The room a series needs under `hold` | `needs`, section 8.20's formula, within the size set for the agent's next run less the bytes held. An install needs at most 10 MiB above its bytes | at the ask, `refused` `buffer_short`, no run started. At the run's intake, the run refused `DescriptorsUnusable`, nothing written. Under `mark_gap` it is not judged |
| A frame's line in an open series | 10 seconds from `started`, or from the `fed` before it | `refused` `ask_malformed`, closed. The input ends, and the run goes on to its refusal |
| A frame's bytes in an open series | 10 seconds from its line | `refused` `ask_malformed`, closed. The input ends, and the run goes on to its refusal |
| A series, from `started` to its last frame's last byte | 120 seconds | `refused` `ask_malformed`, closed. The input ends, and the run goes on to its refusal |
| The root program's standard input on a series | the series' line within 30 seconds of the root program's start, each frame within 60 seconds of what came before it, and the end of input within 180 seconds of the start (`weaver-admin-Spec` section 4.1) | the root program refuses `PromptRefused` `frame`, answered `ran` where the connection stands, nothing written. The service stops feeding a frame the root program has not taken within 30 seconds, and closes the connection |
| The root program's standard input on a `lay-schema` | the whole frame and the end of input within 30 seconds of the root program's start (`weaver-admin-Spec` section 4) | the root program refuses `SchemaRefused` `frame`, answered `ran`, nothing laid. The service stops feeding at the same bound, and the run's final line waits for its feed to end |
| The root program's standard input on a `gate-adopt` | the whole frame and the end of input within 30 seconds of the root program's start (`weaver-admin-Spec` section 4) | the root program refuses `GateRefused` `frame`, answered `ran`, nothing laid. The service stops feeding at the same bound, and the run's final line waits for its feed to end |
| The root program's standard input on an `install-loop` | the whole frame and the end of input within 30 seconds of the root program's start (`weaver-admin-Spec` section 4) | the root program refuses `LoopRefused` `frame`, answered `ran`, nothing laid. The service stops feeding at the same bound, and the run's final line waits for its feed to end |
| A `read-loop`'s or a `read-prompt`'s header on its standard output | 4096 bytes with its newline, then exactly the count it names | `fault`, nothing forwarded |
| A `loop` answer | its line, at most 4096 bytes with its newline, then at most 262144 bytes | a connector bounding its read here reads past it as a fault |
| A send on a control connection (`open`, a refusal, `grants`, `started`, `ran`, `fault`, `run`, a `loop` frame), and a refusal that closes a connection of any purpose | written whole within 10 seconds of its first byte | the connection closed, a run machine A admitted going on. A connector that stops reading holds no place past it |

The connector's own bounds (its 960 seconds on a verb, its 1,080 seconds of grace at a
stop, its 16 asks queued, its record bound of 2 MiB on the trace) are the connector's and
bind nothing here.

### 8.8 The state table

Two machines: machine K, one per connection, and machine A, one per agent at the
service. The connector causes the C events, the service the V events, and the machine
the M events.

| State | What holds |
| --- | --- |
| K0 | Accepted. The peer's uid is read |
| K1 | Admitted, waiting for the opening line |
| K2 | Control, no ask outstanding |
| K3 | Control, a grants ask outstanding |
| K4 | Control, a verb ask outstanding (a `verb`, section 8.9's `install_loop`, `loop`, `loops` or `remove_loop`, section 8.11's `gate_request` or `gate_adopt`, section 8.12's `install_prompt`, `prompt`, `save_points` or `restore_named`, section 8.13's `check_model`, section 8.14's `seed_state`, section 8.16's `lay_schema` or `install_state`, section 8.17's `held_turn`, section 8.18's `install_tables`, section 8.19's `set_conversation`, or section 8.20's `install_series`), its grant being read, or its run admitted and sudo starting on its line |
| K5 | Control, a verb ask outstanding, its run started, and for an `install_series` its last frame fed and the input ended |
| K6 | Control, a run ask outstanding |
| K7 | Trace, after `open` (version 11 or later): waiting for `from` |
| K11 | Trace, sending the feed from the number named (section 8.5.3) |
| K8 | Log, after `open`: lines as appended |
| K9 | Closed |
| K10 | Control, an `install_loop` line (version 2 or later), a `gate_adopt` line (version 3 or later), an `install_prompt` line (version 4 or later), a `seed_state` line (version 6 or later), a `lay_schema` or `install_state` line (version 8 or later), or an `install_tables` line (version 9 or later) judged, its bytes arriving |
| K12 | Control, an `install_series` outstanding (version 12 or later), its run started and its series open: waiting for the next frame's line (section 8.20) |
| K13 | Control, an `install_series` outstanding, a frame's line judged, its bytes arriving |

| State | Event | Next, and what is sent |
| --- | --- | --- |
| K0 | V: the peer's uid is the connector's, or root's | K1. Root's opens `intake` alone (section 8.1), which is the root program's and not this table's |
| K0 | V: any other uid | K9, nothing sent, the service's log names the uid |
| K0 | V: a bound of section 8.1 is met | K9, `refused` `full` |
| K1 | C: a control or log opening line that judges | K2 or K8 by its purpose, `open` sent |
| K1 | C: a trace opening line that judges, at version 11 or later | K7, `open` sent. An older trace connection of the agent is closed once the line being written to it finishes, within 10 seconds |
| K1 | C: a trace opening line at a version from 1 to 10 | K9, `refused` `relay_unreachable` |
| K1 | C: an unknown version or purpose, a refused name, or an unread log | K9, `refused` with its word |
| K1 | C: a line past 4096 bytes, one that does not parse, or a version that is not a positive integer | K9, `refused` `opening_malformed` |
| K1 | V: a newer trace or log connection of the agent opens | no change. Neither rule of section 8.1 reaches a connection whose opening line is not yet judged |
| K1 | V: 10 seconds pass with no line | K9, `refused` `opening_late` |
| K2 | C: `grants` | K3 |
| K2 | C: `verb` naming one of the eight, with a principal of its shape | K4. The grant is read now |
| K2 | C: `verb` naming another verb | K2, `refused` `verb_unknown` |
| K2 | C: `install_loop` on a connection of version 2 or later, with a frame and a principal of their shapes | K10 |
| K2 | C: `loop` on a connection of version 2 or later, with a principal of its shape | K4. The grant of `read-loop` is read now |
| K2 | C: `gate_request` on a connection of version 3 or later, with a principal of its shape | K4. The grant of `gate-request` is read now |
| K2 | C: `gate_adopt` on a connection of version 3 or later, with a frame and a principal of their shapes | K10 |
| K2 | C: `install_prompt` on a connection of version 4 or later, with a frame and a principal of their shapes | K10 |
| K2 | C: `prompt` or `save_points` on a connection of version 4 or later, with a principal of its shape | K4. The grant of `read-prompt` or `list-save-points` is read now |
| K2 | C: `restore_named` on a connection of version 4 or later, with a principal and a save point of their shapes | K4. The grant of `restore` is read now |
| K2 | C: `check_model` on a connection of version 5 or later, with a principal of its shape | K4. The grant of `check-model` is read now |
| K2 | C: `seed_state` on a connection of version 6 or later, with a frame and a principal of their shapes | K10 |
| K2 | C: `lay_schema` or `install_state` on a connection of version 8 or later, with a frame and a principal of their shapes | K10 |
| K2 | C: `install_tables` on a connection of version 9 or later, with a frame and a principal of their shapes | K10 |
| K2 | C: `held_turn` on a connection of version 9 or later, with an `answer`, a `run`, a `turn` and a principal of their shapes | K4. The grant of `release-turn` or `refuse-turn`, by its `answer`, is read now |
| K2 | C: `set_conversation` on a connection of version 9 or later, with a `channel`, a `conversation` and a principal of their shapes | K4. The grant of `set-conversation` is read now |
| K2 | C: `install_series` on a connection of version 12 or later, with `frames`, `bytes`, `entries` and a principal of their shapes | K4. The grant of `install-state` is read now, before any frame is sent |
| K2 | C: `loops` on a connection of version 10 or later, with a principal of its shape | K4. The grant of `read-loop` is read now |
| K2 | C: `remove_loop` on a connection of version 10 or later, with a `name` and a principal of their shapes | K4. The grant of `remove-loop` is read now |
| K2 | C: `run` | K6 |
| K2 | C: `keep_save_points` on a connection of version 14 or later, with one of `keep`, `mark` and `unmark` and a principal of their shapes | K4. The grant of `keep-save-points` is read now |
| K2 | C: `fork` on a connection of version 15 or later, with section 8.21's members, `go_on` an object, and a principal of its shape | K4. The grant of `fork` is read now, before any frame is sent. Machine A admits it only with a side connection standing and every line of the last side run taken |
| K2 | C: `end_fork` on a connection of version 15 or later, with a principal of its shape and nothing more | K4. The grant of `end-fork` is read now |
| K2 | C: `trace_full` on a connection of version 11 or later, of its shape (section 8.5.4) | K2, `trace_full` answered at once, or `refused` `agent_unknown`, `buffer_refused` or `buffer_full`. No run of the agent's makes it wait. It is `refused` `busy` in one case, a change of `on_full` from the intake of a series' run to that run's `end` |
| K2 | C: an unknown ask | K2, `refused` `ask_unknown` |
| K2 | C: a line that does not parse, past 4096 bytes, naming `length` where section 8.2 refuses it, an `install_loop`, a `gate_adopt`, an `install_prompt`, a `seed_state`, a `lay_schema`, an `install_state` or an `install_tables` whose frame is of another shape, a `restore_named` whose save point is of another shape, a `held_turn` whose `answer`, `run` or `turn` is of another shape, a `set_conversation` whose `channel` or `conversation` is of another shape, an `install_series` of version 12 or later whose `frames`, `bytes` or `entries` is of another shape or out of its range, an `install_loop`, a `loop` or a `remove_loop` of version 10 or later whose `name` or `max_decodes` is of another shape, an ask at any version whose line names a member twice, a principal of another shape, or a `trace_full` with a member other than `on_full` and `buffer` or an `on_full` other than `hold` or `mark_gap` (section 8.5.4) | K9, `refused` `ask_malformed` |
| K2 | C: close | K9 |
| K3 | V: the grants of the version opened read | K2, `grants` naming the granted lines |
| K3 | V: a read fails, or 10 seconds pass | K2, `refused` `grants_unread` |
| K3 | C: close | K9 |
| K4 | V: granted, machine A admits the run, and sudo starts on its line | K5, `started` with the run's id. For an `install_series` the next state is K12, and the service writes the series' line to the root program's standard input there, before any frame |
| K4 | V: not granted | K2, `refused` `not_granted` |
| K4 | V: the grant cannot be read within 10 seconds | K2, `refused` `grant_unread` |
| K4 | V: granted, and machine A refuses the run | K2, `refused` `busy` naming the run that holds the agent |
| K4 | V: an `install_series` granted, no run of the agent standing, its setting `hold`, and its buffer's room less than the series needs (section 8.20) | K2, `refused` `buffer_short`. Judged in the one step in which machine A would take the run, which it does not take |
| K4 | V: granted, machine A admits the run, and sudo does not start on its line | K2, `refused` `not_started`. A run machine A holds leaves it, with nothing kept as the last ended |
| K4 | C: close, before the read answers | K9. Nothing starts |
| K4 | C: close, after the read answers granted | K9. The start goes on as if the connection stood. An `install_series`' input ends once its line is written, so its run refuses and writes nothing. A run machine A admitted, a `show`, a `read-loop`, a `read-prompt` or a `list-save-points` excepted, stands there from the grant and is kept once it ends |
| K5 | V: the root program ends with exit 0 or 1 and one object, a `read-loop` or a `read-prompt` at exit 0 excepted | K2, `ran` |
| K5 | V: a `read-loop` ends with exit 0, its header and the bytes it names agreeing | K2, the `loop` frame, or `loop` `none` |
| K5 | V: a `read-prompt` ends with exit 0, its header and the bytes it names agreeing | K2, the `prompt` frame, or `prompt` `none`, `unkept` or `unknown` |
| K5 | V: it ends any other way, a `read-loop`'s or a `read-prompt`'s header and bytes disagreeing included | K2, `fault` |
| K5 | C: close | K9. The run goes on, kept in machine A unless it is a `show`, a `read-loop`, a `read-prompt` or a `list-save-points` |
| K6 | V: machine A read | K2, `run` |
| K6 | C: close | K9 |
| K10 | C: the last of the frame's bytes | K4. The grant of `install-loop`, of `gate-adopt` for a `gate_adopt`, of `seed` for a `seed_state` or for an `install_prompt` on a connection of version 4 to 7, of `install-state` for an `install_state` or for an `install_prompt` on a connection of version 8 or later, of `lay-schema` for a `lay_schema`, or of `install-tables` for an `install_tables`, is read now |
| K10 | V: 10 seconds pass from the line before the last byte | K9, `refused` `ask_malformed`, nothing started |
| K10 | C: close | K9. Nothing starts |
| K12 | C: the line of the series' next frame, of its shape, its `length` within what the series' `bytes` leave and, on the last frame, exactly what they leave | K13 |
| K12 | C: any other line: a frame's line out of order, of another shape, or one whose `length` passes what the series' `bytes` leave or, on the last frame, leaves them short | K9, `refused` `ask_malformed`. The input ends, and the run goes on to its end |
| K12 | V: the series' line is not written whole to the root program within 30 seconds of `started` | K9, closed. The input ends, and the run goes on to its end, kept as every started run is |
| K12 | V: 10 seconds pass from `started`, or from the last `fed`, with no frame's line | K9, `refused` `ask_malformed`. The input ends, and the run goes on to its end |
| K13 | C: the last of the frame's bytes | the service writes the frame's line and its bytes to the root program's standard input. Once they are written whole: `fed` naming the frame, and K12, or K5 after the series' last frame, the input ended there |
| K13 | C: bytes after the frame's last, before its `fed` | no change. The service reads nothing from the connector between a frame's last byte and its `fed`: the bytes wait, and are read in K12 as the next line |
| K13 | V: 10 seconds pass from the frame's line before its last byte | K9, `refused` `ask_malformed`. The input ends, and the run goes on to its end |
| K13 | V: the root program stands and does not take the frame within 30 seconds | K9, closed. The input ends, and the run goes on to its end |
| K12, K13 | V: 120 seconds pass from `started` before the last frame's last byte | K9, `refused` `ask_malformed`. The input ends, and the run goes on to its end |
| K12, K13 | V: the root program ends before the series' last frame is fed, as it does where it refuses the bound at the series' line (section 8.20) | K9. The run's final line is sent, `ran` where it wrote its object and `fault` where it did not, then the connection is closed, since a frame's bytes may be on their way. A write of the series' line or of a frame that fails because the root program has ended is this row |
| K12, K13 | C: close | K9. The input ends. The root program refuses the cut series before any lock and writes nothing, and its refusal is kept in machine A as the last ended |
| K2 to K6 | C: a line while an ask is outstanding | K9, `refused` `ask_outstanding`. A run machine A admitted goes on. In K10 every byte up to the frame's `length` is the frame's, and none is a line |
| K1 to K6, K10, K12, K13 | V: a send not written whole within 10 seconds (section 8.7) | K9, closed. A run machine A admitted goes on, and an open series' input ends |
| K7 | C: a `from` naming a number no higher than the next line's | K11. A number below the oldest line held sends `gone` first, then the lines from the oldest held |
| K7 | V: 10 seconds pass from `open` with no `from` | K9, `refused` `ask_malformed` |
| K7, K11 | C: a line that is not a `from` or a `taken` of section 8.5.3's shapes, a `from` above the next line's number, or a `taken` above the highest line sent | K9, `refused` `ask_malformed` |
| K11 | V: a line of the feed numbered, or held and not yet sent | K11, the line sent whole, in number order |
| K11 | V: 250 milliseconds pass with nothing sent, or 5 seconds since the last `idle` | K11, `idle` naming the next number |
| K11 | C: a `from` naming a number no higher than the next line's | K11. The line being written finishes, then the lines from the number named, `gone` first where it is below the oldest held |
| K11 | C: a `taken` naming a number no higher than the highest line sent | K11. The lines through its number are freed for the agent, a number below the last `taken` ignored |
| K7, K11 | V: a newer trace connection of the agent opens | K9, closed once the line being written finishes, within 10 seconds |
| K7, K11 | V: a send not written whole within 10 seconds | K9, closed. The feed keeps every line held |
| K7, K11 | C: close | K9. The feed keeps every line held |
| K8 | V: a line appended | K8, `log` with `line` or `text`, or the `oversized` marker past 8 KiB |
| K8 | V: the file truncated or replaced | K8, the `discontinuity` marker, the file read from its start |
| K8 | C: any byte | K9, `refused` `ask_malformed` |
| K8 | V: a newer log connection of the agent is opened | K9, closed |
| K8 | V: 1 MiB stands unsent | K9, `refused` `log_behind` where the connection takes it |
| K8 | C: close | K9 |
| any | M: the sudo rule is edited | no change. The next verb ask reads the rule as it stands then |

| State | What holds |
| --- | --- |
| A0 | No run of the agent stands. The last run that ended, a `show`, a `read-loop`, a `read-prompt` or a `list-save-points` excepted, is kept, or none since the service started |
| A1 | One run stands, from its grant |
| A2 | An `unload` and a `force-unload` beside it stand |

| State | Event | Next |
| --- | --- | --- |
| any | a `show`, a `loop`, a `prompt` or a `save_points` ask, granted | no change. It starts beside whatever stands, and is not a run this machine holds |
| any | a `show`, a `read-loop`, a `read-prompt` or a `list-save-points` ends | no change. Its final line goes to its own connection alone, never kept as the last ended |
| A0 | an `install_series`, granted, that the agent's buffer has no room for under `hold` (section 8.20) | A0. No id is drawn, and nothing is kept |
| A0 | a verb ask other than `show`, `loop`, `prompt` or `save_points`, an `install_loop`, a `gate_request`, a `gate_adopt`, an `install_prompt`, a `restore_named`, a `check_model`, a `seed_state`, a `lay_schema`, an `install_state`, a `held_turn`, an `install_tables` or an `install_series` the row above does not take included, granted | A1, holding that run, its id drawn now, before sudo starts on its line. An `install_series`' run holds the agent from here to its final line, while its frames cross |
| A1 | a `force-unload` ask, granted, while the run A1 holds is an `unload` | A2, holding both |
| A1 | any other verb ask but `show`, `loop`, `prompt` or `save_points`, granted | A1, that ask refused `busy` |
| A1 | the run A1 holds ends | A0, its final line kept as the last ended |
| A1 | sudo cannot be started on the line of the run A1 holds | A0, nothing kept in its place. The last ended stays as it was |
| A2 | another verb ask but `show`, `loop`, `prompt` or `save_points`, granted | A2, that ask refused `busy` |
| A2 | the `unload` or the `force-unload` ends | A1, holding the one still standing, the ended one's final line kept as the last ended |
| A2 | sudo cannot be started on the line of the `unload` or the `force-unload` | A1, holding the other. The last ended stays as it was |
| any | the asking connection closes | no change |
| any | the service restarts | A0 with no run kept, under a new `instance`. A root program it started runs on, under the root program's own lock, where the install meets section 8.4's requirement |

**Machine A is one per agent, whatever version each connection opened at.** A
connection of an older version sees a newer version's run under its own name, the one
exception to section 8.2's rule that an older version's exchanges never change: an
`install-loop` asked on a connection of version 2 or later, or a `gate-request` or
`gate-adopt` asked on a connection of version 3 or later, or a `seed` asked on a
connection of version 4 or later, or a `check-model` asked on a connection of version 5
or later, or a `lay-schema` or an `install-state` asked on a connection of version 8 or
later, or a `release-turn`, a `refuse-turn`, an `install-tables` or a
`set-conversation` asked on a connection of version 9 or later, is named in an older connection's `standing`, `ended`
and `busy` by that line's name. One connector stands for an agent, so the two versions meet only
where a connector changes version, and hiding a standing run would read as "did not run"
for a run that stands.

**A second exception, `restore`.** The declaration's `[restore]` retires on the
operator's answer of 2026-12-02, so the root program's `restore` takes the save point's
name on its standard input. A version 1 `verb` ask of `restore` feeds none, and the root
program answers it with its refusal `RestoreUnnamed` at exit 1, carried in `ran`. A
connector names a save point with version 4's `restore_named`.

**A third exception, `trace_full`.** From the intake of a series' run to that run's
`end`, a change of `on_full` is refused `busy` on a connection of any version from 11
(section 8.5.4), since the setting is the agent's and not the connection's. A connector
of version 11 meets it only beside a series run at a root shell, or one asked on another
connector's connection.

**A fourth exception, a member named twice.** An ask whose line names a member twice in
any object is `ask_malformed` at every version (#833). Before, an ask of version 8 or
below was read with one of the two values, and nothing said which.

**The invariants.**

- **S1.** sudo starts on a root program's line only from K4, after a read of that verb's
  grant on that agent, made in that request after its ask arrived, answering granted. No
  path from K2 reaches K5 without it.
- **S2.** Nothing enters S1's read from a grants answer, an earlier ask, or another
  connection.
- **S3.** The principal enters no decision: not S1's read, not machine A, and not the
  root program's arguments.
- **S4.** A run's end does not depend on its connection. A close before the grant's
  read answers starts nothing. A run stands from its grant, when machine A takes it, and
  a `run` answer lists it from then. From the moment sudo is started on its line, the
  run goes on to its end, whether or not `started` reached the connector, and is kept
  unless it is a `show`, a `read-loop`, a `read-prompt` or a `list-save-points`. A run on which sudo cannot be started leaves
  `standing` with nothing kept as `ended`.
- **S5.** At most one run of an agent stands, except a `show`, a `read-loop`, a
  `read-prompt` or a `list-save-points`, each of
  which starts beside any run, and the `force-unload` beside an `unload` of A2.
- **S6.** Every ask gets exactly one final line, or the connection closes. A verb's
  `started` comes before its final line. An `install_series`' `fed` lines come between
  the two, one for each frame fed and in the frames' order.
- **S7.** On a trace connection the feed's lines are sent in number order, each whole,
  with the bytes it was numbered with. A line is freed only by a `taken` naming it or a
  later line, never by a send, a close or a newer connection. Every line of the feed
  between the last `taken` and the newest line numbered is held, so a `from` at any of
  them sends it again.
- **S8.** A refusal of the service's own is a `refused` line, never inside the root
  program's object and never an exit code. A refusal of the root program's is inside its
  object, at exit 1, carried untouched.
- **S9.** A frame's bytes cross untouched. An `install_loop`'s, a `gate_adopt`'s, an
  `install_prompt`'s, a `seed_state`'s, a `lay_schema`'s, an `install_state`'s or an
  `install_tables`'s bytes, and every frame of an `install_series`, reach the root
  program only after its grant's read answers granted, and as they
  arrived. A `loop` or a `prompt`
  frame is sent only once its bytes agree with the root program's header, and never in
  part.
- **S10.** A series' frames reach the root program in number order, each after the
  one before it was written whole, and the input ends after the last frame or where
  the series is cut. `fed` says a frame was written to the root program's standard
  input and nothing of how it judged. The service holds one frame of a series at a
  time and never the series.

### 8.9 The loop, in and out (version 2)

**Version 2 adds two control asks**, on the operator's answer of 2026-11-26 (77 (f))
and his words of 2026-11-29, "On the loop one, it needs to be in and out":
`install_loop` puts an agent's loop wire file in, and `loop` reads it back. Nothing of
version 1 changes. On a version 1 connection `loop` is `ask_unknown`, and so is an
`install_loop` whose body does not name `length`. One that names it is `ask_malformed`
(section 8.2). Both asks
go through fixed root lines under sudo, `weaver-admin install-loop <agent>` and
`weaver-admin read-loop <agent>` (`weaver-admin-Spec` sections 2 and 4), since the
loop folder is root's, grouped to the agent's own group, and the weaver-admin account
holds neither.

**The frame.** Section 8.2's form, used both ways: one line, an object naming `length`
and `sha256`, then exactly `length` raw bytes.
- `length` is an integer from 1 to 262144, the 256 KiB the root program's judge of the
  loop folder holds for the wire file.
- `sha256` is 64 lowercase hex characters, the digest of the bytes that follow.
- The bytes are the file's text, carried untouched and never escaped.
- A line that frames nothing (a `length` out of range or not an integer, a `sha256` of
  another shape) is refused `ask_malformed` and closes the connection, since what
  follows it can no longer be told from a line.

**`install_loop`**, then the bytes:

```json
{"install_loop":{"length":5120,"sha256":"<64 hex>","principal":{"kind":"server"}}}
```

- **The bytes arrive within 10 seconds of the ask line**, or the connection is refused
  `ask_malformed` and closed, and nothing starts.
- **The ask has arrived once its last byte has.** From then on it is a verb ask of
  section 8.4 by the verb `install-loop`, in everything:
  - its grant read in the request on the fixed line, with `not_granted` and
    `grant_unread`;
  - machine A's one run at a time, so it is `busy` beside any run but a `show` or a
    `read-loop`;
  - `started`, then `ran` or `fault`;
  - the run going on past a close, listed in `standing` and kept as `ended`;
  - the principal kept in the service's own log.

  Where it is refused, its bytes are dropped.
- **The service writes the frame to the root program's standard input**: one line,
  exactly `{"length":N,"sha256":"<hex>","name":"default"}` with the ask's two values and
  no other member, the principal left out, then the bytes, then the end of input
  (`weaver-admin-Spec` section 4). From version 10 the line names the ask's own loop
  (below). The service
  judges neither the digest nor the text. The root program judges both, and a refusal of
  either travels inside its object.
- **`ran` carries the root program's object.** At exit 0 it is `LoopInstalled`, naming
  `sha256`, `bytes`, `name` and `max_decodes`, at every version. At exit 1 it is a
  refusal: any refusal a root line answers before it reaches the loop (a name, an
  agent), and the install's own (`weaver-admin-Spec` section 4):
  - `LoopRefused`, naming what in the input failed;
  - `BoundaryUnverified`, for a loop folder out of shape;
  - `InvocationInFlight`, where another command holds the agent.
- **An install changes no running agent.** A load reads the wire file once, and the next
  load runs what the install laid. A reload is `unload`, then `load`.

**`loop`**:

```json
{"loop":{"principal":{"kind":"server"}}}
```

- **It is a verb ask by the verb `read-loop`, as `show` is.** Its grant is read in the
  request. It starts beside any run, and is never listed in `standing` or kept as
  `ended`. `started` is sent once sudo is running on its fixed line, as section 8.4
  has it. The service writes `{"name":"default"}` and a newline to the root program's
  standard input, then the end of input, and from version 10 the ask's own name.
- **Its final line, where a loop is laid.** The root program exits 0, having written its
  header and exactly the bytes the header names. The service then sends the frame:

  ```json
  {"loop":{"length":5120,"sha256":"<64 hex>","laid":"2026-11-29T23:30:00Z"}}
  ```

  then the bytes.
  - `laid` is the wire file's modification time, which the install sets to the moment it
    lays the file, in UTC to the second.
  - The service sends the header only once the bytes agree with the root program's count
    and digest. So a connector reads a frame whose bytes are what was read, or no frame.
- **Where none is laid:** the root program exits 0 with `NoLoop`, and the answer is
  `{"loop":{"none":{}}}`.
- **A refusal:** the root program exits 1 with its refusal, and the answer is `ran`, as
  every refusal travels. That is a loop folder out of shape, or the judge's refusal a
  load would meet, so a connector can say why a load would refuse.
- **A fault:** the answer is `fault` for any other end, or for a header that disagrees
  with what follows it. That covers a short count, bytes past the count, a digest that
  differs, and a header past 4096 bytes or of another shape.
- **A read takes no lock, not even `show`'s shared hold, and changes nothing.** It writes no file and no trace event,
  and its `admin.log` line is a read's, as `show`'s is (`weaver-admin-Spec` section 8).
  It names what is laid, which the next load runs. What the running load runs is the
  `load` event's composer, `file` and `sha256`, and from version 10 its `loops`, each
  loop's `name`, `file`, `sha256` and `max_decodes` (`weaver-trace-Spec` section 3),
  which a connector compares with the read's `sha256`.

**The record of an install.** The root program's install appends one `admin.log` line,
as every verb's outcome does. From the rename on, that line names the sha256 and the
byte count laid, a refusal of the judge after it included (`weaver-admin-Spec` section
4). The digest reaches
the trace at the next load, as the `load` event's composer, which names the loop the run
composes with. That is how this contract meets the operator's ruling of 2026-11-26, that
the root program "puts the file's digest in the trace": the trace stays the worker's
alone to author. This reading is the planning seat's of 2026-11-29, and stands until the
operator rules a kind of its own.

**Not opened by version 2:** a reload verb, a removal of a loop, a list of the loop
folder, a read of anything in it but the wire file, and any history of loops. Version
10 opens the list of the laid loops and the removal of one, on its own line.

**Version 10 names the loop**, with the loop seam's version 7
(`weaver-coordinator-loop-contract` section 2.5), on the operator's rulings of 2026-12-16
that every source at the gate is declared to a predefined loop
(`state-management-spec-15` VB-LOOP and VB-ROUTE). An agent lays up to 8 loops by
name, and each declares its own decode cap. Version 10 changes nothing else, and
`seed_state`'s removal moves to a later version, not yet named (section 8.16).

- **`install_loop` gains `name` and `max_decodes`.**

  ```json
  {"install_loop":{"length":5120,"sha256":"<64 hex>","name":"triage","max_decodes":3,"principal":{"kind":"server"}}}
  ```

  `name` is 1 to 64 bytes of `a` to `z`, `0` to `9` and `-`, other than `wires`, the
  retired layout's one wire file's name, and is required.
  `max_decodes` is an integer from 1 to 63, or absent for 8. An ask of another shape is
  `ask_malformed`, and nothing starts. The service writes both to the root program's
  standard input, in the frame's line after `length` and `sha256`:
  `{"length":N,"sha256":"<hex>","name":"<name>"}`, or that line ending
  `,"max_decodes":C}` where the ask named a cap. The strict sudo rule fixes the command
  line and takes no argument a caller chooses. An install of a name already laid
  replaces that loop alone.
- **`loop` gains `name`**, required, and reads back that one loop:

  ```json
  {"loop":{"name":"triage","principal":{"kind":"server"}}}
  ```

  The service writes `{"name":"<name>"}` and a newline to the root program's standard
  input. The frame gains `name` and `max_decodes` after `laid`,
  `{"loop":{"length":5120,"sha256":"<64
  hex>","laid":"2026-11-29T23:30:00Z","name":"triage","max_decodes":3}}`, and where no
  loop of that name is laid the answer is `{"loop":{"none":{}}}`.
- **`loops` lists the laid loops**, under `read-loop`'s grant, on its fixed line:

  ```json
  {"loops":{"principal":{"kind":"server"}}}
  ```

  The service writes `{"list":{}}` and a newline to the root program's standard input.
  The root program answers `LoopsListed`, every laid loop by `name`, `sha256`, `bytes`,
  `laid` and `max_decodes`, in name order and no bytes after it, and the final line is
  `{"loops":[{"name":"default","sha256":"<64
  hex>","bytes":5120,"laid":"2026-11-29T23:30:00Z","max_decodes":8}]}`, `{"loops":[]}`
  where none is laid. A list of more than 8, out of name order, of a loop with another
  member, or followed by bytes is a `fault`. It starts as `loop` does, beside any run.
  On a connection below version 10, `loops` is `ask_unknown`.
- **`remove_loop` removes one laid loop**, on the operator's approval of 2026-12-17,
  under the grant of its own line, `remove-loop`, the twenty-third:

  ```json
  {"remove_loop":{"name":"triage","principal":{"kind":"server"}}}
  ```

  `name` is required and judged as `loop`'s is, `wires` refused. The service writes
  `{"name":"<name>"}` and a newline to the root program's standard input. It is a run
  of machine A, so it is `busy` beside any run but a `show` or a read, then `started`,
  then `ran` or `fault`, listed in `standing` and kept as `ended`, as a verb's run is
  (section 8.4). The root program takes the invocation lock, removes the loop's wire
  file and its cap, and answers `{"kind":"loop_removed","name":"<name>"}`, or `NoLoop`
  where no loop of the name is laid; its `admin.log` line names the removed file's
  sha256 (`weaver-admin-Spec` section 4, `remove-loop`). A loaded agent keeps the loops
  its load read until the next load. Removing the last loop is allowed, and a serving
  load then refuses as one with no loop laid does. The removal does not look at the
  routes: a route naming a removed loop is refused at the next load, so Weaver Web
  removes a loop only after it lays routes that no longer name it. On a connection
  below version 10, `remove_loop` is `ask_unknown`. An agent made before version 10 has
  no `remove-loop` line in its rule, so its `remove_loop` answers `not_granted`, and it
  is recreated to gain it.
- **The root program's answer to a read is the answer to its ask.** A list answered by
  a frame or `NoLoop`, a name answered by a list, and a frame naming another loop than
  the one asked are each a `fault`. The root program's `LoopLaid` header is exactly
  `{"kind":"loop_laid","sha256","bytes","laid","name","max_decodes"}`, a member past
  these a `fault`, and the service writes its `bytes` as the frame's `length`.
- **A line naming a member twice is `ask_malformed`**, as every ask's is at every version
  (section 8.2), so `{"name":"evil","name":"triage"}` never reads `triage`.
- **On a connection below version 10, `install_loop` and `loop` are the loop
  `default`'s**, on the planning seat's answer of 2026-12-17: the service writes
  `"name":"default"` and no cap, and the frame it sends carries neither `name` nor
  `max_decodes`, as before. So an install below version 10 lays `default`'s cap as 8,
  replacing a cap a version 10 install laid.
- **`LoopRefused` names four more causes** (`weaver-admin-Spec` section 4): `name`, a
  name outside the grammar; `cap`, a cap out of range; `count`, a ninth name where 8 are
  laid; and `input`, a read's line of another shape. A loop folder holding the retired
  layout's one wire file, `wires.py`, refuses `BoundaryUnverified` naming it, whatever
  stands beside it. `deploy/update-stack.sh` moves it, before an agent's validate, to
  `default.py` beside a cap of 8 (`HowToDeployANewAgent.md` section 4).
- **A restore does not change the laid loops.** They stand in the agent's folder, not in
  state, so a save point restored runs with the loops laid at the next load.
- **A route names a loop by this name** (`state-management-spec-15` VB-ROUTE), and a
  load whose routes name a loop not laid is refused, naming the route. That refusal
  is the first child of act D's, D1, not this version's code act.
- **The transcript gains these lines** (section 8.10): the version 10 control opening
  and its `open`, an `install_loop` naming `triage` answered `started` then a `ran`
  carrying `LoopInstalled`, a `loop` of `triage` answered `started` then its frame, a
  `loop` of a name not laid answered `none`, a `loops` answered `started` then the list,
  a `remove_loop` of `triage` answered `started` then a `ran` carrying `LoopRemoved`, a
  `remove_loop` of a name not laid answered `started` then a `ran` carrying `NoLoop`,
  and an `install_loop` whose `name` is out of its grammar refused `ask_malformed`. The
  opening refused `version_unknown` moves from version 10 to version 11.

### 8.10 What the socket does not carry, and the fake

**Not carried:** the pairing, gate-con's own link and the turns it relays, an edit of an
agent's configuration, and what sections 8.9, 8.11, 8.12, 8.13, 8.14, 8.15, 8.16, 8.17,
8.18, 8.19, 8.20, 8.21 and 8.22 leave unopened. A new verb or a new message arrives only
by an amendment of this contract.

**A fake service can be written from this section alone**, for the connector's tests
(issue 645, section 7). It listens at a temporary path, admits its test's uid in place
of the connector account's, and can:

- refuse an opening with a given word of section 8.2 (`log_unread`, `full`,
  `version_unknown`, `relay_unreachable` among them), and delay its answer to an
  opening.
- answer the grants with a configured list, refuse them `grants_unread`, or send nothing
  past 10 seconds.
- answer a verb with `started` and a configured exit code and object, `show` from a
  state it holds (`InTransition` for a set count), refuse it with any word of section
  8.4, end it as a `fault`, or delay its final line.
- refuse a verb `busy` naming a run, and refuse `not_granted` a verb that a grants answer
  before it listed.
- drop a control connection between the grant's read and `started`, or while a verb
  runs, and answer a later `run` with that run standing, with `started_ms` `null` before
  its start, or ended, or, where its scripted start failed, neither.
- forget its runs as a restart does, drawing a new `instance`, while a run it scripted
  goes on.
- append lines to an agent's feed (section 8.5.1) before and after it takes its state,
  and record each verb it ran with its principal.
- on a trace connection at version 10 or below, refuse the opening `relay_unreachable`.
  At version 11, answer `open`, read `from`, and send a scripted feed from the number
  named: its lines with their numbers and chain, each body of section 8.5.1, a line
  whose chain is broken or whose number is skipped where the test asks, `gone` for a
  number below the oldest it holds, and `idle` while nothing is sent. It frees the lines
  each `taken` names, refuses a malformed line `ask_malformed` and closes, lets the
  newest trace connection replace the older, and records every `from` and `taken` it
  read.
- on a log connection, send scripted lines with their flag, markers, and `log_behind`,
  let the newest log connection replace the older when it opens, and close.
- speak version 1 alone, refusing a later opening `version_unknown`, or version 2, 3, 4,
  5, 6, 7, 8, 9, 10, 11, 12 or 13, refusing an opening above the version it is set to, and
  at 13 also one of 12 where the service it stands for speaks no 12 (section 8.21). At
  version 2 it answers the ten grants, and at version 2 or later an `install_loop` with
  `started` and a configured object, recording the bytes it took. It answers a `loop`
  with a configured frame, `none`, a refusal or a `fault`. It refuses either
  `not_granted` or `busy`, and refuses an `install_loop` whose bytes run late
  `ask_malformed`.
- at version 3, answer the twelve grants. It answers a `gate_request` with
  `started` and a configured `GateRequest` or refusal, and a `gate_adopt` with `started`
  and a configured `GateAdopted` or refusal, recording the bytes it took. It refuses
  either `not_granted` or `busy`, and a `gate_adopt` whose bytes run late
  `ask_malformed`.
- at version 4, answer the fifteen grants. It answers an `install_prompt` with
  `started` and a configured `PromptSeeded` or refusal, recording the bytes it took, a
  `prompt` with a configured frame, `none`, `unkept`, `unknown`, a refusal or a `fault`, a `save_points` with
  a configured `SavePoints`, and a `restore_named` with a configured `RestoreNamed` or
  refusal, recording the name. It refuses an `install_prompt` or a `restore_named`
  `not_granted` or `busy`, and an `install_prompt` whose bytes run late `ask_malformed`.
- at version 5, answer the sixteen grants. It answers a `check_model` with `started` and
  a configured `ModelChecked` or refusal, `ModelMismatch` among them, and refuses it
  `not_granted` or `busy`.
- at version 6, answer the sixteen grants. It answers a `seed_state` with `started` and a
  configured `StateSeeded` or refusal, recording the bytes it took, and refuses it
  `not_granted` or `busy`, and one whose bytes run late `ask_malformed`.
- at version 7, answer the sixteen grants, and carry `started_ms`, read from its fixed
  clock, and a configured `elapsed_ms` on every `ran` and `fault` it sends on a
  connection of version 7 or later, leaving both out on an older connection and in an
  `ended` it renders there (section 8.15).
- at version 8, answer the eighteen grants. It answers a `lay_schema` with `started` and
  a configured `SchemaLaid` or refusal, and an `install_state` with `started` and a
  configured `StateSeeded` or refusal, recording the bytes each took, and refuses either
  `not_granted` or `busy`, and one whose bytes run late `ask_malformed`. It answers a
  `seed_state` as at version 6, and records the line each ask ran, `install-state` or
  `seed` (section 8.16).
- at version 9, answer the twenty-two grants. It answers a `held_turn` with `started`
  and a configured `TurnReleased`, `TurnRefused` or refusal, `NotHeld` among them,
  recording the line it ran and the run and turn it carried, and refuses it
  `not_granted` or `busy`, and one whose `turn` is not a string `ask_malformed` (section
  8.17). It answers an `install_tables` with `started` and a configured
  `TablesInstalled` or refusal, recording the bytes it took, and refuses it
  `not_granted` or `busy`, and one whose bytes run late `ask_malformed` (section 8.18).
  It answers a `set_conversation` with `started` and a configured `ConversationKept`,
  `next_turn` or `next_load`, or refusal, recording the channel and the conversation it
  carried, and refuses it `not_granted` or `busy`, and one whose `conversation` holds a
  space `ask_malformed` (section 8.19).
- at version 10, answer the twenty-three grants. It answers an `install_loop` naming a
  loop and a cap with `started` and a configured `LoopInstalled` or refusal, recording
  the name, the cap and the bytes it took, and refuses one whose `name` is out of its
  grammar `ask_malformed`. It answers a `loop` naming a loop with a configured frame
  naming it, `none`, a refusal or a `fault`, and a `loops` with a configured list, a
  refusal or a `fault`, each read under `read-loop`'s grant. It answers a `remove_loop`
  with `started` and a configured `LoopRemoved`, `NoLoop` or refusal, recording the
  name it carried, refuses it `not_granted` or `busy`, and one whose `name` is out of
  its grammar `ask_malformed` (section 8.9).
- at version 11, answer the twenty-three grants, and a `trace_full` with the setting,
  the size and the ceiling it holds, recording each change, writing an `on_full` line
  into the feed for each change of the setting, and refusing a size out of range
  `buffer_refused` and one for a name it is told no agent has `agent_unknown` (section
  8.5.4). It forgets both as a restart does, answering `hold` and the ceiling under a
  new `instance`.
- at version 12, answer the twenty-three grants. It answers an `install_series` with
  `started`, a `fed` for each frame it takes, recording each frame's line and bytes, and
  a configured `StateInstalled` or refusal. It answers `PromptRefused` naming `bound`
  before it takes a frame, and closes. It answers `DescriptorsUnusable` with a
  configured `stderr`. It refuses the ask `not_granted`, `busy` or `buffer_short`,
  refuses a `trace_full` that changes `on_full` `busy` from the intake it scripted for a
  series to that run's `end`, refuses a frame out of its order, or one whose bytes run
  late, `ask_malformed` and closes, and where the test asks ends a series before its
  last frame with `fault` and a close. On a connection below version 12 it answers the
  ask `ask_unknown` (section 8.20).
- at version 13, answer the twenty-four grants. It answers a `replay` with `started`, a
  `fed` for each frame it takes, recording the ask, each frame's line and its bytes, and
  a configured `Replaying` or refusal as the final line. Where the test asks it answers
  after a frame that is not the last, as a root program that refuses early does, or
  ends the connection there. On a connection below version 13 it answers the ask
  `ask_unknown` (section 8.21).
- at version 14, answer the twenty-five grants. It answers a `keep_save_points` with
  `started` and a configured `SavePointsKept`, `SavePointNotHere` or refusal, recording
  the ask, and a `save_points` with a configured `keep` and `marks`. On a connection
  below version 14 it answers the ask `ask_unknown` (section 8.22).
- at version 15, answer the twenty-seven grants. It answers a `fork` as it answers a
  `replay`, with a configured `Forking` or refusal, and `side_feed_closed` where no side
  connection stands. It answers an `end_fork` with `started` and a configured
  `ForkEnded` or refusal. On a connection below version 15 it answers either ask
  `ask_unknown` (section 8.23).

It reaches no agent and no privileged program.

### 8.11 Gate-con's enrollment (version 3)

**Version 3 adds two control asks**, on the operator's rulings of 2026-11-25, "Pairing is
admincon only" and gate-con "is not started, enrolled or tested at pairing. It is created
at loop install, with its config.":
- `gate_request` has the root program make gate-con's key and answer its certificate
  request;
- `gate_adopt` hands the root program the console's answer, which it adopts into
  gate-con's config.

Nothing of versions 1 and 2 changes. On an older connection both are `ask_unknown`, and
a `gate_adopt` whose body names `length` is `ask_malformed` (section 8.2). Both go through
fixed root lines under sudo, `weaver-admin gate-request <agent>` and
`weaver-admin gate-adopt <agent>` (`weaver-admin-Spec` sections 2 and 4). The key and the
config are root's, grouped to gate-con's account, and the weaver-admin account holds
neither.

**The commands are gate-con's.** The root program runs `gate-con request` and `gate-con
adopt` (`weaver-connectors-PRD` section 2) and makes no key of its own (the planning
seat's decision of 2026-11-30). Where they stand on the box, and where the config and
the key go, are the appliance's, named by three keys of the agent's root
(`weaver-admin-Spec` section 9). This contract names no path.

**When the console asks them is the console's.** The planning seat's reading of
2026-11-30 is that the console asks both after its first `install_loop` lands, while the
row's gate plane reads not enrolled, and asks neither while it reads enrolled. An agent
is laid with no loop (the operator's ruling of 2026-12-08), so it has no gate-con until
the operator installs its first loop from the console. **That reading is open**, and
this contract binds the asks alone.

**Admin starts no unit.** Gate-con's units are laid by the stack's install: a `.path`
unit watching the config with `PathExists=` starts gate-con's service when the config
appears (the planning seat's decision of 2026-11-30, its activation named 2026-12-01, and
section 9). So the connectors still start under the operator's provisioning and never
under admin.

**`gate_request`**:

```json
{"gate_request":{"principal":{"kind":"server"}}}
```

- **It is a verb ask of section 8.4 by the verb `gate-request`, in everything:**
  - its grant read in the request on the fixed line, with `not_granted` and
    `grant_unread`;
  - machine A's one run at a time, so it is `busy` beside any run but a `show` or a
    `read-loop`;
  - `started`, then `ran` or `fault`;
  - the run going on past a close, listed in `standing` and kept as `ended`;
  - the principal kept in the service's own log.
- **`ran` carries the root program's object.** At exit 0 it is `GateRequest`, naming
  `request`: the PKCS #10 certificate request in PEM, as `gate-con request` printed it,
  within that command's own bound of 16 KiB. It measured 364 to 368 bytes as a line on
  2026-12-01. At exit 1 it is a refusal: any refusal a root line answers before it
  reaches gate-con (a name, an agent), and the request's own
  (`weaver-admin-Spec` section 4):
  - `GateEnrolled`, where gate-con's config already stands;
  - `GateRefused`, naming what failed;
  - `BoundaryUnverified`, for a folder out of shape;
  - `InvocationInFlight`, where another command holds the agent.
- **A request asked again before an adopt replaces the key and the request**, so the
  console signs the latest request it was answered, and an adopt against an earlier one
  is refused by gate-con as `key_mismatch`.

**`gate_adopt`**, then the bytes:

```json
{"gate_adopt":{"length":1480,"sha256":"<64 hex>","principal":{"kind":"server"}}}
```

- **The frame is section 8.9's, at its own bound.**
  - `length` is an integer from 1 to 65536: 64 KiB, the bound `gate-con adopt` reads its
    answer within.
  - `sha256` is the digest of the bytes, as there.
  - A line that frames nothing is refused `ask_malformed` and closes the connection.
- **The bytes are the console's answer exactly as sent**: the gate plane's answer, in the
  grammar `gate-con adopt` reads (`weaver-web-Spec` section 8.2 in
  `toddwbucy/WeaverWeb`, as `weaver-link-PRD` section 1 names it), carrying gate-con's
  certificate and the authority, and no admin-con certificate (the planning seat's
  decision of 2026-12-01).
  - Neither the service nor the root program judges its members.
  - The root program judges the frame, and that the bytes are UTF-8 holding no NUL and
    one JSON object, then hands them to `gate-con adopt` untouched.
  - So whichever way Weaver Web cuts the answer's grammar, this contract does not move.
- **The bytes arrive within 10 seconds of the ask line**, or the connection is refused
  `ask_malformed` and closed, and nothing starts.
- **The ask has arrived once its last byte has.** From then on it is a verb ask of
  section 8.4 by the verb `gate-adopt`, in everything, as `install_loop` is (section 8.9).
  Where it is refused, its bytes are dropped.
- **The service writes the frame to the root program's standard input**: one line,
  exactly `{"length":N,"sha256":"<hex>"}` with the ask's two values and no other member,
  then the bytes, then the end of input.
- **`ran` carries the root program's object.** At exit 0 it is `GateAdopted`, naming
  `agent` and `agent_id` as `gate-con adopt` answered them, and the `sha256` of the
  config laid. At exit 1 it is a refusal: any refusal a root line answers before it
  reaches gate-con, and the adopt's own (`weaver-admin-Spec` section 4):
  - `GateRefused`, naming what failed: the frame, the digest, the answer's encoding,
    gate-con's refusal of the answer with its reason (`key_mismatch`, `not_signed`, or a
    clock's reason, as `gate-con adopt` names it), the command's own failure, the config
    it wrote, or the config's laying before it is committed;
  - `GateEnrolled`, where gate-con's config already stands;
  - `GateNotRequested`, where no request stands to adopt against;
  - `BoundaryUnverified`;
  - `InvocationInFlight`.
- **What an adopt lays** (`weaver-admin-Spec` section 4) is the config `gate-con adopt`
  wrote, with the agent's gate socket appended as `gate_socket`, root's, of gate-con's
  group, mode 0640, laid atomically. It changes no group: gate-con's account holds the
  agent's gate group from the agent's creation, as the access rule names its uid from
  then. **The adopt is committed once the config's rename has landed**: from then on it
  answers `GateAdopted`, whatever fails after, since the config stands and every later
  ask would read the agent as enrolled. A failure after the rename (the folder's sync,
  the kept request's removal) is named in the `admin.log` line, never a refusal.
  `local_address` is not appended: gate-con dials by the machine's routes until a later
  ruling places it (the planning seat's decision of 2026-12-01).

**An enrollment changes no running agent and no state of section 4.1's table.** Gate-con
reaches the gate's door once its unit has started on its config.

**The record.** Each of the two appends one `admin.log` line, as every verb's outcome
does, and an adopt's line names the sha256 of the config laid. Neither writes a trace
event: the trace is the worker's alone to author.

**Not opened by version 3:**
- a removal, a rotation or a read of gate-con's key or config;
- a second enrollment of an enrolled agent;
- `local_address`.

### 8.12 The prompt, and a previous state (version 4)

**Version 4 adds four control asks**, on the operator's ruling of 2026-12-02 that every
administrative task goes through admin-con ("The only thing that... goes in and out of
GateCon is anything that's coming from the outside world"), with his answers of the same
day to the survey's choices:
- `install_prompt` puts the agent's system prompt into its state;
- `prompt` reads back the prompt the published manifest makes the next load seat;
- `save_points` lists the save points a load can restore;
- `restore_named` names the save point the next load restores.

Nothing of versions 1 to 3 changes but the one exception section 8.8 names for
`restore`. On an older connection all four are `ask_unknown`, and an `install_prompt`
whose body names `length` is `ask_malformed` (section 8.2). Each goes through a fixed
root line under sudo, with no caller-chosen argument: `weaver-admin seed <agent>`,
`weaver-admin read-prompt <agent>`, `weaver-admin list-save-points <agent>` and
`weaver-admin restore <agent>` (`weaver-admin-Spec` sections 2 and 4), since the
territory and its `save-points/` are root's. The root verb `seed` is renamed
`install-state` at version 8, and on a connection of version 8 or later
`install_prompt` runs that line (section 8.16).

**`install_prompt`**, then the bytes:

```json
{"install_prompt":{"length":1834,"sha256":"<64 hex>","principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
```

- **The frame** is section 8.9's, with `length` an integer from 1 to 32768 and the
  bytes the prompt's UTF-8 text, carried untouched. A frame of another shape is refused
  `ask_malformed` and closes the connection.
- **The prompt's bound counts its escaped length** (#743), the form the enter carries it
  in to the coordinator loop, so the enter carrying it fits one coordination envelope of
  64 KiB:
  - **The characters.** The text is UTF-8 and holds no control character, the Unicode
    category Cc (U+0000 to U+001F and U+007F to U+009F), but tab (U+0009), line feed
    (U+000A) and carriage return (U+000D).
  - **The escaped length** is the number of bytes in the text's JSON string form, the
    quotes excluded. A quote (U+0022), a backslash (U+005C), a tab, a line feed and a
    carriage return count two bytes each. Every other character counts its UTF-8
    bytes.
  - **The bound.** The escaped length is at most 32768. The raw bytes are then at most
    32768 too, which is the frame's `length` bound above.
  - **Three worked lengths:**
    - `You are a careful assistant.` is 28 bytes and 28 escaped.
    - `Say "yes" or "no".` with a line feed after it is 19 bytes and 24 escaped.
    - `caf`, then e with an acute accent (U+00E9), a tab, then `ok` is 8 bytes and 9
      escaped: the accented letter is its two UTF-8 bytes either way, and the tab
      counts two escaped.

  An agent that elects a tool is told of it by this text alone, so the prompt holds the
  `tool_text` that `validate` answers (section 3), its escaped length inside the bound.
  A connector checks both before it sends. The service judges neither. The root
  program refuses a control character `PromptRefused` naming `encoding`, and an escaped
  length past 32768 `PromptRefused` naming `frame`.
- **The bytes arrive within 10 seconds of the ask line**, or the connection is refused
  `ask_malformed` and closed, and nothing starts.
- **From its last byte it is a verb ask of section 8.4 by the verb `seed`**, in
  everything, as `install_loop` is by `install-loop`: its grant read on the fixed line,
  machine A's one run at a time (`busy`), `started`, then `ran` or `fault`, the run
  going on past a close, and the principal kept in the service's own log. Where it is
  refused, its bytes are dropped.
- **The service writes the frame to the root program's standard input**: one line,
  exactly `{"length":N,"sha256":"<hex>"}`, then the bytes, then the end of input. It
  judges neither the digest nor the text. The root program judges the count, the digest,
  the characters, the escaped bound and the enter's size, before it stands anything
  (`weaver-admin-Spec` section 4, steps 1 and 2).
- **The root program stands one run under the `Seeding` binding** (`weaver-admin-Spec`
  section 6, `weaver-coordinator-Spec` section 6.1). The run raises no gate, runs no loop and
  makes no generation, so it needs no device and no model resident. It seats nothing
  and enters the new prompt alone, on the operator's answer of 2026-12-02 ("a new
  prompt replaces the old"). The clean leave's save point holds it, and every later load
  seats it. **A seed replaces all of state**: whatever a loop wrote since the last seed
  is gone from the next load, and stays in the trace (section 8.14).
- **It is answered only while the agent is unloaded** (section 4.1's `install-state`
  column). Where the agent's run lock is held it refuses `AgentRunning`, and beside
  another command `InvocationInFlight`.
- **`ran` carries the root program's object.** At exit 0 it is `PromptSeeded`, naming
  `sha256`, `bytes` and the save point published. At exit 1 it is a refusal: a name, an
  agent, `PromptRefused` naming what in the input failed,
  `AgentRunning`, `InvocationInFlight`, or the run's own refusal as a load's would read.
  Where the run took its save point and did not publish it, the refusal says the prompt
  may still become the latest at the next load or install, which recovers that save
  point as any run's (`weaver-admin-Spec` section 4).

**`prompt`**:

```json
{"prompt":{"principal":{"kind":"server"}}}
```

- **It is a verb ask by the verb `read-prompt`, as `loop` is by `read-loop`**: its
  grant read in the request, started beside any run, never listed in `standing` or kept
  as `ended`, taking no lock and changing nothing.
- **It names what the published manifest makes the next load seat**: the prompt held
  by the manifest's latest save point (`weaver-admin-Spec` section 4). A save point
  waiting in the member's room may be recovered first, and the next load then seats
  its prompt instead, as the install that left it there said. The root
  program writes a header and the prompt's bytes, and the service sends the frame:

  ```json
  {"prompt":{"length":1834,"sha256":"<64 hex>","save_point":"<published name>"}}
  ```

  then the bytes, once they agree with the header, as for `loop`.
- **The bytes are the copy `install-state` keeps**, `prompts/<sha256>` in the territory,
  root's and read by the access group (`weaver-admin-Spec` section 4), found by the
  `prompt` member of the save point's manifest line.
- **Where that save point holds no prompt**, or no save point stands, the answer is
  `{"prompt":{"none":{}}}`. Where it holds one whose copy is not kept (a prompt entered
  before version 4), the answer names it without bytes,
  `{"prompt":{"unkept":{"sha256":"<64 hex>","save_point":"<published name>"}}}`. Where
  the save point's manifest line carries no `prompt` member, written before the member
  existed or holding more than one prompt message, its
  prompt is unknown to admin though its state may hold one the next load seats, and the
  answer is `{"prompt":{"unknown":{"save_point":"<published name>"}}}`. A refusal is `ran`, and any other end `fault`, as for `loop`.
- **The value is the one `seated` names.** The sha256 is over the same bytes as the
  frame `install_prompt` carried, the `install-state` verb's `admin.log` line, and the
  identity recall's `seated` at every later load (`weaver-trace-Spec` section 3, #619),
  so a connector compares one value across all four.

**`save_points`**:

```json
{"save_points":{"principal":{"kind":"server"}}}
```

- **It is a verb ask by the verb `list-save-points`**, as `show` is: started beside any
  run, never kept, taking no lock and changing nothing.
- **`ran` carries `SavePoints`**, the manifest's lines in ordinal order, newest last,
  each with `name`, `sha256`, `ordinal`, `taken` (UTC to the second), `how`
  (`published` or `named`), `prompt` (the sha256 of the prompt it holds, or `null`
  where it holds none or its line carries no `prompt` member; `prompt` tells them apart
  for the latest line alone), and
  `loadable`: `true` where its file stands under its name and digests to its line, as
  the load and `restore` judge it, else the reason it does not. The last line is the one
  the next load restores. The object stays within the root program's 64 KiB (section 3,
  and section 8.4's `fault` past it), the newest lines and the marked ones kept and
  `cut` set where older ones are left out.
- **`keep` is how many save points the agent keeps, and a line's `marks` are the owners
  that marked it**, `[]` where nobody did (section 8.22). An older root program leaves
  both out.

**`restore_named`**:

```json
{"restore_named":{"save_point":"<published name or sha256>","principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
```

- **It is a verb ask by the verb `restore`**, in everything: grant, machine A, `busy`,
  `started`, `ran` or `fault`.
- `save_point` is a published name or a 64-hex digest, at most 255 bytes. The service
  writes one line, exactly `{"save_point":"<value>"}`, to the root program's standard
  input, then the end of input.
- **The root program judges it as `restore` judges a save point today**
  (`weaver-admin-Spec` section 4): listed in the manifest, its file standing and
  digesting to its line, and makes it the latest under the next ordinal, marked as named
  at a restore. `ran` carries `RestoreNamed` or the refusal. It answers as `restore`
  does in each state (section 4.1): it names the save point for the next load while the
  agent is down, and refuses `AgentRunning` while a run holds it. The live restore stays
  A5's.
- **The declaration's `[restore]` retires** on the operator's answer of 2026-12-02 to
  the survey's sixth choice. A declaration that carries it refuses `UnknownField`
  naming `restore`, as the earlier identity keys do (`weaver-types-Spec`
  section 2).

**The grants.** Version 4's list is fifteen: the twelve of version 3, then `seed`,
`read-prompt` and `list-save-points`. `restore` stands among the twelve. An operator's
rule grants all three new lines. An observer's grants `read-prompt` and
`list-save-points`, and never `seed`.

**The record.** `seed` appends one `admin.log` line naming the prompt's sha256 and byte
count, a refusal of the judge after it included, and its `Seeding` run writes the prompt
on the trace as that run's turnless `message.system`. `restore` keeps its line. The two
reads write a read's line, as `show` does, and no trace event.

**Not opened by version 4:** a removal of a save point, a save point's bytes, a prompt
of any save point but the next load's, an edit of the declaration, a diagnostic load,
and a restore into a running agent.

### 8.13 The model's check at pairing (version 5)

**Version 5 adds one control ask**, on the operator's ruling of 2026-12-09, who chose
"admin-con checks at pairing as root, with a new ask, overriding the #456 rule for this
one check". Nothing of versions 1 to 4 changes, and on an older connection the ask is
`ask_unknown`. It goes through a fixed root line under sudo, with no caller-chosen
argument and no standard input: `weaver-admin check-model <agent>` (`weaver-admin-Spec`
sections 2 and 4).

**`check_model`**:

```json
{"check_model":{"principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
```

- **It is a verb ask by the verb `check-model`**, in everything, as `restore_named` is
  by `restore`: its grant read in the request, machine A's one run at a time (`busy`),
  `started`, then `ran` or `fault`, the run going on past a close, and the principal
  kept in the service's own log.
- **The root program reads the agent's declaration and confirms the serving decode
  binding's base as root**: its precision against `file-type` at the header, then its
  bytes against `sha256`, file by file (`weaver-admin-Spec` section 4, the model's check
  at pairing). It is answered only while the agent is down, as `install-state` is
  (section 4.1), so a running agent is unloaded before a check. It takes the parse
  alone, not the inventory. It loads nothing, starts no process and writes nothing but
  its `admin.log` line.
- **`ran` carries the root program's object.** At exit 0 it is `ModelChecked`, naming
  the `file-type` confirmed, the count of files whose digests matched and the artifact,
  no digest among them, so it stays inside the 64 KiB bound whatever the count. At exit
  1 it is a refusal: `NoSuchAgent`, `ConfigInvalid` where the declaration does not parse
  or lacks a member, or naming `binding-kind` where it is diagnostic, `ModelUnread`
  naming a file that could not be read as root, or a directory whose containers are
  ambiguous, and why, `ModelMismatch` naming the check (`file-type` or `base-sha256`),
  the declared value, the value found and the path, `ChatFormUntested` naming the kind
  of model and its chat form, `AgentRunning` or `InvocationInFlight`
  (`weaver-types-Spec` section 4).
- **`ModelUnread`'s `reason` is one word of a closed list**, so a console can draw each:
  `off-mount` (the artifact path is relative, holds `.` or `..`, or lies off both models
  roots), `custody` (a directory above the root is not root's or is writable by its
  group or others, a file has a second hard link, or a file or directory of the
  artifact is one the agent's account owns or can write, or carries an access ACL),
  `unresolved` (a path does not resolve, a file is named with a trailing slash, or a
  split lacks a shard), `not-regular` (a file is not a regular file),
  `off-root` (a path leads off the root: an escape, a crossed mount, or an absolute or
  magic link), `loop` (a link loops, or a directory of the walk is one already open on
  its path), `unreadable` (a file resolved and could not be opened or read), `changed`
  (an entry was added, removed or renamed in a directory of the walk between its two
  listings, or a file ended before the size `fstat` gave at its open or held a byte
  past it), `replaced` (a path no longer names the object the check opened),
  `header-bound` (a header runs past 100,000,000 bytes), `header-unparsed` (a header does
  not parse, a split's later shard is of the other format, or a safetensors
  `dtype` is not 1 to 16 bytes of capitals, digits and `_`, or one shard names more than
  16 distinct `dtype`s) and `ambiguous` (a directory's top level holds no container, or several
  that are not one split). A word outside the list is never sent.
- **`ModelMismatch`'s `found`** is a GGUF's `general.file_type` as decimal text, or
  `absent` where it carries none, a safetensors artifact's distinct `dtype`s sorted and
  comma-joined, or `absent` where its headers name no tensor, and at a digest of the wrong shape, `declared` and `found` are the count
  of digests and the count of files, in decimal.
- **`ChatFormUntested`** says that the file is the one declared and that this agent was
  not tested with its chat form, the way in which the model's conversations are written.
  `{"kind":"chat_form_untested","architecture":"granite","form":"<64 hex>"}`: the kind
  as the file spells it, and the SHA-256 of the form, or `absent` or `conflict` in its
  place. `load` answers the same refusal. No setting admits such a model: a form is
  added to the agent's own list after it was compared.
- **Its length is one full read of the base.** A 30B model at 16 bits is about 58.6 GB,
  read whole for its SHA-256. The service bounds no run's length (section 8.7), so a
  connector's own bound on this ask allows that read.
- **The console asks it at the pairing's confirm**, once the model's pull has landed
  beneath the agent's models root (its root's `models-root`, by default the model mount
  `/mnt/weaver/models`, which a configured root replaces) and the agent's declaration
  names it, and before the agent's first load, and **changes nothing along any path the
  check resolves from the end of its pull until that load**: no file, no directory entry
  and no link on the way, every shard of a split and every link's target included, by
  writing, renaming, linking or removing, since the check confirms the artifact only as
  its reads found it. **The pairing goes on only on `ModelChecked` at exit 0.** Every
  other answer, a `ModelMismatch`, a `ModelUnread`, a `ChatFormUntested`, any other
  refusal or a `fault`, leaves the model unconfirmed and refuses the pairing, and the
  console may ask again once the cause is fixed. The pairing itself and the order of its
  steps stay the console's and are not carried (section 8.10).

**The limit the ruling keeps.** The root program reads the base as root, so a check
passed here does not prove that the agent's own account can read the file. That is the
gap the #456 ruling of 2026-09-05 named (`weaver-admin-PRD` section 4.3), and it is this
check's known limit. No second check closes it. The check confirms each file's bytes as
its one read found them, and the answer is about the objects each path named at its
final resolution. It and the load trust one boundary, stated once in `weaver-admin-Spec`
section 4 (the model's check at pairing): no writer but the console changes the model's
files from the end of the pull to the first load and through each load, and neither
detects an in-place change by another writer. After the first load nothing in this act
binds any writer, the console included. The custody rule still narrows who can write,
and each load's BLAKE3 weights hash names only what that load hashed. The console's half
is its duty above. The BLAKE3 weights hash a load records identifies the bytes the SPU
read when it hashed, and does not by itself show that a change happened. The read stays
beneath one models root, the agent's root's `models-root`, by default the model mount
`/mnt/weaver/models`, or the stack's `<prefix>/models`, the deeper where both hold it: an
artifact off both refuses `ModelUnread` with the reason `off-mount`, and every file opens beneath a descriptor held on the root, so no link and
no account that writes beneath it leads the read off it, with its header read bounded
(`weaver-admin-Spec` section 4), so the ruling widens no other root read.

**The grants.** Version 5's list is sixteen: the fifteen of version 4, then
`check-model`. An operator's rule grants it, and an observer's does not.

**The record.** `check-model` appends one `admin.log` line naming the outcome, and at a
mismatch the check, and writes no trace event.

**Not opened by version 5:** a check of the classify or diagnostic binding, a check at
load, a check of an adapter, which stays the SPU's at admission, and any other root read
of an agent's files.

### 8.14 The agent's state, seeded (version 6)

**Version 6 adds one control ask**, on the operator's ruling of 2026-12-10 that an agent's
path is pairing, then Prepare state, then the loop, and his pick on the hub of the same
day, "fill the store as it is now, with seed widened to carry named entries", whose
design reads "Admin's seed writes each entry as a write event in its one run and
publishes the save point" (hub choice c-mxhwirb2-2). Nothing of versions 1 to 5 changes,
`install_prompt` among them, and on an older connection the ask is `ask_unknown`. It goes
through the same fixed root line as `install_prompt`, `weaver-admin seed <agent>`, with no
caller-chosen argument (`weaver-admin-Spec` sections 2 and 4). At version 8 it is the
alias of `install_state`, and its removal moves to a later version, not yet named
(section 8.16).

**`seed_state`**, then the bytes:

```json
{"seed_state":{"length":162,"sha256":"<64 hex>","principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
```

- **The frame** is section 8.9's, with `length` an integer from 1 to 262144 and the bytes
  one JSON object with two members, `prompt` then `entries`, carried untouched:

  ```json
  {"prompt":"You are a careful assistant.","entries":[{"key":"approved-verbs","value":{"verbs":["add","check"]}},{"key":"rules","value":"Answer in one sentence."}]}
  ```

  A frame of another shape, the ask line's, is refused `ask_malformed` and closes the
  connection. The service judges the frame alone and carries the bytes untouched: an
  object of another shape, its members out of order among them, reaches the root
  program, which refuses it `PromptRefused` naming `frame` (`weaver-admin-Spec` section
  4).
- **The prompt** is a non-empty string judged as `install_prompt`'s text is (section
  8.12): no control character but tab, line feed and carriage return, and at most 32768
  bytes escaped. A seed always carries one, since a seed replaces all of state.
- **The entries** are at most 32, each an object of exactly `key` then `value`: `key` a
  string of 1 to 255 bytes, no key named twice, and `value` a JSON value under the loop's
  write grammar (`weaver-coordinator-loop-contract` section 2.2: objects, arrays, strings,
  integers, `true`, `false` and `null`, `null` only inside an object or an array, no
  fraction or exponent, nesting at most 64 deep), at most 61440 bytes in its compact
  spelling. An entry with no `value`, or `null` as its value, is refused: a key with no
  value is not a write. Zero entries is a seed of the prompt alone. The entries' order is
  the order the run writes them in. A connector checks all of this before it sends. The
  service judges none of it. The root program refuses the prompt as for
  `install_prompt`, and an entry out of these rules `PromptRefused` naming `entries`.
- **The bytes arrive within 10 seconds of the ask line**, or the connection is refused
  `ask_malformed` and closed, and nothing starts.
- **From its last byte it is a verb ask of section 8.4 by the verb `seed`**, in
  everything, as `install_prompt` is: its grant read on the fixed line, machine A's one run
  at a time (`busy`), `started`, then `ran` or `fault`, the run going on past a close,
  and the principal kept in the service's own log. Where it is refused, its bytes are
  dropped.
- **The service writes the frame to the root program's standard input**: one line,
  exactly `{"length":N,"sha256":"<hex>","form":"state"}`, then the bytes, then the end of
  input. It judges neither the digest nor the object.
- **The root program stands one run under the `Seeding` binding**, as for
  `install_prompt`, and in it writes each entry as a `state.write` event after the
  prompt, reading each back before the next (`weaver-admin-Spec` section 4,
  `weaver-coordinator-Spec` section 6.1). The clean leave's save point holds the prompt and
  every entry. **A seed replaces all of state**: the run restores no save point, so the
  next load holds this seed's prompt and entries alone, and whatever a loop wrote since
  the last seed is gone from the next load, though it stays in the trace. A loop's `read`
  of a seeded key answers the seeded value until a write of its own under that key is
  newer, where the key names no table of the agent's laid schema (section 8.16). An
  entry is removed by seeding without it.
- **It is answered only while the agent is unloaded** (section 4.1's `install-state`
  column), and refuses `AgentRunning` and `InvocationInFlight` as `install_prompt` does.
- **`ran` carries the root program's object.** At exit 0 it is `StateSeeded`:

  ```json
  {"kind":"state_seeded","sha256":"<prompt hex>","bytes":28,"save_point":"<published name>","entries":[{"key":"approved-verbs","sha256":"<64 hex>","bytes":25},{"key":"rules","sha256":"<64 hex>","bytes":25}]}
  ```

  `sha256` and `bytes` are the prompt's, as `PromptSeeded` names them, and each entry
  names its `key`, the sha256 of its value's compact spelling and that spelling's byte
  count, in write order. No value crosses. At exit 1 it is a refusal, as
  `install_prompt`'s are, `PromptRefused` naming `entries` among them, or the run's own
  refusal where an entry did not read back, the seeding run publishing no save point.

**The grants.** Version 6's list is version 5's sixteen. `seed_state` reads the grant of
`seed`, which an operator's rule grants and an observer's never does.

**The record.** `seed` appends one `admin.log` line naming the prompt's sha256 and byte
count and the entries' count and digest. Its `Seeding` run writes the prompt as its
turnless `message.system` and each entry as a turnless `state.write`, value whole, which
is how the record marks them as the seed's (`weaver-trace-Spec` section 3). The published
manifest line names the entries' count and digest (`weaver-admin-Spec` section 4).

**Not opened by version 6:** a seed that keeps what state held, the removal of one entry
alone, a read-back of the entries, the entries' digest in `save_points`, a schema for
the entries, and a seed of a running agent.

### 8.15 The run's time (version 7)

**Version 7 adds two members to the final lines and nothing else**, on the operator's
word of 2026-12-11 that every admin act on an agent writes a timed record to that agent's
trace, so an operator sees how long each act took. Nothing of versions 1 to 6 changes:
no ask, no grant and no root line is added, and the grants are version 6's sixteen.
**On a connection of version 7 or later, `ran` and `fault` carry `started_ms` and
`elapsed_ms`** after `verb`:

```json
{"ran":{"run":"0123456789abcdef","verb":"load","started_ms":1795651200000,"elapsed_ms":1840,"exit_code":0,"answer":{...},"stderr":"","stderr_cut":false}}
```

- **`started_ms`** is the moment `started` names, the same value `standing` lists for
  the run (section 8.4), in milliseconds since the Unix epoch by the machine's clock.
- **`elapsed_ms`** is the time from that moment to the moment the service read the
  run's end, measured on the service's own monotonic clock and never the difference of
  two wall readings, in whole milliseconds rounded down, an integer from 0. **It is
  sudo's duration as the service saw it**, sudo's own time included, and never the
  operator's whole wait: the grant's read comes before sudo starts (section 8.4), and
  its time is in neither member. **The root program's own time is the act's record**
  for every admitted act but the four reads, `show`, `read-loop`, `read-prompt` and
  `list-save-points`: its start and end on both clocks, carried on the agent's trace at a
  later load where its record was queued, and on its `admin.log` line at once. The four
  reads write their `admin.log` line, timed as every act's is, and no trace record
  (`weaver-trace-Spec` section 3, `weaver-admin-Spec` section 8).
  The service reads neither.
- **`ended` keeps the line as it was rendered at version 7**, and a `run` answer renders
  it at the asking connection's version: on a connection of version 6 or below the two
  members are left out, so a connector of an older version meets no member it does not
  know, whatever its reader does with one. A `fault` of a run that never started does not
  arise, since that run is answered `not_started` (section 8.4).
- **A `refused` line carries neither**: no root program ran.
- **The act's `admin.log` line gains `act`, `started_ms` and `elapsed_ms`**, the root
  program's own start and duration (`weaver-admin-Spec` section 8). A log connection
  carries them inside `line` untouched at every version, as it carries every member of
  a line (section 8.6), so a connector reading the log meets them whatever version it
  opened.

**The transcript gains these lines** (section 8.10): the version 7 control opening and
its `open`, a `grants` answer at version 7, a granted
`load` answered `started` then a `ran` carrying both members, a run whose root program
ends without an object answered `fault` carrying both, and a `run` asked on a version 7
connection whose `ended` carries them, beside a `run` asked on a version 6 connection
after the same run whose `ended` carries neither. The opening refused `version_unknown`
moves from version 7 to version 8. The fake service's clock fixes both members: the
transcript's `started_ms` is its fixed clock and `elapsed_ms` a fixed value of the
fake's configuration.

**Not opened by version 7:** the root program's own timings in an answer, a run's time
in `standing` beyond `started_ms`, and a join between the service's run and the act's
record on the trace (`weaver-admin-Spec` section 11).

### 8.16 The schema, laid, and Install state (version 8)

**Version 8 adds two control asks**, on the operator's rulings of 2026-12-11. The agent
owns its schema, which Weaver Web creates and keeps as a numbered version and nothing on
the agent's side changes. A changed schema is a new agent, and the tee's filter is part
of the schema. Install state is `seed` renamed, and sends each table as one entry or,
on the operator's ruling of 2026-12-14, as parts that land together in its one run.
**What an older connection meets changes, though no ask of versions 1 to 7 changes its
shape.** On a connection of any version that carries them, the verbs `validate`, `load`
and `restore` and the asks `install_prompt` and `seed_state` refuse `ConfigInvalid`
naming `state-schema` for a serving agent with no laid schema (`weaver-admin-Spec`
section 4), a `validate` or `load` of an agent with no loop installed refusing naming
`loop` first. On a connection below version 8 both new asks are
`ask_unknown`, so a connector there cannot lay a schema. The remedy is the operator's:
`weaver-admin lay-schema <agent>` from a root shell, or `deploy/create-agent.sh` laying
one at the agent's creation (`weaver-admin-Spec` section 4, the schema, laid). Each new
ask goes through a fixed root line under sudo, with no caller-chosen argument:
`weaver-admin lay-schema <agent>` and `weaver-admin install-state <agent>`
(`weaver-admin-Spec` sections 2 and 4), since the territory and the agent's state are
root's.

**`install-state` is `seed` renamed.** On a connection of version 8 or later, `install_prompt`
reads the grant of `install-state` and runs its line, and is otherwise as section 8.12
states. **`seed_state` stays an alias of `install_state` at versions 8 to 12**: the
same frame, judgments and answers, run on `weaver-admin seed <agent>`, the root
program's alias of `install-state`, and reading the grant of `seed`, and so at version
10, which names the loop alone (section 8.9), at version 11, which adds the trace
feed alone (section 8.5), and at version 12, which adds the install in a series alone
(section 8.20). `seed_state`'s removal moves to a later version, not yet
named. That version drops `seed_state`, the grant of `seed` and the root program's word
`seed`, and states how it answers an older connection's `install_prompt` and
`seed_state`, which run the `seed` line as written. The binding `Seeding` and the
answers `PromptSeeded` and `StateSeeded` keep their names at versions 8 to 12.

**`lay_schema`**, then the bytes:

```json
{"lay_schema":{"length":4210,"sha256":"<64 hex>","version":3,"origin":"sv-0123456789abcdef","principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
```

- **The frame** is section 8.9's, with `length` an integer from 1 to 65536 and the bytes
  the schema file as Weaver Web wrote it, carried untouched, and two members beside
  `length` and `sha256`: `version`, Weaver Web's number for the file, an integer from 1
  to 2^63 - 1, and `origin`, the producer's opaque string, 1 to 255 bytes, each a
  printable ASCII byte (0x20 to 0x7E), the rules of `[state-schema]`'s two members
  (`weaver-types-Spec` section 2.1). A frame of another shape, or with either member
  outside its rule, is refused `ask_malformed` and closes the connection.
- **Weaver Web writes no agent file**: it hands over the bytes and names their sha256,
  version and origin, and the agent's declaration's `[state-schema]` is written from
  them on the agent's side, by the root program alone. **The sha256 is of the bytes as
  laid**, with no canonical form to reproduce. Weaver Web writes the bytes and digests
  them itself, and a connector checks the file against the schema grammar and its
  bounds before it sends. The service judges neither the digest nor the bytes.
- **The bytes arrive within 10 seconds of the ask line**, or the connection is refused
  `ask_malformed` and closed, and nothing starts.
- **From its last byte it is a verb ask of section 8.4 by the verb `lay-schema`**, in
  everything, as `install_loop` is by `install-loop`: its grant read on the fixed line,
  machine A's one run at a time (`busy`), `started`, then `ran` or `fault`, the run
  going on past a close, and the principal kept in the service's own log. Where it is
  refused, its bytes are dropped.
- **The service writes the frame to the root program's standard input**: one line,
  exactly `{"length":N,"sha256":"<hex>","form":"schema","version":V,"origin":"<string>"}`,
  the ask's `length`, `sha256`, `version` and `origin` as the ask named them, then the
  bytes, then the end of input. **On a connection of version 9 the line ends
  `,"routes":"required"}`** after `origin`, and nothing else differs, on the planning
  seat's answer of 2026-12-17. Under it the root program refuses a schema that declares
  no `routes`, `SchemaRefused` naming `routes`, the refusal being version 9's on the
  operator's ruling of 2026-12-17. A line without it lays as version 8 does, so a
  connection of version 8 and a root shell's `lay-schema` lay as they did, template 1
  included. The member spelled any other way, or out of its place, is out of form.
- **The root program writes the laid file and the declaration's key, or refuses**
  (`weaver-admin-Spec` section 4, the schema, laid). It judges the frame, the bytes'
  digest against the frame's `sha256` and the bytes against the schema grammar. Where
  nothing is laid and the declaration names no schema, it writes `schema.toml` in the
  agent's territory, root's and read by the access group, then writes `[state-schema]`
  with the frame's `sha256`, `version` and `origin` into the declaration. Where the laid
  bytes and the declaration's three members equal the frame's, it writes nothing and
  answers as laid again. Where the file stands with these bytes and the declaration
  names no schema, a lay that stopped between its two writes, it writes the key. Any
  other case refuses and writes nothing, since a changed schema is a new agent and no
  ask replaces a schema laid. **So the key and the laid bytes cannot disagree: admin
  writes both, or refuses.** One refusal follows a write: where the declaration is
  edited while the lay holds its locks, after the file is laid and before the key is
  written, the lay refuses `BoundaryUnverified`, the file laid and the declaration as
  the edit left it, and **the same lay asked again completes it**, writing the key.
- **The lay judges the file under the grammar and proves no named query**
  (`weaver-types-Spec` section 2.1). The root program links no engine, so a query is
  proved only by the state member at its open (`weaver-state-Spec` section 3). It reads
  one thing more of a query, its text: a named query that reads a table some named
  append, some prepared write or some `[[rule]]` names, in a `FROM` list or after a
  `JOIN`, and whose
  select lists hold no `origin`, `*` or `t.*`, refuses `SchemaRefused` naming `grammar`
  with `field` `query.<n>`, the query's place (`state-management-spec-15` VB-APPEND,
  `weaver-admin-Spec` section 4). **A named query that
  reads a table whose `access` is `hidden` refuses the same way** (`weaver-types-Spec`
  section 2.1). The reading leans to refusal, and the member's proof at open stays the
  final judge: a query the reading admits and the proof refuses lays, then refuses the
  first load, and the admin Spec names the forms only the proof
  catches. A laid
  file whose query does not prove refuses the first serving `load` or `install_state`
  that stands the member, the member answering `restored` with
  `query-refused: <name>`, and a laid schema is never replaced. The remedy is a new
  agent laid with a corrected file, on the operator's ruling of 2026-12-11 that a
  changed schema is a new agent. **Proving each query before the file is handed over is
  the producer's**, Weaver Web's.
- **It is answered only while the agent is unloaded** (section 4.1). Where the agent's
  run lock is held it refuses `AgentRunning`, and beside another command
  `InvocationInFlight`. It stands no run and publishes nothing.
- **`ran` carries the root program's object.** At exit 0 it is `SchemaLaid`:

  ```json
  {"kind":"schema_laid","sha256":"<64 hex>","bytes":4210,"version":3,"origin":"sv-0123456789abcdef","again":false}
  ```

  `version` and `origin` are the frame's, which the declaration's `[state-schema]` now
  names, and `again` is true where the file and the key both stood already and nothing
  was written. At exit 1 it is a refusal: a name, an agent,
  `ConfigInvalid` where the declaration does not parse, as the parse names it, or
  naming `state-schema` where its binding stands no declared table, `SchemaRefused`
  naming `frame`, `digest` or `encoding` for the input, the member the schema grammar
  names for bytes it refuses, `query.<n>` beside `grammar` for a query that hides the
  `origin` of a table taking appends or rules, `routes` where the frame asks for
  `routes` and the schema declares none, or `laid` where another schema is laid or
  named, `BoundaryUnverified` where a laid file does not judge or the declaration
  changed under the lay (above, which the same lay asked again completes),
  `AgentRunning` or `InvocationInFlight`.

**`install_state`**, then the bytes:

```json
{"install_state":{"length":214,"sha256":"<64 hex>","principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
```

- **It is section 8.14's `seed_state` in everything but three.** The frame is the same,
  1 to 262144 bytes of one JSON object, `prompt` then `entries`, carried untouched. So
  are the prompt's and the entries' judgments, the bytes' 10 seconds, the root program's
  standard input, exactly `{"length":N,"sha256":"<hex>","form":"state"}`, the `Seeding`
  run, in which an install replaces all of state, and `StateSeeded` or a refusal in
  `ran`. It differs in the line it runs, `weaver-admin install-state <agent>`, the grant
  it reads, `install-state`'s, and the rows below.
- **An entry whose key names a table of the laid schema carries that table's rows**: its
  `value` is a JSON array of objects, one per row, each holding only the table's
  columns, each at most once, with every `required` column and the key column present
  and not `null`. A value present is of its column's type: an `integer` column's an
  integer from -2^63 to 2^63 - 1, the engine's range, narrower than the write
  grammar's, a `boolean` column's `true` or `false`, a `text` column's a string, and a
  `json` column's any value of the write grammar. A column that is not required may be
  absent or `null`. No two rows hold the same key value, and the
  entry's compact spelling is at most 61440 bytes, as every entry's is. An empty array
  installs the table with no row.
- **A table too large for one entry crosses as parts**, on the operator's ruling of
  2026-12-14. Its first part is the entry keyed by the table's name, and each further
  part an entry keyed by that name, a `.` and its number, `2` and up, in decimal with no
  leading zero: `notes`, then `notes.2`, then `notes.3`. Part N stands only where part
  N - 1 stands earlier in `entries`, other entries between them or not. Each part is the
  table's rows by the rule above, at most 61440 bytes, and no key value stands in two
  parts. A key that is a declared table's name, a `.` and digits is a part and is judged
  as one, so `notes.1`, `notes.02` and a `notes.3` with no `notes.2` before it refuse.
  A key of that shape whose name is no declared table's, or that holds anything after
  the `.` but digits, is no part and lands as section 8.14 states. The frame's 262144
  bytes and its 32 entries bound a table's parts, about four parts of 61440 bytes, and
  they are shared: the prompt and every table's parts count against the same 262144
  bytes and the same 32 entries. A table that needs more crosses in a series of such
  frames, at version 12 (section 8.20). A part holding one row spells it inside `[` and
  `]`,
  so a row whose compact spelling is over 61438 bytes can never cross. A producer that
  splits a table refuses such a row, or a table its frame cannot hold, and never
  truncates a row or leaves rows out. **A split table's first part states its
  count**, on the operator's pick of 2026-12-15: its value is an object of exactly
  two members, `parts`, the number of parts the table crosses as, an integer of 2 or
  more, and `rows`, the part's rows by the rule above, as
  `{"parts":3,"rows":[{"key":"a","value":1}]}`, and the object's compact spelling is
  at most 61440 bytes. A later part is its rows alone and states no count, and a table
  in one entry is its rows alone, an array, as it was, and states no count. So a row
  over 61438 bytes still never crosses, and one that fits stands in a later part where
  the first part's count leaves it no room. The root program judges the parts
  together, and refuses a part out of these rules `PromptRefused` naming `entries`
  before any lock. It refuses so where a part is missing, fewer parts standing than
  the first part states, where a part is extra, numbered above that count, where the
  count disagrees, a count below 2, a later part where the first part states none, or
  a later part that states one, and where a later part stands with no first part
  before it. No released agent sends parts, so this stays version 8. The member lands each part's rows in
  the table after the parts before it, and the run stands whole or not at all: a part
  the table refuses refuses the install, which publishes no save point, so state is as
  it was.
- **A row is not found by a loop's `read`**, which
  answers from `event` and `field` by the write's key, so a `read` of the table's name,
  or of a part's key, answers that entry's value as written, its rows whole, and a loop
  finds one row by the
  named query ask (`weaver-coordinator-loop-contract` section 2.2, row 10). So under the one
  entries table of template 1, a table `entries` keyed by `key` with a required `json`
  column `value`, an existing agent recreated under it has its entries installed as
  keyed entries, keys that name no table, which `read` finds, and section 8.14's frame
  carries them. An existing entry whose key is a declared
  table's name, `entries` under template 1, is judged as that table's rows, and one
  whose key is that name, a `.` and digits, `entries.2` for one, is judged as a part of
  them, by the rules above. The root program refuses either `PromptRefused` naming
  `entries`, before any lock, where it is not, so `entries.2` refuses where no `entries`
  stands before it.
  So an agent holding such an entry is not carried under template 1, since a loop that
  reads that key by `read` would lose it. Moving such an agent (another key for the
  entry, another template, or a loop changed to find the rows by a named query) is the
  operator's and Weaver Web's, and admin converts nothing. Where they move the entries
  into that table's rows, found by the template's named query, this is the frame:

  ```json
  {"prompt":"You are a careful assistant.","entries":[{"key":"entries","value":[{"key":"approved-verbs","value":{"verbs":["add","check"]}},{"key":"rules","value":"Answer in one sentence."}]}]}
  ```

  A connector checks the rows before it sends, and the service judges none of them. The
  root program judges them against the laid schema before any lock and refuses an entry
  out of these rules `PromptRefused` naming `entries`, whichever word runs it, so a
  `seed_state` meets the same rule. **An entry whose key names a table some `[[rule]]`
  of the laid schema names, or a part of one, is out of these rules**, an empty array
  included, since only the rules write a rule's table (`state-management-spec-16`
  TF-ROW). An entry whose key names no table lands as section
  8.14 states.
- **The rows are then checked, before any lock**, on the planning seat's answer of
  2026-12-17 (`weaver-admin-Spec` section 4). A row of a table some named append names
  holds `origin` `operator`, which the producer writes and admin never writes in, and
  one holding an `origin` empty or of any other value refuses. Then the nine tables'
  rows the install carries pass the checks of `state-management-spec-15` sections 1
  (VB-ROUTE), 2, 3, 4 and 7 and the `tools` digests, and the rows of `queries` pass
  VB-QUERIES's, each table's rows across its parts in order. Either refuses
  `TablesRefused`, flat, naming `check`, the table, the row's place among that table's
  rows counted from 0 across its parts, where the check is of a row, the check and, for
  a check of one column, the column:

  ```json
  {"kind":"tables_refused","cause":"check","table":"routes","row":2,"check":"spelling","column":"caller_kind"}
  ```

  The checks are `spelling`, `duplicate_key`, `approval`, `route_own_principal`,
  `route_loop_not_laid`, `routes_empty`, `group_routes`, `scheme_digests`, `noun_kinds`,
  `name_kind`, `pair_word`, `saves_without_state_append`, `action_fits`,
  `action_resolves`, `script_side_effects`, `internal_reach`, `file_receiver`,
  `save_key_is_table`, `chains_to`, `cycle`, `conditions`, `condition_names_no_row`,
  `supervisory_append`, `gate_input_unsupervised`, `tool_reach`,
  `tool_translates_internal`, `tool_digest`, `setting_name`, `setting_value`,
  `query_name_taken`, `queries_bound` and `origin`, the floor's (`weaver-types-Spec`
  section 2.1). `spelling`, `approval` and `pair_word` name their column, and `origin`
  names `origin`. All but `origin` run only where an install carries one of the nine or
  `queries`. **These checks run at every connection version**, on the planning seat's
  answer of 2026-12-17: any connection whose `install_state` or `seed_state` carries
  rows of the nine, of `queries` or of an append-named table can be answered
  `tables_refused`, a connection of version 8 or below included. Gating them on a
  version would let a lower connection lay rows unchecked, a route naming the agent's
  own principal among them.
- **The rows cross the trace**: the `Seeding` run writes the entry as the turnless
  `state.write` it writes for any entry, and the member lands its rows in that table in
  the same transaction (`weaver-admin-Spec` section 4).
- **The schema is laid first.** An agent whose declaration names no schema, or whose
  declared schema is not laid, refuses `ConfigInvalid` naming `state-schema`, as its
  `validate` and its load do, so a connector asks `lay_schema` before `install_state`.
  A new agent's declaration names none until its schema is laid, so its `validate`
  refuses until then, naming `loop` while no loop is installed either, the loop being
  judged first (`weaver-admin-Spec` section 4).

**The grants.** Version 8's list is eighteen: version 7's sixteen (section 8.3), then
`lay-schema` and `install-state`, `seed` staying among the sixteen as `install-state`'s
alias. An operator's rule grants both new lines, and an observer's neither.
`install_state`, and `install_prompt` on a connection of version 8 or later, read the grant of
`install-state`, `seed_state` reads the grant of `seed`, and `lay_schema` reads the
grant of `lay-schema`.

**The record.** `lay-schema` appends one `admin.log` line naming the sha256, the byte
count, the frame's `version` and `origin`, and which of the file and the key it wrote,
and its act record reaches the agent's trace at a later load (`weaver-admin-Spec`
section 8). `install-state` appends the line `seed` appends (section 8.14), and its
`Seeding` run writes the prompt and every entry, a table's rows included, on the trace.

**The transcript gains these lines** (section 8.10) in the code act that builds version
8: the version 8 control opening and its `open`, a `grants` answer at version 8, a
granted `lay_schema` answered `started` then a `ran` carrying `SchemaLaid`, a second
carrying it with `again` true, a third carrying `SchemaRefused` naming `laid`, and a
granted `install_state` answered `started` then a `ran` carrying `StateSeeded`. The
opening refused `version_unknown` moves from version 8 to version 9.

**Not opened by version 8:** a replace of a laid schema or a migration in place, which a
changed schema never takes, a new agent being made instead, a read of the laid file
back, a state file copied to another agent, a loop's write into a declared table, the
tee's landings per table, a named query asked by the loop, and an install of a running
agent.

### 8.17 A held turn, released or refused (version 9)

**Version 9 adds `held_turn`**, one of its three control asks, on the operator's ruling
of 2026-12-16 at 02:54 UTC: a person releases or refuses a held turn by buttons in
Weaver Web. The agent's risky-words tripwire holds a turn whose STE comes out much
milder than the English it came from, or a loop's `hold` holds every turn of its source,
wherever the source's loop asks them (`state-management-spec-15` VB-TRIPWIRE and
VB-LOOP). The hold waits for a person's answer, and when the agent's `hold_ms` setting
passes with no answer the turn is refused. No ask of versions 1 to 8 changes shape, and
`seed_state` stays `install_state`'s alias at versions 9 to 12, its removal moving to a
later version, not yet named (section 8.16). On a connection below version 9,
`held_turn` is `ask_unknown`. The ask goes through two fixed root lines under sudo, with
no caller-chosen argument:
`weaver-admin release-turn <agent>` and `weaver-admin refuse-turn <agent>`
(`weaver-admin-Spec` sections 2 and 4). The held turn's identity travels on standard
input.

**Who may answer.**

- **The machine's grant decides.** Each answer is its own root line, and its grant is
  read in the request (section 8.4), so the operator's sudo rule may grant release and
  refusal apart. The service admits only admin-con (section 8.1). At a root shell the
  operator runs the root program directly.
- **Which person in Weaver Web may press the buttons is Weaver Web's to decide.**
- **The principal is a claim for the record, as on every ask** (section 8.4). The
  ruling has a person answer, and Weaver Web sends the person's principal, but the
  service judges only its shape and decides nothing on it. The service's own log keeps
  it, and it never crosses to the root program: which person answered is Weaver Web's
  record and never the agent's (section 2).

**`held_turn`**:

```json
{"held_turn":{"answer":"release","run":"<run>","turn":"<turn>","principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
```

- `answer` is `release` or `refuse`, and the ask runs the line of that name.
- `run` and `turn` name the held turn as the trace's `turn.path` `held` record names it:
  the envelope's `run` and `turn`, each a JSON string, copied as the envelope carries
  them (`weaver-trace-Spec` section 3). Each is 1 to 256 bytes and holds no control
  character. A member of another shape is `ask_malformed`.
- **It is a verb ask of section 8.4 by the verb of its answer, in everything**: its
  grant read in the request, machine A's one run at a time, so it is `busy` beside any
  run but a `show`, then `started`, then `ran` or `fault`, listed in `standing` and kept
  as `ended`. A run that stands while a turn is held is short, or ends the hold, as an
  unload or a stop does, so Weaver Web asks again on `busy` until the hold is cleared
  (the invariants below).
- **The service writes one line to the root program's standard input**: exactly
  `{"run":"<run>","turn":"<turn>"}` with the ask's two values and no other member, the
  principal left out, then the end of input.

**The root program takes no lock**, as `read-loop` takes none, and changes no state of
section 4.1's table. It dials the agent's coordination socket with the answer, a
seventh exchange of `weaver-admin-coordinator-contract` section 3, and waits at most 10
seconds for the coordinator loop's reply.

- **`ran` carries the root program's object.** At exit 0 it is `TurnReleased` or
  `TurnRefused`, naming `run` and `turn`.
- **At exit 1 it is a refusal:**
  - `NotHeld`, naming `run` and `turn`: the running worker holds no turn by that
    identity. Its hold ended already, by either line, by `hold_ms`, by an unload, by the
    operator's stop or by a fault that closed the turn; it was never held; or its run is
    not the one standing. The root program reads no state, so it answers `NotHeld` to
    every `OutOfOrder` the coordinator loop gives it, as while a leave is pending
    (section 4.1).
  - `Unanswered`, where no worker accepts the dial or replies within the 10 seconds:
    no run standing, or a worker still starting, gone or wedged (section 4.1).
  - `HoldAnswerRefused`, naming what in the standard input failed, for a line the
    service would not have written. Only a root shell meets it.
  - Any refusal a root line answers before it reaches the agent (a name, an agent).

**The held turn's state table.** The coordinator loop holds it, one hold at a time,
since the agent runs one turn at a time.

| State | Entered when | Event | Next state, and what the trace records |
| --- | --- | --- | --- |
| Held | A loop's `tripwire` or `hold` ask holds the turn | A `release` naming its run and turn | Released: `turn.path` `released`, naming the answer's line and the uid sudo reports |
| Held | | A `refuse` naming its run and turn | Refused: `turn.path` `refused`, naming the answer's line and the uid sudo reports |
| Held | | `hold_ms` passes on the coordinator loop's monotonic clock | Refused: `turn.path` `refused`, naming `hold_ms`; an answer honoured later is `NotHeld` |
| Held | | A leave the coordinator loop receives, graceful or forced | Refused: `turn.path` `refused`, naming the unload, before the leave goes on |
| Held | | The operator's stop (`weaver-admin-coordinator-contract` section 3, stop the turn) | Refused: `turn.path` `refused`, naming the stop, written before the turn's close |
| Held | | A fault that closes the turn in flight (`weaver-admin-Spec` section 3, S3) | Refused: `turn.path` `refused`, naming the fault, written before the turn's close |
| Held | | The worker dies, or an escalation ends a worker that does not answer, before any leave reaches it | None: the turn ends with the run, and no record of the hold's end is written |
| Released | A release | Any answer | `NotHeld`. The held ask returns to the loop, and the turn goes on |
| Refused | A refusal, `hold_ms`, an unload, a stop or a fault | Any answer | `NotHeld`. The gate releases nothing to the dialer |

**The invariants:**

- **One end per hold, the deadline first.** The coordinator loop measures `hold_ms` from
  the hold on its monotonic clock, as it measures every deadline
  (`state-management-spec-09` CLOCK). The first of a release, a refusal, a leave the
  coordinator loop receives, the operator's stop, a fault that closes the turn and the
  deadline ends the hold. The coordinator loop checks the deadline when it honours an
  answer, as it writes the answer's record, and whenever it runs past the deadline it
  ends the hold as `hold_ms`'s at once, before it reads anything else. So an answer
  honoured after the deadline is `NotHeld`, and a leave read after it goes on with no
  hold to refuse. A worker wedged past the deadline ends the hold so when it runs again,
  or the hold ends with its run.
- **A hold never releases itself.** Only a `release` naming its run and turn releases
  it.
- **The trace records the hold's end first**, before the turn goes on or the gate
  answers the dialer. The `turn.path` `held` record (`weaver-trace-Spec` section 3)
  names the run, the turn, the risky words, the English and its STE, and the time
  `hold_ms` ends, twice: `deadline_ns` on the coordinator loop's monotonic clock, which
  the coordinator loop keeps, and `deadline_wall_ms`, which a caller shows. So Weaver
  Web can show the hold from the trace. The trace is the worker's alone to author.
- **A caller clears a hold** on the trace's `turn.path` `released` or `refused` for it,
  whatever the `refused` names (a person, `hold_ms`, an unload, a stop or a fault), on a
  `NotHeld` answer naming it, on the trace's first record of a later run, or on a `show`
  asked after it read the `held` record that answers `Unloaded`. A worker that dies, or
  one an escalation ends, writes no record of the hold's end, so the last two are how a
  caller learns that its run ended. After `Unanswered` the caller may ask again. The
  time a caller shows is the `held` record's `deadline_wall_ms`, on the coordinator
  loop's wall clock and approximate: a caller may show the hold as lapsed past it, and
  keeps the buttons and asks again on `busy` until the hold is cleared, since an answer
  then finds the hold or `NotHeld`.
- **The gate's next line waits** while a turn is held, the agent running one turn at a
  time (`state-management-spec-15` VB-LOOP).
- **Every answer is on record twice beside the trace.** The root program appends one
  `admin.log` line naming the agent, the answer, the run and the turn, each as a JSON
  string, and the outcome. The service's own log keeps the principal, as for every ask.

**The transcript gains these lines** (section 8.10) in the code act that builds version
9: the version 9 control opening and its `open`, a `grants` answer at version 9, a
granted `held_turn` of `release` answered `started` then a `ran` carrying
`TurnReleased`, a second for the same turn carrying `NotHeld`, and one whose `turn` is
not a string refused `ask_malformed`. The opening refused `version_unknown` moves from
version 9 to version 10.

**Not opened by section 8.17:** a list of held turns, which Weaver Web reads from the
trace; a release that edits the turn's text; a change of `hold_ms`, which is a setting
Install state lays; and an answer to another agent's turn.

### 8.18 The nine tables, installed alone (version 9)

**Version 9 adds a second control ask, `install_tables`**, on the operator's ruling of
2026-12-16 at 03:49 UTC: a new install of just the tables of
`state-management-spec-15` section 8 that keeps the rest of the agent's state. They are
nine since `routes` joined the eight (VB-ROUTE). Install state
replaces the whole state (section 8.16), so without it a changed row of those tables,
a removed script among them, would replace everything the agent saved. It is version 9's
and not a version of its own because version 9 was not yet built when it was ruled:
its asks come from that Spec's rulings and the rulings of the same day on
conversations, and one code plan builds them, so Weaver Web moves one version for them.
The ask goes through one fixed root line under sudo, with no caller-chosen argument,
`weaver-admin install-tables <agent>` (`weaver-admin-Spec` sections 2 and 4). An
operator's rule grants it, and an observer's does not.

**`install_tables`**, then the bytes:

```json
{"install_tables":{"length":5120,"sha256":"<64 hex>","principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
```

- **The frame is section 8.16's, carrying tables only.** Its bytes are 1 to 262144
  bytes of one JSON object of exactly one member, `entries`, carried untouched, within
  10 seconds of the ask line. Each entry is a table's rows or a part of them, by section
  8.16's rules for a table's rows and parts. Each table of `state-management-spec-15`
  section 8 the laid schema declares stands in it, an empty array for a table with no
  row, and an entry keyed by anything else refuses. **Where the schema declares
  `queries`, that table's entry stands in it too**, on the operator's approval of
  2026-12-28 (`state-management-spec-15` VB-QUERIES), and is cleared, laid and kept as
  the nine are. A schema without the table takes the frame it always took.
- **It is a verb ask of section 8.4 by the verb `install-tables`, in everything**, as
  `install_state` is: its grant read in the request, machine A's one run at a time,
  `started`, then `ran` or `fault`, listed in `standing` and kept as `ended`.
- **The service writes the frame to the root program's standard input**: exactly
  `{"length":N,"sha256":"<hex>","form":"tables"}`, then the bytes, then the end of
  input, the principal left out.

**The order.** It is answered only while the agent is down, as `install-state` is
(section 4.1). It refuses at the first step that fails, and in this order:

1. **Before any lock**, as `install-state` judges its frame and rows
   (`weaver-admin-Spec` section 4): it judges the frame, refusing `TablesRefused`
   naming `frame`, `digest` or `encoding`; reads the declaration and the laid schema,
   refusing `ConfigInvalid` naming `state-schema` where the schema does not declare
   `routes`; judges the entries and their rows against the schema, refusing
   `TablesRefused` naming `entries`, and `table` where the entry is one of the nine's or
   `queries`, missing or out of the rules, absent where its key names none of them (the
   planning seat's answer of 2026-12-17); and runs the checks of
   `state-management-spec-15` sections 1 (VB-ROUTE), 2, 3, 4 and 7 on the rows and digests every `tools` row,
   refusing `TablesRefused` naming the table and the row. Nothing is written.
2. **It takes the invocation lock and the run lock**, refusing `InvocationInFlight` and
   `AgentRunning` wherever `install-state` refuses them. **Under the run lock it judges
   the declaration and the laid schema again** on the inventory it takes there, as
   `install-state` does, so a declaration saved since step 1 refuses as step 1 would.
   Nothing is written.
3. **From S0d, it publishes the save points the ended run left as recovered**, as
   `install-state` does there (section 4.1). They stand whatever it then answers, as a
   `load` from S0d would have published them. Where processes of the ended run still
   stand it refuses `AgentRunning` naming them, as `install-state` does there, nothing
   published. Where a publish fails it refuses `SavePointNotTaken` naming `published`,
   as a `load` from S0d does, the save points published before it standing.
4. **It refuses `NoSavePoint` where no save point stands**, since the first laying of
   the tables is Install state's.
5. **It stands one `Seeding` run in the tables form below.** Where the frame lays
   `queries` and a row's text does not prove, the run refuses `ConfigInvalid` naming
   `queries.<name>` and nothing is published: admin holds no engine, so step 1 judges
   that table's columns and never its SQL. The run restores the save
   point the next load would seat. The member then clears the nine tables and lands
   the frame's rows, keeping every other row, entry and event, and the prompt (below).
6. **It publishes the run's save point**, which the next load seats. Its manifest line
   keeps its source's `prompt` state, the same digest or `null`, and a run's prompt
   other than its source's, or entries other than the installed ones, refuse
   `Malformed` with the save point published. Where the source's line names no
   prompt, recovered, the line holds the prompt the run read of the restored state
   (`weaver-admin-Spec` section 4). A run that leaves with no save point, or whose
   save point's line is not on the manifest holding the tables, refuses
   `SavePointNotTaken` naming `published`.

**What a refusal leaves.** A refusal at step 1, 2 or 4 leaves the state as it was, with
the save points step 3 published from S0d standing, and one at step 3 leaves what that
step names. A row the member refuses at step 5 refuses the run's load before any save
point is taken, so it publishes nothing more. A refusal at the run's leave is the
`Seeding` binding's (`weaver-admin-coordinator-contract` section 2): admin publishes nothing
at the verb, but a save point the run took stays in the member's room, and the next
recovery publishes it, so the next load may seat the new tables. Weaver Web reads
`ran`'s `stderr` for it as for a series (section 8.20), and shows what it says. Where
that does not settle it, and always from a service below version 12, whose root program
does not name the file where the leave itself was refused, it shows the refusal as not
known. It never shows it as the rows refused, and it reads which tables a load seats
from that load's trace.

**The member clears the nine tables before it lands their rows.** A restored state
holds the nine tables' rows already, and a landing whose key the table already holds
rolls back (`weaver-state-Spec` section 4). So the tables-form run authors, after the
restore and before its first `state.write`, one turnless `state.clear` record naming
the nine tables. Only a tables-form `Seeding` run authors it. The tee carries it to
the member as it carries a turnless `state.write` (`weaver-coordinator-state-contract`
section 2), whole whatever the election, as the tee's floor carries a turnless
`state.write` (`weaver-trace-Spec` section 11). The member deletes every row of the
nine tables, in one transaction with the record's own event row, and then lands each
turnless `state.write` of the frame's rows as Install state's are landed. The trace
records the clear, and then every row laid.

**The run confirms each landing as this run's own.** The restored state already holds
the `state.write` events of the earlier laying, keyed by the same table names, often
with the same value. So the coordinator loop's read-back of a tables-form write accepts
only this run's own event, by its run and sequence, never a value alone, and a landing
the member rolled back refuses the run's load. The coordinator loop answers `Ready` only
after the last write is so confirmed, so no save point is ever taken of the state
between the clear and the last landing. How the read-back names the event is the code
act's, in `weaver-coordinator-Spec` section 6.1 and `weaver-coordinator-state-contract`
section 2.

**The run reads and checks no restored row of the nine tables.** The clear replaces
them, and step 1 checked the rows that replace them, so a restored save point whose
old rows fail a current check, which a serving `load` refuses, is repaired by an
`install-tables` and never refused by it. The next serving load reads and checks the
new rows as every load does (`state-management-spec-15` section 8).

**The tables form of the `Seeding` enter is new, and the code act writes it**, with its
state table, before any code. The `Seeding` enter `install-state` sends restores no
save point and carries a prompt, and its `Left` carries the prompt's sha256
(`weaver-admin-coordinator-contract` sections 2 and 3). The tables form names the save
point to restore as a serving enter names its lineage. It carries the frame's tables as
an install's entries memfd carries them, and carries no prompt, so the restored prompt
stays. Its `Left`'s `prompt` is the restored prompt's, which the run reads by its
`identity` ask. **Its `load` names the save point it
restored as `lineage`**, spelled as a serving load's (`weaver-trace-Spec` section 3), so
a rebuild through the run holds that save point's holdings, then the run's `state.clear`
and its writes, and keeps what the install keeps (`weaver-state-Spec` section 3).

**`ran` carries the root program's object.** At exit 0 it is `TablesInstalled`:

```json
{"kind":"tables_installed","sha256":"<64 hex>","bytes":5120,"save_point":"<name>"}
```

`save_point` names the save point it published. At exit 1 it is a refusal:

- any refusal a root line answers before it reaches the agent (a name, an agent);
- `ConfigInvalid` naming `state-schema`, where the laid schema does not declare
  `routes`, or naming `queries.<name>`, where that row's text does not prove. A `load`
  of a state that holds such a row refuses with the same words;
- `TablesRefused` naming `frame`, `digest` or `encoding` for the input, `entries` for
  an entry out of the rules above, with `table` where it is one of the nine's or
  `queries`, or the table and the row a check refuses;
- `NoSavePoint`, where no save point stands to restore;
- `SavePointNotTaken` naming `published`, where step 3's publish from S0d fails, or
  at step 6 where the run leaves no save point or its line is not on the manifest
  holding the tables;
- `Malformed`, at step 6, where the published save point holds a prompt other than
  its source's or entries other than the installed ones;
- `AgentRunning` or `InvocationInFlight`.

**The record.** `install-tables` appends one `admin.log` line naming the sha256, the
byte count and the save point it published, and its `Seeding` run writes every row it
lays on the trace, as Install state's does.

**The transcript gains these lines** (section 8.10) in the code act that builds version
9: a granted `install_tables` answered `started` then a `ran` carrying
`TablesInstalled`, and one carrying `TablesRefused` naming a table and a row.

**Not opened by section 8.18:** an install of one table alone, a change of a row while
the
agent runs, and an install of any table but the nine and `queries`.

### 8.19 A channel's conversation, set (version 9)

**Version 9 adds a third control ask, `set_conversation`**, on the operator's rulings of
2026-12-16 at 18:42 and 18:43 UTC: only the operator sets a channel's current
conversation, from Weaver Web, one conversation at a time per channel, and no loop names
it. **A request's line may name its own conversation, and that name wins for its turn**
(`weaver-gate-world-contract` section 2), on the operator's approval of 2026-12-29. The
rest of this section is about a line that names none. A turn's conversation is its
channel's current one when the turn starts. A channel is a route, named by its
`position` (`state-management-spec-15` VB-ROUTE), so a source's turns share the
channel's conversation until the operator changes it. It is version 9's for section
8.18's reason: version 9 was not yet built when it was ruled, and the code plan of
2026-12-16 builds this ask in the same act. On a connection below version 9,
`set_conversation` is `ask_unknown`. The ask goes through one fixed root line under
sudo, with no caller-chosen argument, `weaver-admin set-conversation <agent>`
(`weaver-admin-Spec` sections 2 and 4). An operator's rule grants it, and an observer's
does not.

**`set_conversation`**:

```json
{"set_conversation":{"channel":0,"conversation":"c-2026-12-16-a","principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
```

- `channel` is an integer from 0 to 9007199254740991, the `position` of the `routes`
  row, the largest integer a JSON reader holds exactly.
- `conversation` is 1 to 64 bytes of ASCII letters, digits, `.`, `_` and `-`, or `null`
  to clear the channel's conversation. A member of another shape is `ask_malformed`.
- **It is a verb ask of section 8.4 in everything**: its grant read in the request,
  machine A's one run at a time, so it is `busy` beside any run but a `show`, then
  `started`, then `ran` or `fault`, listed in `standing` and kept as `ended`.
- **The service writes one line to the root program's standard input**: exactly
  `{"channel":P,"conversation":"<c>"}`, or `null` for `"<c>"`, with the ask's two values
  and no other member, then the end of input.

**The root program keeps the setting, then tells a serving worker.** It takes the
invocation lock, writes the channel's line to the agent's `conversations`, and where a
run serves (S2 or S3 of section 4.1) dials the coordination socket with the eighth
exchange of `weaver-admin-coordinator-contract` section 3, waiting at most 10 seconds.

- **`ran` carries the root program's object.** At exit 0 it is `ConversationKept`,
  naming `channel`, `conversation` and `at`: `next_turn` where the serving worker took
  the change, which holds from that channel's next turn, and `next_load` where no worker
  serves or none took it in time, the change holding from the next serving load at the
  latest.
- **At exit 1 it is a refusal:** `ConversationRefused` naming `input` or `count` (more
  than 64 channels with a conversation), `InvocationInFlight`, or any refusal a root
  line answers before it reaches the agent.

**A channel's conversation.**

| Agent's state (section 4.1) | What the line does | `at` |
| --- | --- | --- |
| An invocation holds the lock (S1, S4 to S7, S8a, S10, S11) | refuses `InvocationInFlight`, keeping nothing | none |
| An install's `Seeding` run not concluded: its admin ended, and its run still holds the run lock or its save point waits in the room | refuses `InvocationInFlight`, keeping nothing | none |
| Serving (S2 or S3), the worker takes the change | keeps the setting, then the coordinator loop records `conversation.set` and answers | `next_turn` |
| Serving (S2 or S3), a leave pending, or no answer in 10 seconds | keeps the setting | `next_load` |
| Down, or any other state with the lock free | keeps the setting | `next_load` |
| A listener at the coordination socket that is not the agent's worker | keeps the setting, said on standard error | `next_load` |

**An install that did not conclude holds every setting back** (the planning seat's answer
of 2026-12-17): an install's `Seeding` run, once it has emptied the settings, may take a
save point whose routes number the channels otherwise, and an admin killed before the
install answered leaves that run standing or its save point unpublished. Until a later
`unload` or `load` concludes it, `set-conversation` refuses `InvocationInFlight`, saying
"an install's Seeding run has not concluded; unload or load the agent first", so no
setting outlives the routes it named. Weaver Web unloads or loads, then sets each
channel.

**A peer that is not the worker is treated as no worker** (the planning seat's answer of
2026-12-17): the setting is already kept, so the line answers `next_load` and says on
standard error that the socket's peer is not the agent's worker, and tells it nothing.
`release-turn` and `refuse-turn` keep refusing `BoundaryUnverified` for the same peer
(section 8.17), since they keep nothing and the answer is the hold's.

**The invariants:**

- **The setting is kept before any worker hears it**, so a change no worker took is
  never lost: the next serving load hands it on.
- **The record names it.** Every serving run's record opens with one `conversation.set`
  per channel that has a conversation, and records each change the worker takes, before
  the answer (`weaver-trace-Spec` section 3). **A channel missing from a serving run's
  opening has no conversation** in that run until a later `conversation.set` names it.
  A reader of the trace finds every turn's conversation on its `turn.started`.
- **A turn in flight keeps its conversation.** A change holds from the channel's next
  `turn.started`.
- **Every act that may change the routes empties the settings**: `install-state`,
  `install-tables` and `restore`, since the routes they lay or bring back may number the
  channels otherwise. Weaver Web sets each channel again after any of them.
- **Weaver Web learns a change before the record shows it from the answers.** A
  `ConversationKept` with `at` `next_load` is a setting no run has recorded yet, and a
  `ran` of `install_state`, `install_tables` or `restore` is an emptying no run has
  recorded yet. The next serving run's opening records both.
- **The root program appends one `admin.log` line** naming the agent, the channel, the
  conversation, `at` and the uid. The service's own log keeps the principal.

**The transcript gains these lines** (section 8.10) in the code act that builds version
9: a granted `set_conversation` answered `started` then a `ran` carrying
`ConversationKept` with `at` `next_load`, and one whose `conversation` holds a space
refused `ask_malformed`.

**Not opened by section 8.19:** a loop that names or changes a conversation, a key on
the dialer's line, two conversations at once on one channel, and an ask that lists the
current conversations, which Weaver Web reads from the trace's `conversation.set`
records and the answers above.

### 8.20 The install in a series (version 12)

**Version 12 is written here ahead of its code.** The service speaks versions 1 to 11,
13 and 14, and refuses a version 12 opening `version_unknown`, and `install-state` reads
the one-frame
forms alone. Every other section's word on version 12 or on `install_series` is ahead of
the code with this one.

**Version 12 adds one control ask, `install_series`**, on the operator's approval of
2026-12-24 that the state install is widened so a whole library's documents table fits.
An install of state crosses as a series of frames, and the root program lands them in
the one `Seeding` run `install-state` stands, all of them or none. No ask of versions 1
to 11 changes, but that a `trace_full` may be `busy` from the intake of a series' run to
that run's `end` (sections 8.5.4 and 8.8). `install_state` stays as section 8.16 states
it, one frame of at most 262144 bytes and 32 entries, and an install that fits one frame
may cross either way. On a connection below version 12 the ask is `ask_unknown`, and the
connection stands. It goes through the fixed root line `install_state` runs,
`weaver-admin install-state <agent>`, with no caller-chosen argument, so version 12 adds
no grant and no root line (`weaver-admin-Spec` sections 2 and 4.1). **The sending half
is built from this section alone.** Where a rule is another section's, this section
states what the sender needs of it and cites the owner.

**Why a series, and not one larger frame.** Each reason is a bound that stands today:

- **The service holds a frame whole before it reads the grant** (section 8.8, K10), and
  eight control connections may stand for an agent (section 8.7). A frame of 40 MB
  would let each hold 40 MB in the service before any grant is read. In a series the
  grant is read on the ask's line, before a byte of state is sent, and the service
  holds one frame of at most 262144 bytes.
- **A frame's bytes arrive within 10 seconds of its line, and the root program reads
  its input whole within 30 seconds** (section 8.7). Both are sized for 262144 bytes.
- **An entry's bound cannot grow.** A written value is at most 61440 bytes so that it
  crosses the state tee's socket whole (`weaver-coordinator-loop-contract` section 2.2).
  So 40 MB is at least 652 entries in either shape, and the frame's 32 entries and
  `StateSeeded`'s list of every entry, held to the 64 KiB of a verb's answer (section
  8.4), must give way in either shape.
- **One digest over one frame of 40 MB says only at the end that a byte was lost.**
  In a series each frame carries its own.

The ask's line is not among them: it names counts and one digest, 215 bytes at its
longest before its newline, whatever the install's size.

**Three words.** A **frame** is section 8.9's form, a line that names `length` and
`sha256` and then exactly `length` raw bytes: it is the piece the sender cuts an
install into, to cross the socket. An **entry** is one `{"key":K,"value":V}` of the
install (section 8.14). A **part** is an entry that carries some of a table's rows
(section 8.16). A frame is not a part: a frame carries up to 32 entries, a table's
parts among them, and an entry is never cut across two frames.

**What a series carries.** It carries what one `install_state` frame carries, cut
between entries:

- **Frame 1's bytes** are one JSON object of two members, `prompt` then `entries`,
  section 8.14's object. An install always carries the prompt, since it replaces all of
  state, and so does every refresh of a library (below). The prompt's bounds are section
  8.12's, unchanged. `entries` may be empty here.
- **Every later frame's bytes** are one JSON object of exactly one member, `entries`,
  an array of at least one entry.
- **Each frame is 1 to 262144 bytes and holds at most 32 entries.** The bytes are
  UTF-8 and hold no NUL byte, and may spell the object with any white space JSON
  allows: they cross untouched. A string inside an entry may hold U+0000, spelled
  `\u0000`, and lands whole.
- **The series' entries are frame 1's, then frame 2's, and so on**, and that order is
  the order the run writes them in. Every rule sections 8.14 and 8.16 state for a
  frame's entries holds for the series' entries taken together: no key is named twice
  in the series, each entry's compact spelling is at most 61440 bytes, and a table's
  part N stands only where part N - 1 stands earlier in the series, in the same frame
  or an earlier one. A split table's first part states its count as section 8.16 has
  it, at most 8192, since no series holds more entries.
- **The nine tables stand in frame 1, and `queries` with them.** An entry whose key
  names one of the tables of `state-management-spec-15` section 8, or a part of one,
  stands in the first frame and never a later one. So those tables are still laid by one
  frame of at most 262144 bytes, which is what keeps a serving load's read of them
  inside its bound (`weaver-state-Spec` section 4, the `tables` ask). Every other table
  may stand in any frame.

**A sender packs in order, and the nine tables come first.** Frame 1 holds the prompt,
then every entry of the nine tables the install carries, `vocabulary`, `gate_input`,
`state_output`, `model_output`, `supervisory`, `risky_words`, `tools`, `settings` and
`routes`, then `queries` where the schema declares it, each with its parts, and then the
other entries. The sender puts entries into a frame until the next would take it past 32
entries or 262144 bytes, opens the next frame there, and goes on. Where the prompt, the
nine and `queries` do not fit frame 1, the install cannot be sent. It refuses, before it sends anything, a row or a table the bounds
below cannot hold, and never truncates a row or leaves rows out.

**Every refresh of a library replaces all of the agent's state**, until an install of
one table alone exists, which version 12 does not open (the operator's ruling of
2026-12-25). No ask replaces a library's table and keeps the rest of state, so every
refresh sends the prompt and every entry again, and replaces all of state: what a loop
wrote since the last install is gone from the next load, and stays on the trace. Weaver
Web says so before it asks.

**The entries' digest.** The sender computes one digest over all the entries before it
sends, names it on the ask, and reads the same value back in the answer.

- **The bytes digested are the entries' canonical form**: `[`, then each entry of the
  series in order as `{"key":K,"value":V}`, a `,` between two entries, then `]`. An
  install of no entries digests the two bytes `[]`.
- **`K` and `V` are spelled compactly** (`weaver-coordinator-loop-contract` section 2.2,
  the spelling of a written value): no white space outside strings, an object's
  members in the order the entry holds them, an integer in decimal with no leading
  zero and a `-` where it is negative, and every string inside `"` with only `"`, `\`
  and the characters below U+0020 escaped: `\"`, `\\`, the five short forms `\b`,
  `\f`, `\n`, `\r` and `\t`, and every other character below U+0020 as `\u00` and two
  lowercase hex digits. Every other character is its UTF-8 bytes, U+007F and every
  character above it included, and `/` is not escaped.
- **The digest is the sha256 of those bytes**, written as 64 lowercase hex digits,
  and the count is the number of entries.
- **In Python** the bytes are
  `json.dumps(entries, ensure_ascii=False, separators=(",", ":")).encode("utf-8")`,
  where `entries` is the list of the series' entries, each a `dict` of `key` then
  `value`, and no value holds a float.
- **A worked value.** The two entries `rules`, the string `Answer in one sentence.`,
  and `limits`, an object of `turns`, 8, and `note`, the word `tab`, a tab character
  and the word `here`, have this canonical form, 107 bytes, the tab spelled `\t`:

  ```json
  [{"key":"rules","value":"Answer in one sentence."},{"key":"limits","value":{"turns":8,"note":"tab\there"}}]
  ```

  Its sha256 is `7f436cf9d10549ac930854523da376a49a4d2acd02e772eb0f973ea06883babc`.
- **It is the digest an install already records.** The root program computes the same
  form for a one-frame install, and its `admin.log` line and the published manifest
  line name its sha256 and the count (section 8.14, `weaver-admin-Spec` section 4). A
  series adds the two to the ask and the answer. The frames' own digests are over the
  frames' bytes as sent, white space included, and are no part of it.

**The exchange.** On a control connection of version 12 or later:

1. **The connector sends the ask's line**, which names the whole series and carries
   no bytes:

   ```json
   {"install_series":{"frames":3,"bytes":415,"entries":{"count":4,"sha256":"<64 hex>"},"principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
   ```

   - `frames` is the number of frames, an integer from 1 to 256.
   - `bytes` is the sum of the frames' lengths, an integer from 1 to 67108864.
   - `entries` names the series' entries: `count`, an integer from 0 to 8192, and
     `sha256`, the entries' digest above.
   - `principal` is section 8.4's, a claim for the record.

   A line of another shape, with a number out of its range, with any other member, or
   naming a member twice in any object, is refused `ask_malformed`, and the connection
   is closed.
2. **The service treats the line as a verb ask of section 8.4 by the verb
   `install-state`.** It reads the grant of `install-state` now, and refuses
   `not_granted` or `grant_unread`. Machine A admits the run or refuses it `busy`,
   naming the run that holds the agent, or, under `hold`, refuses it `buffer_short`
   where the agent's buffer has no room for the series' lines (below). It starts sudo on
   the fixed line and sends `{"started":{"run":"<16 hex>"}}`, or refuses `not_started`.
   Each of those five refusals leaves the connection standing, and no frame was sent.
   From `started` the run stands and is kept, as every run is (section 8.4). The service
   then writes the series' line to the root program's standard input, and closes the
   connection where it cannot.
3. **The connector sends frame 1**: its line, within 10 seconds of `started`, then
   exactly `length` bytes, within 10 seconds of the line:

   ```json
   {"frame":{"n":1,"length":209,"sha256":"<64 hex>"}}
   ```

   `n` is the frame's number, from 1 with none skipped. `length` is an integer from 1
   to 262144, and `sha256` the digest of the frame's bytes.
4. **The service writes the frame to the root program's standard input and answers**
   `{"fed":{"n":1}}`.
5. **The connector sends the next frame only after the `fed` before it**, its line
   within 10 seconds of that `fed`, until the frame numbered `frames` is fed. The
   service then ends the root program's input. The service reads nothing from the
   connector between a frame's last byte and its `fed`, so bytes sent sooner wait and
   are read as the next line once the `fed` is sent.
6. **The final line follows the last `fed`**: `ran` or `fault`, as for every verb ask
   (section 8.4). The run's time is in it (section 8.15).

**`fed` says the frame was written, and nothing of how it was judged.** The service
judges a frame's line, its number and its length, and carries the bytes untouched. The
root program judges every digest and every entry, and **answers only after the end of
its input, but for the agent's bound**: it keeps the first refusal it meets, reads the
rest of the series without judging it, and answers once. So a sender reads one `fed` for
each frame it sent and then one final line, unless the connection closes, and a refusal
of frame 1's content arrives after the last frame. A sender therefore checks every rule
of this section before it sends.

**The agent's bound is answered at once.** The series' line names its bytes, so the root
program judges `install-bound-bytes` there, before it reads a frame, and answers
`PromptRefused` naming `bound`, or `ConfigInvalid` naming the key. A root it cannot use
at all is answered there too, as before any verb (`weaver-admin-Spec` section 9). The
sender reads that `ran` after `started` or after an early `fed`, in place of the `fed`
it waits for, and the service then closes the connection, since a frame's bytes may be
on their way. **It may also read it after the last `fed`**: `fed` says that the frame was
written and not that it was read, so a short series can be fed whole before the refusal
is sent. The connection then stands, as after any final line. The refusal means the same
in either order, and nothing was written. **A sender whose write fails reads the lines
already sent to it before it decides**: the refusal stands there.

**Under `hold`, the room is judged before the run.** What a series needs of the agent's
buffer is one number, and this is its one definition:

```text
needs = bytes + 1024 * entries.count + 2097152
```

- **`bytes`** is the ask's, and holds every entry's key and value as the trace spells
  them, or longer.
- **1024 for each entry** is the rest of its line on the feed: at most 384 bytes of the
  line's fixed members, and 640 for the two names in it, the agent's name and the
  declaration's `session` as JSON spells it. **The names are counted by a bound and not
  by a member of the ask**: the connector does not read the declaration, so it could not
  name the session's bytes, and one number for every entry leaves `needs` a sum it can
  do. The root program holds the bound: it refuses a series for an agent whose two names
  pass 640 bytes together, `ConfigInvalid` naming `session` (`weaver-admin-Spec` section
  4.1).
- **2097152** is the run's every other line: at most 256 queued act records of 1048832
  bytes in all, with their envelopes 1310976, and in the rest the `load`, the prompt's
  envelope, one pressure `fault`, the `save_point`, the `unload` and the service's own
  lines.

**The room** is the size set for the agent's next run (section 8.5.4) less the bytes
held (section 8.5.2). Where the setting is `hold` and the room is less than `needs`, the
series is refused `buffer_short`. Three compute `needs`, each from the same two numbers:

1. **The connector**, before it asks, from the ask it is about to send. It reads
   `buffer` and `ceiling` by a `trace_full` that sets nothing.
2. **The service at the ask**, in the step in which machine A would take the run, before
   `started`:

   ```json
   {"refused":{"word":"buffer_short","detail":"...","needs":44745700,"room":20971520,"buffer":67108864,"ceiling":67108864}}
   ```

3. **The service again at the run's intake**, which the root program opens before it
   stands the run. The opening names the `bytes` and the count of the series' first line
   (`weaver-admin-Spec` section 5), so a series run at a root shell is judged here too,
   and so is a room that fell after the ask, or a setting changed to `hold` after it.
   Refused there, no entry is written and nothing is published by the run, which ends:
   `ran` carries `DescriptorsUnusable`, as for every refused intake, and its `stderr`
   names `buffer_short` and the four numbers.

From that second judgment to the run's `end` nothing takes the room away: the size is
fixed, the setting waits (section 8.5.4), and the only lines that enter are the run's
own, which `needs` counts.

It is a word of its own and not `buffer_full`: that one says that lines must be taken
before the service's own line fits, and a series can be too large for a buffer that
holds nothing. The four numbers say which it is, at the ask and at the intake alike, and
the sender does one of these before it asks again:

- **`needs` is at most `buffer`**: Weaver Web takes the lines held, until the room is
  there.
- **`needs` is past `buffer` and at most `ceiling`**: it sets the agent's `buffer` to at
  least `needs` by `trace_full`, and takes the lines held.
- **`needs` is past `ceiling`**: no line taken helps. The appliance's operator raises
  the service's `--trace-buffer` as `weaver-admin-Spec` section 4.1 states beside the
  bounds, and Weaver Web then sets `buffer`. **An install at the fixed top of 67108864
  bytes, which the default bound admits, is always this case at the default ceiling of
  64 MiB**: it needs 77594624 bytes, 74 MiB, at 8192 entries.

Under `mark_gap` nothing is judged, since the operator of Weaver Web has chosen a marked
gap over a wait.

**What the service writes to the root program**, for a series of three frames:

```text
{"form":"series","frames":3,"bytes":415,"entries":{"count":4,"sha256":"<64 hex>"}}
{"length":209,"sha256":"<64 hex>","frame":1}
<209 bytes>{"length":101,"sha256":"<64 hex>","frame":2}
<101 bytes>{"length":105,"sha256":"<64 hex>","frame":3}
<105 bytes>
```

Each line is exactly as shown, with the ask's and the frames' values, ends in a
newline, and is followed, for a frame, by exactly its bytes. The principal is left
out. The end of input follows the last frame's last byte. An operator at a root shell
installs a series by writing the same bytes to the same line's standard input.

**An example, line by line.** A prompt, one keyed entry and a table `docs` that
crosses as three parts, in three frames. The connector's lines are marked `C` and the
service's `S`, and a line of bytes is the frame's bytes as sent, with no newline after
them:

```text
C  {"weaver_admin":{"version":12,"purpose":"control","agent":"a1"}}
S  {"open":{"version":12,"instance":"0123456789abcdef"}}
C  {"install_series":{"frames":3,"bytes":415,"entries":{"count":4,"sha256":"eb7cfef781cc46dafab9e665b9550fab0a57c68d7492e9bff6d739fb82229219"},"principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
S  {"started":{"run":"1a2b3c4d5e6f7081"}}
C  {"frame":{"n":1,"length":209,"sha256":"a37f0b91f473c5c6c93a6be6f0a120440daa1dcc4e2b38f19e5e79eab9153240"}}
C  {"prompt":"You are a careful assistant.","entries":[{"key":"rules","value":"Answer in one sentence."},{"key":"docs","value":{"parts":3,"rows":[{"id":1,"title":"open","body":"open(path) returns a handle."}]}}]}
S  {"fed":{"n":1}}
C  {"frame":{"n":2,"length":101,"sha256":"1c0378a9325b3301a7d7bfbc8e2ea55085600ef51fad94d41ef56330003aa4b3"}}
C  {"entries":[{"key":"docs.2","value":[{"id":2,"title":"read","body":"read(handle) returns bytes."}]}]}
S  {"fed":{"n":2}}
C  {"frame":{"n":3,"length":105,"sha256":"b24bc96310e183f498248cf2e3a11bf433987997d80bdf719f92bf2e00ed2124"}}
C  {"entries":[{"key":"docs.3","value":[{"id":3,"title":"close","body":"close(handle) returns nothing."}]}]}
S  {"fed":{"n":3}}
S  {"ran":{"run":"1a2b3c4d5e6f7081","verb":"install-state","started_ms":1798142400000,"elapsed_ms":2140,"exit_code":0,"answer":{"kind":"state_installed","sha256":"9c5ab41ee45930a8ce4973daee1d72bc0164db48b195d20a0f21a934ba7974c1","bytes":28,"save_point":"<published name>","save_point_sha256":"<64 hex>","entries":{"sha256":"eb7cfef781cc46dafab9e665b9550fab0a57c68d7492e9bff6d739fb82229219","count":4}},"stderr":"","stderr_cut":false}}
```

The three frames are 209, 101 and 105 bytes, 415 in all, and every digest shown is
the sha256 of the bytes shown. The four entries' canonical form is 337 bytes:

```json
[{"key":"rules","value":"Answer in one sentence."},{"key":"docs","value":{"parts":3,"rows":[{"id":1,"title":"open","body":"open(path) returns a handle."}]}},{"key":"docs.2","value":[{"id":2,"title":"read","body":"read(handle) returns bytes."}]},{"key":"docs.3","value":[{"id":3,"title":"close","body":"close(handle) returns nothing."}]}]
```

**The answer.** At exit 0 `ran` carries `StateInstalled`:

```json
{"kind":"state_installed","sha256":"<prompt hex>","bytes":28,"save_point":"<published name>","save_point_sha256":"<64 hex>","entries":{"sha256":"<64 hex>","count":4}}
```

`sha256` and `bytes` are the prompt's, as `PromptSeeded` names them, `save_point` is the
save point the run published, which the next load seats, and `entries` names the digest
and the count of the entries the run wrote and read back. **`save_point_sha256` is the
sha256 of that save point's published file**, all its bytes. The root program computes
it as it reads the published copy back, before the install takes effect
(`weaver-admin-Spec` section 4.1). It equals the `sha256` that `save_points` answers for
that `name` (section 8.12), and the digest the next load's event names in `lineage`, so
Weaver Web records the state's hash from this answer and asks nothing more. **The sender
compares `entries` with the two values it sent**, and the prompt's `sha256` with its
own: they are equal, or the answer is a refusal. No entry is named one by one, as
`StateSeeded` names them, and no value crosses. The order of an object's members carries
nothing, here as in every answer.

**The bounds.** Each number is fixed by this contract but the one the appliance's
operator sets:

| What | Number | Whose | Why | Refused as |
| --- | --- | --- | --- | --- |
| A frame's bytes | 1 to 262144 | fixed, section 8.9's | the service holds a frame whole, on each of an agent's eight control connections | `refused` `ask_malformed`, closed |
| Entries in one frame | at most 32 | fixed, section 8.14's | a frame of a series is judged as a one-frame install's is | `PromptRefused` naming `entries` |
| An entry's compact spelling, a table's part among them | at most 61440 bytes, so a row's at most 61438 | fixed, section 8.16's | a write crosses the state tee's socket whole | `PromptRefused` naming `entries` |
| The prompt | at most 32768 bytes escaped | fixed, section 8.12's | unchanged | `PromptRefused` naming `frame` or `encoding` |
| Frames in a series | 1 to 256 | fixed | 256 full frames are the series' top in bytes | `refused` `ask_malformed`, closed |
| Entries in a series | 0 to 8192 | fixed | 256 frames of 32 | `refused` `ask_malformed`, closed |
| Parts of one table | 2 to 8192 | fixed | the series' entries bound them, and no other number does | `PromptRefused` naming `entries` |
| The nine tables' entries | all in frame 1 | fixed | a serving load reads those tables within 262144 bytes | `PromptRefused` naming `entries` |
| Bytes in a series, the frames' lengths summed | 1 to 67108864 | fixed | 256 frames of 262144. One `state.write` line stays far under the feed's line bound, and the whole install under the feed's largest buffer (section 8.5.2) | `refused` `ask_malformed`, closed |
| Bytes of an install in force for the agent | the agent's `install-bound-bytes`, from 262144 to 67108864, and 67108864, the fixed top, where none is set, on the operator's ruling of 2026-12-25 | the appliance's operator's, for each agent, who can only lower it (`weaver-admin-Spec` sections 4.1 and 9) | the machine's memory and disk are the operator's to spend: a loaded agent holds an install about three times over, and every save point holds it again (`weaver-admin-Spec` section 4.1). **An install past 56623104 bytes, 54 MiB, may need a larger trace buffer than the default**: it needs up to 10 MiB of buffer above its bytes under `hold`, and the default buffer is 64 MiB (above) | `PromptRefused` naming `bound`, with the bound in force |
| A frame's line | within 10 seconds of `started` or of the `fed` before it | fixed | section 8.7's bound on a frame's bytes, kept for its line | `refused` `ask_malformed`, closed |
| A frame's bytes | within 10 seconds of its line | fixed | section 8.7's | `refused` `ask_malformed`, closed |
| The series | its last byte within 120 seconds of `started` | fixed | the run holds the agent while frames cross (section 8.8, machine A), so a slow sender must not hold it for 256 frames of 10 seconds each | `refused` `ask_malformed`, closed |
| The run, once the series is in | the root program's own bounds, as for `install_state` (section 8.7, a run's length) | the appliance's operator's | unchanged | the run's refusal, in `ran` |

**The connector holds the whole series before it asks**, since the ask names the
digest of all the entries and the 120 seconds run from `started`. It never relays a
series it is still receiving.

**The agent's bound is the fixed top unless the appliance's operator lowered it.** So a
sender judges its series against the fixed bounds before it asks, and one inside them is
refused `bound` only where the key was lowered. No answer but that refusal names a
lowered bound. **A whole documentation corpus fits the default**: the one
`weaver-admin-Spec` section 4.1 measures is 41,941,988 bytes in 173 frames and 690
entries, 62 percent of it in bytes, and the fixed bounds hold it with half as much again
to spare. **Four parts near 61440 bytes fill a frame**, so 256 frames hold about 62 MB
of such a table. A larger install is not opened by version 12.

**Every refusal, and what the sender does.** The service's own refusals are `refused`
lines, and the root program's travel inside `ran` at exit 1 (section 8.8, S8):

| The sender reads | It means | What stands | The sender |
| --- | --- | --- | --- |
| `refused` `ask_unknown` | the connection is below version 12 | nothing ran. The connection stands | opens at version 12. Where the service refuses that opening (below), it uses `install_state` for an install that fits one frame, and otherwise tells the person the appliance does not yet take an install this large |
| `refused` `ask_malformed` on the ask's line | the line is out of its shape or its ranges | nothing ran. The connection is closed | has a defect, or the install is past the fixed bounds. It does not send the same line again |
| `refused` `not_granted` | the operator's rule does not grant `install-state` | nothing ran. The connection stands | shows the install as not granted |
| `refused` `grant_unread` | the grant could not be read in 10 seconds | nothing ran. The connection stands | asks again |
| `refused` `busy`, naming a run | another run of the agent stands | nothing ran. The connection stands | waits for that run's end, by a `run` ask, and asks again |
| `refused` `buffer_short`, naming `needs`, `room`, `buffer` and `ceiling` | the setting is `hold`, and the agent's buffer has no room for the series' lines | nothing ran. The connection stands | takes the lines held, or sets a larger `buffer`, or shows that the appliance's operator raises the ceiling, by the four numbers (above), and asks again |
| `refused` `not_started` | sudo did not start | nothing ran. The connection stands | asks again, and tells the operator where it repeats |
| `refused` `ask_malformed` after `started` | a frame's line was out of order or out of shape, or a frame, or the series, came late | the input was cut, and the connection is closed. The run ends with the first refusal the root program had met, `PromptRefused` naming `frame` where it had met none. State is as it was | opens a connection, asks `run` until the run is `ended`, and sends the whole series again |
| the connection closed with no line, after `started` and before the sender has sent its last frame's last byte | the service did not write the series' line or a frame to the root program within 30 seconds, could not send within 10, or stopped | as the row above. Under a new `instance` no run is kept (section 8.4) | as the row above, and reads `show` where the `instance` is new |
| the connection closed with no line, after the sender has sent its last frame's last byte, the last `fed` read or not | the service could not send within 10 seconds, or stopped | not known from the close. The series may have been fed whole, and the run then went on: it may have refused, published, or left its save point to be recovered | opens a connection and asks `run` until no run stands. Where `ended` is this run's, it reads that final line. Under a new `instance` no run is kept and the outcome stays unknown: it sends the whole series again. An install replaces all of state, so the state after the second install is the same whichever became of the first |
| `ran` or `fault`, then the connection closed, before the last `fed` | the root program ended before the series did: it refused the agent's bound, it was ended, or its own wait for its input ran out | nothing was written: a root program reading its input holds no lock | for a `ran` carrying a refusal other than `PromptRefused` naming `frame`, does what that refusal's row below says, and sends nothing again as it is. Otherwise reads `show`, and sends the whole series again |
| `ran`, `PromptRefused` naming `frame` | the series is not the one the ask named: a frame's line, a frame missing, the lengths not summing to `bytes`, a frame's object out of its shape, or the input cut or late | nothing written | has a defect or was cut. It sends the whole series again once |
| `ran`, `PromptRefused` naming `digest` | a frame's bytes do not digest to its line's `sha256`, or the entries received are not `entries.count` of them digesting to `entries.sha256` | nothing written | computes the digests again by this section and sends the whole series again. A second such refusal is a defect in its canonical form |
| `ran`, `PromptRefused` naming `encoding` | bytes that are not UTF-8, a NUL, or a control character in the prompt (section 8.12) | nothing written | corrects the content |
| `ran`, `PromptRefused` naming `entries` | an entry out of the rules above or of sections 8.14 and 8.16 | nothing written | corrects the content |
| `ran`, `PromptRefused` naming `identity` | the prompt cannot be seated (`weaver-admin-Spec` section 4) | nothing written | corrects the prompt |
| `ran`, `PromptRefused` naming `bound`, before the last `fed` or after it | `bytes` is past the agent's bound, which the operator lowered. The refusal names it, as in `{"kind":"prompt_refused","cause":"bound","bound":16777216}` | nothing written | sends nothing again as it is. It shows the bound in force and the install's size, and the operator removes `install-bound-bytes` or lowers it less, to 67108864 at most, or the person installs less |
| `ran`, `TablesRefused` | a row fails a check of section 8.16 | nothing written | corrects the rows |
| `ran`, `ConfigInvalid` | the declaration or the laid schema does not judge (section 8.16), or, naming `install-bound-bytes`, the operator's key for the bound does not read or is out of its range, or, naming no field, another value of the agent's root does not read, which is answered before a frame is read, or, naming `session`, the agent's name and its declaration's `session` pass 640 bytes together (above) | nothing written | lays the schema first, or shows the fault for the operator to correct. Where it names `install-bound-bytes` it changes nothing and shows that the appliance's operator corrects the key |
| `ran`, `DescriptorsUnusable`, its `stderr` naming `buffer_short` | the room judged again at the run's intake was short (above): it fell after the ask, or the setting became `hold` | nothing of the install written, and no run stands. The agent is down, as it was. Where `stderr` names an earlier run's save point published as recovered in this attempt, the next load seats that one | as for `buffer_short` at the ask, by the same four numbers, and sends the whole series again |
| `ran`, `AgentRunning` | the agent is loaded | nothing written | unloads first. An install is answered only while the agent is down |
| `ran`, `InvocationInFlight` | another command holds the agent | nothing written | asks again once that command ends |
| `ran`, any other refusal | the `Seeding` run refused at its load or its leave, as a load's or an unload's would read | the old state; or, where the run had taken its save point, the new state whole once a later verb recovers it (below); or, where the leave was refused `SavePointNotTaken` with the run standing, every entry in the run, and the state an `unload` or a `force-unload` leaves | reads what the refusal says of the save point, in `ran`'s `stderr` (section 8.12). Where it names one that stays in the member's room, it shows that the install may take effect at the next load. Where it says the save point is published, it shows that the next load seats the install. Where it says the run stands, the state is not settled: it shows that the agent must be unloaded, and that the unload may publish the install. Where it says that the run published nothing, it shows the refusal, and that the state before the install stands, or, where it names an earlier run's save point published as recovered in the attempt, that the next load seats that one. Where it says none of these, or is cut, it shows the install as not known. It never shows it as refused content, and it reads `save_points` after the next `load`, `unload` or install, where a recovered save point stands with its `sha256` |
| `fault`, after the last `fed` | the root program ended without its object | not known from the line | reads `show` and `save_points`, as after any `fault` (section 8.4) |

**When the exchange is cut.** Nothing of a series' content is kept anywhere until the
root program has read and judged all of it: not by the service, which holds one
frame, and not on disk, where a refused series leaves only its line in the
operations log and its act record, which name no content. So a cut before the last
frame is written to the root program leaves nothing to clean up and nothing to
resume, and the sender always sends a series again from frame 1:

- **The connector's connection closes**, or the connector stops: the service ends
  the root program's input, and the root program refuses the cut series before it
  takes the agent's locks, with the first refusal it had met, or `frame`. The
  refusal is kept as `ended`.
- **The service stops**: its end ends no root program it started (section 8.4), the
  root program meets the end of its input and refuses the same way, and the new
  `instance` keeps no run.
- **The machine loses power** while frames cross: nothing was written, and the agent
  starts with the state it had.
- **Once the last frame is written to the root program**, which the sender knows
  only by the last `fed`, the run goes on whatever becomes of the connection, as
  every run does (section 8.4), and its outcome is `ended` in a `run` answer. A
  service that stops then ends the run's sink, as it ends every loaded agent's
  (section 8.5.5): the run publishes nothing, and the state is the old one, or the
  new one whole where the run had taken its save point, once a later verb recovers
  it (below).

**All of it or none.** An agent's load seats a published save point. A series' run
publishes one save point, taken only after every entry of the series was written and
read back, or publishes none. **The install takes effect at one write, the
publication of that save point** (`weaver-admin-Spec` sections 4.1 and 6): before it
the next load seats the state that stood before the install, and after it the
install's, whole. The run itself publishes it, but for one case: a run that took its
save point and ended before it was published leaves the file in the state member's
room, the answer is a refusal, and the next `load`, `unload` or install publishes it
as recovered, so the next load seats the install whole. No load seats part of a
series.

**What the catcher sees on the trace.** The run writes each entry on the trace as a
turnless `state.write` carrying its value whole, as an install always has (section
8.16), so an install's bytes cross the feed once: about the series' `bytes`, and
under 1 KiB more for each entry at ordinary names. Section 8.5.2's buffer meets them
as it meets any line, and a `Seeding` run has no turn for `hold` to stop:

- **Under `hold`, the room was judged at the ask and at the intake** (above), so the
  service reads every line of the run whether or not the catcher takes one, and the
  install finishes. A `hold` sent inside the run stops none of its writes, and the
  coordinator loop takes it on a reader of its own while the entries are written. An
  empty buffer at the default ceiling of 64 MiB has room for any install of at most
  56623104 bytes, 54 MiB. A larger one may need more, up to 77594624 bytes, and where
  the room is short it is refused `buffer_short` before it starts.
- **What can still end in the new state and a short record, after a refusal or a
  close**, is a run that took its save point and then lost lines, by a stop or a starved
  machine, and an install in one frame, whose room nothing judges. `weaver-admin-Spec`
  section 4.1 states each (its trace, item 5).
- **Under `mark_gap`** the lines that do not fit are dropped and counted by a `gap`
  (section 8.5.1), and the install finishes. The record then does not hold those
  entries.

**A pressure `fault` in the run is no alarm.** A series of more than 768 entries may
cross the recorder's high-water mark. The run reads its queue once, at its leave, and
authors at most one `fault`, naming `RecorderCommitPressure`, where the queue is past
the mark there. It says that the queue was deep, and no line is lost by it
(`weaver-admin-Spec` section 4.1). Weaver Web keeps the line and raises nothing for it
in a `Seeding` run.

So under either setting Weaver Web takes lines while an install runs, and before it asks
it makes the room the ask will need (above). A catcher that holds every line of the run
can compute the entries' digest from the run's turnless `state.write` lines in their
order, and compare it with the answer's.

**An older service.** A service below version 12 refuses a version 12 opening
`version_unknown`, naming the versions it speaks, as section 8.2 states for every
newer opening. The connector then opens at the highest of them, where
`install_series` is `ask_unknown`. A library does not fit such a service's one frame:
the remedy is the appliance's update, never a series cut into several
`install_state` asks, since each of those replaces all of state.

**What does not change.**

- The prompt's own bounds (section 8.12).
- That an install is answered only while the agent is down (section 4.1's
  `install-state` column), and replaces all of state (section 8.16).
- The `Seeding` run and its containment (`weaver-admin-Spec` sections 6 and 6.1).
- Who may ask: the connector's account alone opens a control connection (section
  8.1), the grant of `install-state` is read in the request, and an operator's rule
  grants it and an observer's does not (section 8.16).
- Every rule for an entry, a table's rows and a table's parts, and every check of
  the rows (sections 8.14 and 8.16).
- `install_prompt`, `seed_state`, `install_state` and `install_tables`, each in its
  one frame.

**The grants.** Version 12's list is version 11's twenty-three. `install_series`
reads the grant of `install-state`.

**The record.** `install-state` appends the `admin.log` line it appends for a
one-frame install, naming the prompt's sha256 and byte count, the save point, and the
entries' count and digest, and the series' frames and bytes. The published manifest
line names the entries' count and digest as before (`weaver-admin-Spec` section 4).
The service's own log keeps the principal.

**The transcript gains these lines** (section 8.10) in the code act that builds version
12: the version 12 control opening and its `open`, a `grants` answer at version 12, a
granted `install_series` of three frames answered `started`, three `fed` lines and a
`ran` carrying `StateInstalled`, one answered before its first `fed` by a `ran` carrying
`PromptRefused` naming `bound` and closed, one refused `buffer_short`, one refused at
its intake by a `ran` carrying `DescriptorsUnusable`, a `trace_full` that changes
`on_full` refused `busy` between a series' intake and its run's `end`, a series whose
second frame's line names `n` 3, refused `ask_malformed` and closed, and an
`install_series` on a version 11 connection refused `ask_unknown`. The opening refused
`version_unknown` stays at version 12 until that act, and then moves to version 15.

**Not opened by version 12:** an install past 67108864 bytes; a series resumed where
it was cut; an install of one table alone that keeps the rest of state, a library's
documents table among them, `install_tables` carrying the nine alone (section 8.18);
a series for `install_tables`; the entries' digest in `save_points`; a read-back of
the entries; and an install of a running agent.

### 8.21 A replay, and playing on (version 13)

**Version 13 adds one control ask, `replay`**, on the operator's rulings of 2026-10-04
(WeaverAgent issue 84) and 2026-12-30: a finished run, or its first turns, is generated
again by the agent that made it, each token compared with the recorded one, and the
result is a second trace. The first trace is never changed: nothing on the agent's
machine holds it. The ask runs one new root line, `weaver-admin replay <agent>`, the
grants' twenty-fourth. **The sending half is built from this section alone**, and the
stream's lines from `weaver-analysis-state-contract` section 2.

**A service may speak version 13 before it speaks version 12.** It then refuses a
version 12 opening `version_unknown`, naming the versions it speaks, and answers
`install_series` on a version 13 connection `ask_unknown`. A sender reads the versions
named, as section 8.2 has it, and never takes a version to hold every lower one's asks.

**Words.** The **source** is the run that is replayed. The **cut** is the last turn that
is fed. The **stream** is what `weaver-analysis preload <trace>... - --diagnostic
--through <run>:<turn> --as <session>` writes: an opener, the source's elected events up
to the cut, and the seal, one JSON object on each line. A **frame** is section 8.20's: a
piece of the stream's bytes, cut anywhere, that crosses the socket at once.

**The ask's line:**

```json
{"replay":{"source":{"session":"s-a1","run":"2026-12-30T04:19:02.113Z-a1-0123456789abcdef","through":1},"session":"s-a1.replay-1","go_on":null,"elect":{"readout":false,"surprisal":false,"field":null},"frames":1,"bytes":334,"sha256":"200ce8d2c204f1b15856a0be04490573de0af46a18b244d67733338c8d04badc","principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
```

| Member | What it may hold | What it is used for |
| --- | --- | --- |
| `source.session` | a string of 1 to 512 bytes as JSON spells it, with no control character | written on the trace, as the name of the source's session |
| `source.run` | a string of 1 to 128 printable ASCII bytes that does not end in `-play-on` (section 8.21.1) | compared with the stream's runs, and written on the trace |
| `source.through` | an integer from 1 to 9007199254740991, the cut's number, the `N` of `t-N` | compared with the stream's last turn, and written on the trace |
| `session` | as `source.session`, and another name than it | the name that the stream stands under, compared with the opener's, and the second trace's own session |
| `go_on` | `null`, or the object of section 8.21.1 | `null` is the replay alone. The object is playing on |
| `elect.readout` | `true` or `false` | whether the model's inner values are written on the second trace (`weaver-diagnostic-Spec` section 3) |
| `elect.surprisal` | `true` or `false` | whether each token's surprisal is written there |
| `elect.field` | `null`, or the depth, in the range that `weaver-types-Spec` section 2 gives the declaration's own | how many candidates of each draw are written there |
| `frames` | an integer from 1 to 256 | the number of frames |
| `bytes` | an integer from 1 to 67108864 | the sum of the frames' lengths |
| `sha256` | 64 lowercase hex digits | the digest of all the frames' bytes in order |
| `principal` | section 8.4's | a claim for the record |

A line of another shape, with a value out of its range, with any other member, or naming
a member twice in any object, is refused `ask_malformed`, and the connection is closed.
The line is at most 4096 bytes, as every line.

**Nothing of the ask becomes a path or an argument.** The root line is fixed, and what
the caller chose is data on its standard input, as the save point's name is for
`restore` (section 8.12). The root program judges the three members of `source` and
`session` as the table says, writes them on the trace and in `admin.log` as JSON strings
and an integer, and does nothing else with them. No file, folder, socket or account is
named by them. `elect` sets three switches of this one run. The model, the cards, the
bounds and every folder come from the agent's own declaration and root. The stream is
handed to the worker, under the agent's own account, in a sealed memory file, and is
written to no disk.

**The sender gives the new session's name**, since the stream carries it in its opener
and in every line, and is made before the ask. The root program refuses a stream that
stands under another.

**How the ask crosses the link** from Weaver Web to admin-con is `weaver-link-Spec`
section 5. admin-con holds the whole stream before it asks the service.

**The exchange** is section 8.20's, from its step 2 on, with these differences: the verb
is `replay`, the frames are cut anywhere and not between entries, a frame's bytes are
not JSON of their own, and `buffer_short` is not judged, since a replay's trace is not
bounded by what was sent. Under `hold` a full buffer makes the replay wait, as it makes
a turn wait (section 8.5.2). Every bound of time and size on a frame, its line and the
series is section 8.20's.

**What the service writes to the root program** is one line, then each frame's line and
its bytes, and then the end of input:

```text
{"form":"replay","source":{"session":"s-a1","run":"<run>","through":1},"session":"s-a1.replay-1","go_on":null,"elect":{"readout":false,"surprisal":false,"field":null},"frames":1,"bytes":334,"sha256":"<64 hex>"}
{"length":334,"sha256":"<64 hex>","frame":1}
<334 bytes>
```

An operator at a root shell replays a run by writing the same bytes to the same line's
standard input.

**The stream of the example** is these three lines, each with its newline, 334 bytes in
all, and the ask's `sha256` is theirs. It shows the spelling and is too short to replay:

```json
{"session":"s-a1.replay-1","election":{"all_kinds":false,"keys":[{"kind":"message.user","paths":["role","content"]}]}}
{"envelope":{"session":"s-a1.replay-1","run":"2026-12-30T04:19:02.113Z-a1-0123456789abcdef","turn":"t-1","kind":"message.user","sequence":"6"},"pairs":{"content":[{"type":"text","text":"Hello."}],"role":"user"}}
{}
```

**`bytes` counts the stream as sent**, each line with its newline and the frames' own
lines not among them. That is the one bound on a replay's size: once this section is
built no answer of the state member's stands between, and `ReplayAnswerPastBound` goes.

**What the root program judges before it takes a lock**, in this order, the first fault
being the answer: the first line's shape, each frame's line, length and digest, the
whole's count of bytes and digest, that the bytes are UTF-8, that the stream is an
opener, events and one seal with nothing after it, that every line stands under
`session`, that every event is of `source.run` but the prompt's (below), that none is
past the cut, and that the cut's own turn is there with a `model.request`. A turn that
the loop refused before it asked the model holds none, and no replay ends at it.

**Then it takes the agent's locks and holds the record to the declaration**, which may
have changed since the source ran: the model's name, which each `model.measurement`
carries, and the context's size, which each `model.output` carries as `capacity`. Where
either differs it refuses `ReplayRefused` naming `model` or `context`, and nothing was
started.

**The weights and the engine are judged a step later, by the worker**, since only the
process that has read the weights knows their hash, and only the engine that was loaded
names itself. The first answer of the card's process carries both, and a difference ends
the replay before a token of it is judged, with an `outcome` that names the two. The
engine is held by its name, its version and its commit. **An engine built again from the
same commit is not refused**, though its files have other digests: both traces carry
those, and a reader that shows a difference between the tokens says beside it whether
they are the same.

**The stream's election names these beside what `weaver-analysis-Spec` section 3
lists**, and an opener that names fewer is refused naming `stream`, since a member that
was never asked for cannot be told from one that the record lacks:

| Kind | Member | What it is for |
| --- | --- | --- |
| `model.output` | `capacity` | the context's size |
| `model.measurement` | `engine.backend`, `engine.build.ggml_version`, `engine.build.ggml_commit` | the engine. A record that names none, an older one, is replayed and its engine not judged |
| `loop.ask` | `ask` | what a loop did after it cleared the context: a loop that asked for no recall owes none, and its run is replayed as it was |

**One kind of line of another run passes, and no other: the prompt's.** A chat's prompt
stands in the run that installed it, so the stream carries that run's `message.system`
lines that belong to no turn, under their own run's name (`diagnostic-replay-loop`
section 2). Every other line of another run is refused naming `stream`.

**The answer** comes once the model is loaded and the worker holds the stream, under the
load's bound. `ran` at exit 0 carries:

```json
{"kind":"replaying","run":"<the new run>","session":"s-a1.replay-1","source":{"session":"s-a1","run":"<run>","through":1},"turns":1}
```

**It does not say how the replay ends.** The replay runs on after it, and may take as
long as the source took to generate. Whoever waits reads `show`, or the second trace.

**`show` gains the member `replay`** while a replay's run stands, on every version,
beside the members it has:

```json
{"kind":"state","state":"active","replay":{"session":"s-a1.replay-1","source":{"session":"s-a1","run":"<run>","through":1},"turns":40,"done":17,"outcome":null}}
```

- `session` is the ask's, the second trace's own. A sender whose connection closed
  before the answer finds its replay by it. A playing on stands under the source's
  session (section 8.21.1), and is found by `source` here and by `run` of `load`.
- `turns` is the number of turns to feed, and `done` the number fed whole. A turn before
  the cut that holds no `model.request` never reached the model: its lines cross, and
  neither number counts it.
- `state` is `active` while turns are fed and `idle` after. The run stands until
  `unload` or `force-unload` ends it.
- `outcome` is `null` until the replay ends, and then one of these:

| `outcome` | It means |
| --- | --- |
| `{"kind":"certified"}` | every recorded token came out again, up to the cut |
| `{"kind":"diverged","divergence":{...}}` | one did not. `divergence` is `replay.closed`'s, and names the first |
| `{"kind":"abandoned","reason":{...}}` | it did not start or could not go on. `reason` is `replay.closed`'s. **Weights or an engine that are not the source's are told here** and never as a divergence |
| `{"kind":"stopped"}` | an `unload`, a `stop` or a fault ended it before its end, and the trace holds no `replay.closed` |

**The second trace** crosses the feed as every run's does (section 8.5), and is a run of
its own:

- **Its run's name ends in `-replay`**, after the instant, the agent and the random part
  that every run's name has. Every line of a trace carries the run's name, so a single
  line cut out of it says what it is. **The whole name is at most 128 characters**, the
  bound of `source.run` above. Its other parts take 49, so an agent whose name passes 79
  characters is refused `ConfigInvalid` naming no field. The accounts that
  `create-agent.sh` makes hold a name far below that.
- **`replay.identity` names the source**: beside `replayed_session`, which is the
  source's session, it carries `replayed_run`, `through` and `fed_sha256`, the ask's
  `sha256`.
- **Its `model.output` is the recorded text, also after a difference**: the model is fed
  the recorded token whatever it chose. No reader may take that text for a second
  answer. What the model chose instead is in `replay.closed`, for the first difference:
  `recorded` and `recomputed`, the tokens' numbers, and beside each its text,
  `recorded_text` and `recomputed_text`, absent where the token's bytes are no text
  alone.
- `weaver-diagnostic-Spec` states its other kinds.

**What stands after.** A replay leaves the agent as it was. The run takes no save point,
publishes none, keeps no changes file and lands none, and writes neither the marker nor
`conversations`. So the next `load` opens the state that it would have opened had there
been no replay, also where the run before had died and its last changes still wait to be
landed. **`replay` is answered only while the agent is down** (S0 and S0d of section
4.1). It refuses `AgentRunning` and `InvocationInFlight` wherever `install-state` does.
Unlike `install-state`, it publishes nothing that an ended run left. While it stands,
the state is S2 at rest or S3 feeding, `save-point` is refused `OutOfOrder`, and there
is no gate.

| When it is cut or refused | What stands |
| --- | --- |
| The sender stops, or a frame is late or wrong | the service ends the root program's input. The root program refuses `ReplayRefused` naming `frame` before it takes a lock. Nothing was started |
| The service stops before the last frame | the same, by the end of the input |
| The root program refuses the stream | nothing was started, and no trace |
| The load is refused, by the model, a card or a bound | the load's own refusal, after its rollback. The agent is down, as it was. The feed may hold the refused run |
| The connection closes after the last `fed` | the run goes on (section 8.4). `show` and `run` tell what became of it |
| The worker dies, the service stops or the machine loses power while turns are fed | the replay is lost, and its trace has no `replay.closed`. The agent's state was not in it |

**The refusals.** The service's are section 8.20's but `buffer_short`. The root
program's travel in `ran` at exit 1:

| The sender reads | It means | The sender |
| --- | --- | --- |
| `{"kind":"replay_refused","cause":"frame"}` | the input is not the one that its first line named: a frame's line, a frame missing, the count, or an input cut or late | sends the whole again once |
| the same, `digest` | a frame, or the whole, does not digest to its `sha256` | computes the digests again |
| the same, `encoding` | bytes that are not UTF-8 | has a defect |
| the same, `input` | the first line is out of its shape or its ranges | has a defect |
| the same, `stream` | not an opener, events and one seal, or a line under another session, or an event of another run that is not its prompt, or one past the cut, or no `model.request` in the cut's turn. `stderr` names the line, the column and the kind of the fault, and never a value of the stream | makes the stream again |
| the same, `model` or `context` | the declaration names another model than the record, or another size of the context. The refusal carries both, `recorded` and `declared` | shows both. The declaration is the operator's to change |
| the same, `go_on` | `go_on` is out of its shape, does not fit the source, or asks what is not built, such as `tools` `on` (section 8.21.1). `stderr` names the member | shows it. The replay alone is still possible |
| `AgentRunning` | a run stands | asks the person first, unloads, and asks again |
| `InvocationInFlight` | another command holds the agent | asks again once it ends |
| `ConfigInvalid` naming `spu-instruction.consults` | the declaration names a further model, and an agent that has one is not replayed yet. No model was loaded | says so, and offers no replay for this agent |
| a load's refusal | as section 5 has it | shows it |

**The grant.** Version 13's list is version 11's twenty-three and `replay`. An
operator's rule grants it, and an observer's does not: it takes the agent's cards, and
it is answered only once the agent is down.

**The record.** `replay` appends its `admin.log` line, naming the source, the cut, the
stream's bytes and digest, and the new run. It holds nothing of what was said. The
service's own log keeps the principal.

**Weaver Web asks the person before it unloads an agent for a replay**, and says that
the conversation in progress ends. It offers the `load` again after. That is Weaver
Web's, and the service neither knows nor checks it.

#### 8.21.1 Playing on

On the operator's rulings of 2026-12-30.

**What it is.** The agent is loaded with its state as it was after the cut, the model is
fed the source's own tokens up to the cut, and the gate then opens. The next message is
turn `through` + 1 of a run of its own. **It is a serving run**, with the agent's loop,
its gate and the trace of a serving run, and not the diagnostic mode carried on.

**The member:**

```json
"go_on":{"tools":"off","change":{"at":2,"what":"message","from_sha256":"<64 hex>"},"state":{"save_point":"<64 hex>","bytes":120331,"sha256":"<64 hex>"}}
```

- **`tools`** is `off`, on the operator's word of 2026-12-30, which he expects to
  change. `on` is a word of this contract too, and is refused `ReplayRefused` naming
  `go_on` until its act. **No rule of this section rests on tools being absent.** The
  second trace says `off`, since with tools the model might have answered otherwise.
- **`change`** says what is not the source's: `at` is the turn, `through` + 1, `what` is
  `message`, and `from_sha256` is the digest of the source's own message of that turn,
  its text's UTF-8 bytes as typed, without the time given with it. **`change` is always
  an object**, and `from_sha256` alone is `null`: where the source has no later turn, and
  where its next turn is Loop 0's own, the one that an unload in order opens, since no
  person wrote that turn's message. A sender that cannot read the source's message has
  no digest to give and asks for no playing on, so a `change` without the member is
  refused as every shape that is not this one is.
- **`state`** names the save point that the source's run opened on, by the digest in the
  `lineage` of its `load` event, and a second stream, the state's (below). That stream
  follows the first one's seal in the same frames. `bytes` and `sha256` here are its
  own, and the ask's count both.

**The session is the source's own.** The agent's state is found by it, so the lines of
playing on stand under `source.session`, which is what `Replaying` answers as its
`session` here. The ask's `session` names the first stream alone.

**A run that itself played on is no source**, for a playing on or for a replay alone, in
the first version. Its trace holds only the turns after the cut, so the model would be
fed a conversation without its beginning. Its run's name ends in `-play-on`, and an ask
that names such a run is out of the table's range: `ask_malformed` on the socket, and
`ReplayRefused` naming `input` at a root shell. The name is the sure sign: an agent's own
run ends in sixteen hexadecimal digits, whatever the agent is called.

**The state at the cut is the save point, and over it the lines that the run then
landed, up to the cut.** The second stream is those lines: an opener under
`source.session` with the rule for state that the source's `load` recorded, the lines,
and the seal. They are the lines after that save point's position and not the whole way
from an empty store, which would land them twice. Where the source's `load` itself
landed the changes of a run that had died, that run's lines after the save point come
first, as far as `changes` of that `load` says.

**A line of the trace is enough for a row of a declared table.** After a crash the state
member lands its changes file, which holds the lines that the recorder's tee brought,
and the tee's line is the trace's line with members left out and none added or changed.
So the second stream, made by the same rule, is that file's content again, and the same
code lands it, in a store that stands on the agent's laid schema: rows that a tool or a
loop added, changed or removed, and rows that the operator's rules copied. Measured on
2026-12-30 on the trace of a run that had been killed: the lines gave the same count and
the same last number as the changes that the agent's next load had landed, and all its
notes stood as rows. **Three things are needed for it:**

- **The whole rule, `carried` among it.** The rule on a `load` has three members,
  `all_kinds`, `keys` and `carried`, and a line may have `carried` and `elided` beside
  its `pairs` (`weaver-trace-Spec` section 11). A sender that leaves `carried` out fills
  short the tables that the operator's rules fill. The stream ends with the close of the
  cut's turn, so a line after it is not in state: Chat's table `exchange` has no row for
  the end of the last kept reply, and answers it as not known.
- **The laid schema that the run had.** The state member refuses a save point of another
  schema, as at every load, so a playing on after the schema changed is refused. The
  trace names the schema by its digest and does not hold it.
- **A run whose state lost nothing.** Where the tee had stopped before the cut, which
  the trace says, the state held less than the trace, and the source is refused
  `ReplayRefused` naming `go_on`.

**The state member's own preload door is the wrong way in for this**: a diagnostic state
member stands on no laid schema and has no declared table. These lines reach a serving
one, from the worker, before the gate opens.

**`change` has room for more than a message.** To change the model's own output at the
cut, or a part of what it was fed, `what` gains a word, such as `output` or `context`,
and the changed text crosses as one more JSON line after the last stream's seal, counted
in the ask's `bytes` and `sha256` and named in `change` by its own digest. `at` then
names the turn that is changed, which may be the cut itself. So a change of another kind
needs no new root line, no new ask and no new grant: a program that does not know the
word refuses it naming `go_on`. None of these is built with the first.

**The feeding is certified.** Where one recorded token does not come out again, the gate
does not open, and `show` tells it as a replay's `outcome`. Where all do, `outcome` is
`certified` and the agent serves. Where all do and the gate or the loop then does not
stand, the second trace has `replay.fed` with `certified` and the refusal after it, and
`show` says `stopped`, since nothing serves.

**The turns that were fed are not written as turns of the second trace.** The model did
no new work in them, and a page shows them from the first trace. One line says that they
were fed, the kind `replay.fed`: `run`, `through`, the count of `turns` and of `tokens`,
`sha256` of the first stream, and `outcome`, spelled as `replay.closed` spells it. The
first turn of the second trace is `through` + 1.

**What its `load` names.** `lineage` is the save point, as in every load, with
`built_from` in it: `parent`, the source's session, `run` and `through`. `changes` names
the state that is really held, as after a crash: `run` and `sequence` are the source's
run and the last line landed at the close of the cut, and `count` the lines landed. A
reader that follows a `load` back takes `changes` before `lineage`, so turns 1 to
`through` are in what it rebuilds. **A `load` with `built_from` takes nothing over from
the run it names**: that run's later turns are neither lost nor continued by it.
**`built_from` means a play-on and nothing else**, so a reader takes such a `load` as no
part of the agent's own line of runs.

**What the second trace says was changed.** The run's name ends in `-play-on`, and is at
most 128 characters, as a replay's is.
`replay.fed` carries `tools`. The changed message arrives after it, so a line of its own
follows the first new turn's `turn.started`, the kind `replay.changed`: `at`, `what`,
`from_sha256`, and `to_sha256`, the digest of what came instead. **Both digests are of
the line as typed**, without the time that the agent is given with it, since the present
time alone would else make an unchanged line a changed one. **They are equal where
nothing was changed.** Where the ask's `from_sha256` was `null` there is no such line. A
changed message is another run, and nothing claims that its
answer is the source's.

**The proof is an unchanged message.** The draw hangs on the declared seed, the turn's
name and the round, and all three are the source's, so the source's own message at
`through` + 1 gives the source's own answer, token for token. **Where a message carries
the time that the agent is given with it, the proof feeds the recorded time and not the
present one.** A changed message carries the present time. **Today no message is given a
time, so nothing is fed for it.** The model gets the line as typed, which is
`message.user`'s `content`, and the text that it was really fed is `model.request`'s
`rendered`. An envelope's `wall_ms` is the time at which a line was written and was never
fed. The act that gives a message its time writes it as a member of `message.user`, and
names that member here.

**The save point must still stand.** It is the one save point that a playing on needs,
and the page can name it before the cut is chosen: the `sha256` that `save_points`
answers (section 8.12) equals the digest in the `lineage` of the source's `load`. Admin
keeps the newest few and the marked ones (section 8.22), so Weaver Web offers to mark
that one while it stands. One that is gone is refused `NoSavePoint`, and the replay
alone is still possible. A source that opened on no save point is refused
`ReplayRefused` naming
`go_on`.

**What does not come back.** Files and the world are as they are now and not as at the
cut. What a loop held in its own variables between two turns is on no trace. Weaver Web
says the first on the page.

**It leaves no state behind.** As a replay, it takes no save point and keeps no changes
file, so the agent's own line of save points goes on from where it was, and the next
`load` opens there.

**The transcript gains these lines** (section 8.10) in the code act that builds the
replay: the version 13 control opening and its `open`, a `grants` answer at version 13,
a granted `replay` of two frames answered `started`, two `fed` lines and a `ran`
carrying `Replaying`, a `show` at `done` 0 and one at its `outcome`, one refused
`stream`, one refused `go_on` for `tools` `on`, one refused `AgentRunning`, and a
`replay` on a version 11 connection refused `ask_unknown`.

**Not opened by version 13:** a replay on another agent or another model than the
source's; two replays of one agent at once; a replay past 67108864 bytes; tools in a
playing on; a change other than the next message; and keeping what a playing on did as
the agent's state.

### 8.22 The save points kept (version 14)

**Version 14 adds one control ask, `keep_save_points`**, on the operator's approval of
2026-12-29. An agent keeps its newest save points, ten where nobody said another number,
and beside them every one that is marked. The ask sets the number, marks a save point,
or lifts a mark. It runs one new root line, `weaver-admin keep-save-points <agent>`, the
grants' twenty-fifth.

**A person marks one to go back to later. Weaver Web marks one that a pack of old traces
ends at**, or one that a talk to be played on opened on. Either is restored as any other
one is (section 8.12).

**The ask's line holds one of three members, and the principal:**

```json
{"keep_save_points":{"keep":10,"principal":{"kind":"server"}}}
{"keep_save_points":{"mark":{"save_point":"<sha256>","owner":"person"},"principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
{"keep_save_points":{"unmark":{"save_point":"<sha256>","owner":"tp-0123456789abcdef"},"principal":{"kind":"server"}}}
```

| Member | What it may hold |
| --- | --- |
| `keep` | an integer from 1 to 1000, the number of save points to keep |
| `mark`, `unmark` | an object of `save_point` and `owner`, and nothing else |
| `save_point` | 64 lowercase hex digits, the `sha256` that `save_points` answers |
| `owner` | `person`, or a pack's number, `tp-` and 16 lowercase hex digits |

A line of another shape, with none or more than one of the three, with a value out of
its range, or naming a member twice, is refused `ask_malformed`, and the connection is
closed. On a connection below version 14 the ask is `ask_unknown` and the connection
stands. A caller that meets either `ask_unknown`, `version_unknown` or a grants answer
without the line reads it as "not here" and never as a fault.

**It is a verb ask by the verb `keep-save-points`**, in everything: grant, machine A,
`busy`, `started`, `ran` or `fault`. The service writes one line to the root program's
standard input, the member alone in the form above, then the end of input. **The root
program answers it whether the agent runs or not**, and refuses `InvocationInFlight`
where another invocation holds the agent's lock.

**What `ran` carries:**

- `{"kind":"save_points_kept","keep":10,"marks":[{"save_point":"<sha256>","owner":"person"}]}`
  at exit 0: the number and every mark, as they stand now. The same mark laid twice, or
  a mark lifted that does not stand, answers the same and changes nothing.
- `{"kind":"save_point_not_here","save_point":"<sha256>"}` at exit 0: the save point to
  be marked is not in the agent's list, or its file is gone or is not what the list
  says. Nothing is written.
- `{"kind":"keep_refused","cause":"count"}` at exit 1: 100 marks stand already.
- `{"kind":"keep_refused","cause":"input"}` at exit 1: the root program read another
  line than the three. The service sends none such.
- Any other refusal at exit 1, as `agent_running` is for other verbs. One naming
  `save-points.kept` says that the agent's file of marks does not read: the marks are
  not known, so nothing is removed until an operator mends it.

**`save_points` names both** (section 8.12): `keep` in the object, and in each line
`marks`, the owners that marked it. Both are there on every version of the connection,
and an older root program leaves both out.

**What is removed, and when.** The ask removes nothing. A smaller number, or a lifted
mark, takes effect at the end of the next clean unload:

| What happens | What is removed |
| --- | --- |
| an `unload` that ends with `Unloaded`, its own save point published and read back | the save points past the newest `keep`, the oldest first, each named in one line of `admin.log` |
| an `unload` that took no save point, a forced one, one that joined a force, or one whose save point was not published | nothing |
| the unload of a replay, or of a playing on (section 8.21) | nothing: it takes no save point |
| a `save-point` on demand, an install, a `restore`, a `load`, and this ask | nothing |
| a crash, then a `load` | nothing |
| an unload cut short while it removes | the files removed until then. Their lines may stand in the list with `loadable` naming why not, until the next clean unload drops them |

**What is never removed:**

- a marked one, by whoever marked it, until its last mark is lifted;
- the one that the next `load` restores;
- one that a run stands on: nothing is removed while a run stands.

**What counts toward the number.** A save point counts where its file stands and no mark
names it. **A load after which nothing was done costs none of the ten**: the save point
of its unload counts with the one that it loaded, as one, and all the files of one that
is counted stay, since a run may name any of them. The worker says so in its report
(`weaver-admin-coordinator-contract` section 3), and where it says nothing the save
point counts for itself, so a mistake keeps one too many. Where the one that it loaded
is marked, it is not counted, as that one is not.

**An old talk can be played on while its save point stands** (section 8.21.1). A replay
alone, and the reading of an old talk, need none. **An agent that holds more than `keep`
save points when it first runs this version loses the older ones at the end of its first
clean unload.**

**The marks and the number, by state:**

| State | `keep` | `mark` | `unmark` | a clean unload ends |
| --- | --- | --- | --- | --- |
| no file: ten, and no mark | the file is written with the number | the file is written with the mark, or `save_point_not_here` | answers ten and no mark, and writes nothing | removes past the newest ten |
| the file stands, fewer than 100 marks | the number is replaced | the mark is added, or `save_point_not_here` | the mark is lifted | removes past the newest `keep`, no marked one |
| the file stands with 100 marks | the number is replaced | `keep_refused` `count`, but for a mark that stands already | the mark is lifted | as above |
| the file does not read | refused | refused | refused | removes nothing, and one line of `admin.log` says so |

**The transcript gains these lines** (section 8.10): the ask on a version 13 connection
refused `ask_unknown`; the version 14 control opening and its `open`; a `grants` answer
at version 14; the number set, a mark laid, one answered `save_point_not_here`, one
refused `count` and a mark lifted, each answered `started` and `ran`; a `save_points`
answer with `keep` and `marks`; and a number out of its range refused `ask_malformed`.

**Not opened by version 14:** a save point removed by its name; a save point's bytes; a
number of days in place of a number of save points; a bound on the bytes that they take;
and a second rule for many save points that count as one.

### 8.23 A fork in the loaded agent (version 15)

**Version 15 adds two control asks, `fork` and `end_fork`, and a second feed**, on the
operator's approval of 2026-12-31. A person goes back to an earlier turn and talks on
from there, while the agent stays loaded. The model stays on its card. **Nothing that is
said in the fork reaches the agent's real state**, and at the fork's end the real talk
goes on.

**Words.** The **real run** is the one that stood when the fork was asked for. The
**side run** is the fork's. **Source**, **cut** and **stream** are section 8.21's. The
**second set** is the side run's own tables in the state member (`weaver-state-Spec`
section 3.3).

**A fork is a playing on** (section 8.21.1) in everything that this section does not say
otherwise: the feeding is certified, tools are `off`, `change` names the next message,
and the side run's name ends in `-play-on`.

**The ask is `replay`'s line under the name `fork`**, with `go_on` always an object, and
`go_on.state` one of two:

| `go_on.state` | Where the tables at the cut come from | When |
| --- | --- | --- |
| `{"from":"member"}` | the member's own save point and changes file, up to the end of the cut's turn | the source is the real run, and the cut is not before its last save point |
| the object of section 8.21.1 | the save point that it names, and the lines of the second stream | every other cut |

**A talk that is still open can be forked** at any turn that has closed. The member
holds the messages and not the tokens, so the first stream is sent there too. Each token
of it is compared, so a wrong one keeps the talk from being served.

**The caller chooses the form.** The trace shows it where the real run's last save point
stands. A cut that the member's file does not reach is refused naming `cut`, and nothing
switches to the other form by itself.

**`end_fork` holds the principal alone:**

```json
{"end_fork":{"principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}
```

Both are verb asks, by the verbs `fork` and `end-fork`: grant, machine A, `busy`,
`started`, `ran` or `fault`. The grants' twenty-sixth and twenty-seventh are
`weaver-admin fork <agent>` and `weaver-admin end-fork <agent>`. An operator's rule
grants both, and an observer's grants neither. Below version 15 each is `ask_unknown`.

**What a fork needs before it begins.** Each is judged while the real talk still stands
whole, in this order:

| Needed | Else |
| --- | --- |
| the ask, its frames and its streams judge as section 8.21 has it | `fork_refused` with that section's cause |
| a side connection of this agent stands (section 8.5.6) | the service refuses `side_feed_closed` before it runs the root line |
| a run stands that serves, and no fork stands in it | `OutOfOrder` |
| the declaration names no further model, since nothing feeds one again | `ConfigInvalid` naming `spu-instruction.consults` |
| no turn runs, and none is held | `ActivityNotAtRest`: the caller waits, or sends `stop` first |
| the real run's changes file is being written | `fork_refused` naming `changes` |
| a save point stands: the one that the ask names, or the one that the member's file follows | `NoSavePoint` |
| the member's file reaches the cut, where the ask names the member | `fork_refused` naming `cut` |
| the machine has room | `fork_refused` naming `memory`, with `needed` and `free` in bytes |
| every line of the last side run is `taken` (section 8.5.3) | the service answers `busy`, which names no `run`, before it runs the root line |

**The room is judged roughly, and only a clear lack refuses.** `needed` is three times
the save point's bytes and once those of the lines over it, since the member holds up to
three copies for a moment. `free` is the machine's available memory and its free swap.

**A fork needs a save point in both forms**, as a playing on does. An agent that never
had one, since no state was installed and nothing was yet unloaded, has one after its
first clean unload.

**No save point is taken before a fork.** It would end the changes file that the fork is
made from, and that file already covers the real talk through a crash.

**The answer** comes when the model's new context stands, and the feeding goes on after
it. `ran` at exit 0 carries:

```json
{"kind":"forking","run":"<the side run>","beside":"<the real run>","source":{"session":"s-a1","run":"<run>","through":12},"turns":12}
```

**`show` gains the member `fork`** on every version while one stands: `run`, `source`,
`turns`, `done` and `outcome`, as `replay` has them.

**`end_fork` answers** once the real run serves again:

```json
{"kind":"fork_ended","run":"<the side run>","outcome":{"kind":"certified"},"lost":0}
```

- `outcome` is the feeding's, `stopped` where it had not ended. The trace knows one word
  more, `context_kept`, for a fork that failed before the real run lost anything. Such a
  fork was refused and has no end to answer.
- **`lost` is how many lines of the side run's trace were not written**, and the real
  run's own line says the same number. A page tells the person where it is not 0.

**The end never waits for a reader.** The side run's last lines have **10 seconds** to
be written, `SIDE_DRAIN_BOUND`. Past that the rest are counted in `lost`, the side run's
`end` comes with no `unload` before it, and the real run goes on.

**While a fork stands,** each ask of the agent is answered so:

| Ask | Answer |
| --- | --- |
| a line at the gate, from any caller | while turns are fed, or where the feeding was not certified, refused with the reason `the agent stands in a fork`. Else a turn of the side run. **No caller reaches the real run**, and the page must say so. A line whose `run` is not the side run is refused (`weaver-gate-world-contract` section 2) |
| `stop` | the turn of the side run, as in any run. While turns are fed, the feeding ends as `stopped` |
| `fork`, `save-point`, `restore`, `load`, `replay` and every verb that needs the agent down | refused as in any run that serves, and `save-point` as `OutOfOrder` |
| `set-conversation` | kept, and it is the real run's. The side run does not hear it |
| `end_fork` | the end, at rest. During a turn `ActivityNotAtRest` |
| `unload` | a turn of the side run finishes first. Then the fork is cut: its set is dropped and no context is made again. The leave takes its save point from the real state and runs no wind-down turn |
| `force-unload` | the side run's turn is cut and its set dropped, no context is made again, and the forced leave goes its way from the real state |

**A leave that cut a fork says so in its answer**, by the member `fork_cut`, absent
where no fork stood:

```json
"fork_cut":{"run":"<the side run>","lost":0}
```

It stands beside whatever else an `unload` or a `force-unload` answers, a refusal at the
leave's end among them, and `lost` is `end_fork`'s. **The worker says it**, so a force
that ended a worker which answered nothing can not carry it. The side feed says it then:
its run has an `end` and no `unload` before it. **A leave that the worker itself refuses
can not carry it either**: `SavePointNotTaken` comes back in the worker's own words, the
fork is cut all the same, and the agent stands in the real run. The trace says it, and
`show` names no fork from then on.

**A leave of an agent that stands in a fork may take 10 seconds longer** than one of an
agent that does not, since the side run's last lines are written within it
(`SIDE_DRAIN_BOUND`), and admin waits that much longer before it takes the worker for
dead.

`weaver-coordinator-Spec` section 6.3 holds the states, and what each death does.

**A page's messages name their run.** A fork can end with nobody asking for it: its
trace can no longer be written, or somebody unloads the agent and loads it again. A page
that still shows the fork would then send its next words into the real talk. So a page
sends each message with `run` (`weaver-gate-world-contract` section 2), in a fork and
out of one, and shows the refusal in place of an answer.

**What the real talk is after it.** The tables are as they stood before the fork. The
model's context is a new one that holds the prompt alone, and the loop reads its last
turns back at the next message, as it does after a flush. So the next answer may differ
from the one that the old context would have given.

**What stands on the two traces.** The real run gets `fork.opened` and `fork.closed`
(`weaver-trace-Spec` section 3), and between them, once its new context stands, a
`flush` under no turn. **By that `flush` a reader knows that the turns after the fork
stand on the prompt and on what the loop read back.** It gets no other line while the
fork stands. The side run is a run of its own on the side feed, with a `run` line, a
numbering and an `end` of its own, and it shares none of them. From its first line on:

- its `load` names the save point in `lineage`, `built_from` in it, and `changes`, in
  both forms of the ask as section 8.21.1 has them, by which a reader rebuilds the right
  state;
- and `beside`, the real run whose model it uses.

**No later `load` of the agent names the side run** as the run that it came from. The
marker stays the real run's, and a side run takes no save point, keeps no changes file
and counts for nothing in `idle_since`.

**The transcript gains these lines** (section 8.10) in the act that builds it: the
version 15 control opening and its `open`; a `grants` answer at version 15; a side
connection opened, its first line and one run; a granted `fork` of each form answered
`started`, `fed` and `ran`; a `show` with `fork`; one refused `side_feed_closed`, one
`memory`, one `cut`; an `end_fork` with `lost` 0 and one with more; and a `fork` on a
version 14 connection refused `ask_unknown`.

**Not opened by version 15:** two forks at once; a fork of a fork; tools in a fork;
keeping what a fork did as the agent's state; and the exact old context after a fork.

## 9. What this document changes elsewhere

- `WeaverTools-Document-Format.md`: a party-edge category for an external principal,
  this document and `weaver-gate-world-contract` being the two instances. Owed to the
  Format's next revision.
- `weaver-admin-PRD` sections 8 and 10: the surface cites this contract and the
  operator-to-service cell closes. Landed in the same act.
- `weaver-types-PRD` section 2.3: the request and answer pair, pending the naming
  ruling, per section 7.
- `weaver-types-PRD` section 2.2, owed by the recut of 2026-08-05 and landing in the
  same act. That section rests its scoped claim about `peer-identity` and
  `authorization-predicate` on this contract being one of the pair's two consumers,
  and this contract stopped drawing them. The pair's consumers are now the gate's
  client boundary and the coordination seam, whose credential check the inversion
  gave a real subject, so the claim is re-aimed rather than weakened.
- The durable-record cut this ruling scopes landed on 2026-08-01 as its own batch:
  the program-side checksum, the manifest, the leave-time comparison, and
  record-based session resume left the corpus, `weaver-types-PRD` section 2.1
  gained `trace-sink` on this contract's demand, and what the batch left behind is
  the enter cell `weaver-admin-PRD` section 10 holds.
- The lifecycle act, 2026-10-09: `weaver-admin-Spec` section 3 holds the lifecycle
  state table, and section 4.1 here reads it from the caller's side, landing in one act
  with the admin-harness, harness-gate and gate-world contracts.
- The agent leaving systemd, 2026-10-03 (#50), landing in one act.
  `weaver-admin-systemd-contract` retires. `weaver-admin-PRD` sections 1, 2, 4, 5, 6, 7,
  8 and 10 and `weaver-admin-Spec` sections 2, 3, 6, 8, 9, 10 and 11 move to the start
  step, the run lock, the sudo rule and the trace relay. `weaver-types-Spec` section 3.1
  carries the trace door's shapes and the cause, and `weaver-coordinator-Spec` section 2
  the worker's ownership of its organs. WeaverWeb's admin-con maps its verbs to the
  granted lines and reads the trace door, toddwbucy/WeaverWeb#12, and binds its agent's
  lifetime to its own, toddwbucy/WeaverWeb#15.
- The agent's own scope, 2026-11-09 (#166), on the operator's rulings of 2026-11-07 and
  2026-11-09. `weaver-admin-Spec` sections 3, 6, 6.1 and 11, `weaver-admin-PRD` sections
  7 and 10, and sections 2, 3 and 5 here move the placement into admin's start step and
  the agent's lifetime to its own scope, landing in one act, with the measurement in
  `docs/project/admin-root-scope-measurement-2026-11-09.md`. The binding of
  toddwbucy/WeaverWeb#15 above is reversed. WeaverWeb's half (its Spec section 8's
  install paragraph, the execution-context obligation of section 2, item 1 of
  toddwbucy/WeaverWeb#46 and its PRD's Run row) is filed on toddwbucy/WeaverWeb, one
  issue per interface question, once this act merges.
- The box's two connector accounts, on the operator's rulings of 2026-11-10. Sections 0
  to 2 here, `weaver-gate-world-contract` sections 1, 2 and 8, `weaver-admin-PRD`
  section 7, `weaver-admin-Spec` sections 2, 4 and 9, `weaver-gate-Spec` section 3,
  `weaver-types-Spec` section 3.1 and `weaver-coordinator-Spec` section 6.1 replace the
  per-agent connector account with `weaver-admincon` and `weaver-gatecon`, one of each
  per box, landing in one act. WeaverWeb's half is filed on toddwbucy/WeaverWeb, one
  issue per interface question, once this act merges.
- The service's socket, on the operator's rulings of 2026-11-26 and his answer 77 (f).
  Section 8 here, and the pointer in `weaver-admin-Spec` section 2, land first, in a
  stack of documents alone, with the four exchanges of WeaverAgent issue 645. Act one's
  code stack builds the service and its socket, and moves sections 0 to 3 here,
  `weaver-admin-Spec` sections 1 (the third binary, with the manifest test that pins
  the binaries), 2, 4 (the name `admin` refused), 8 and 9, and
  `weaver-types-Spec` section 3.1's `trace-reader` to it. WeaverWeb's half, the connector asking the socket in place of
  sudo and the relay, is the other seat's, against section 8.
- The loop in and out, version 2, on the operator's words of 2026-11-29. Section 8.9
  here, with sections 2, 3, 4.1, 8.2, 8.3, 8.7, 8.8 and 8.10, `weaver-admin-Spec`
  sections 2, 3, 4 and 8, `weaver-types-Spec` sections 2 and 4, `weaver-trace-Spec` section 3 and
  `weaver-coordinator-Spec` sections 1, 2.5 and 6 land in the Python loop's act, whose code children build them.
  WeaverWeb's half, admin-con's two asks, is the other seat's, against section 8.9.
- Gate-con's enrollment, version 3, on the operator's rulings of 2026-11-25. Section 8.11
  here, with sections 2, 4.1, 8, 8.2, 8.3, 8.7, 8.8 and 8.10, `weaver-admin-Spec`
  sections 2, 3, 4, 8 and 9, and `weaver-admin-PRD` section 7.4 land in the gate-con
  act's first child, whose code children build them. Weaver Web's half is the other
  seat's, against section 8.11: admin-con's two asks, the gate plane's answer carrying
  no admin-con certificate, and gate-con's activation: a `.path` unit with `PathExists=`
  on the config, laid by Weaver Web's install, which starts gate-con's service when the
  config appears. A `ConditionPathExists=` alone is read only when a start job runs, so a
  service started at the install before an adopt skips and nothing starts it after.
- The prompt and a previous state, version 4, on the operator's ruling of 2026-12-02 and
  his answers to the survey's choices. Section 8.12 here, with sections 2, 4.1, 8, 8.2,
  8.3, 8.8 and 8.10, `weaver-admin-Spec` sections 2, 3, 4, 6 and 8,
  `weaver-admin-coordinator-contract` section 3 (the `Seeding` binding, the save point's
  `prompt`), `weaver-types-Spec` sections 2 and 4, and the B rows of the old prompt rule
  across `docs/crates/` land in the administrative path's act, docs only. The code acts
  that build them follow it. Weaver Web's half, admin-con's four asks, is the other
  seat's, against section 8.12.
- The model's check at pairing, version 5, on the operator's ruling of 2026-12-09.
  Section 8.13 here, with sections 2, 4.1, 8, 8.2, 8.3, 8.8 and 8.10, `weaver-admin-PRD`
  sections 4.3 and 7.4, `weaver-admin-Spec` sections 2, 3 and 4, and `weaver-types-Spec`
  sections 2 and 4 land in the precision act, docs only. The code acts that build them
  follow it. Weaver Web's half, admin-con's ask and the pairing's confirm, is the other
  seat's, against section 8.13.
- The widened seed, version 6, on the operator's ruling of 2026-12-10 (Prepare state).
  Section 8.14 here, with sections 8.2, 8.8 and 8.10, `weaver-admin-Spec` sections 3 and
  4, `weaver-admin-coordinator-contract` section 3, `weaver-coordinator-Spec` section 6.1,
  `weaver-trace-Spec` section 3, `weaver-state-Spec`'s `read` ask and `weaver-types-Spec`
  section 4 land in the widened seed's act, docs only. The code act that builds them
  follows it. Weaver Web's half, admin-con's ask and the Prepare state page, is the
  other seat's, against section 8.14.
- The run's time, version 7, on the operator's word of 2026-12-11. Section 8.15 here, with
  sections 8, 8.2, 8.4 and 8.10, `weaver-trace-PRD` section 3.1, `weaver-trace-Spec`
  section 3, `weaver-admin-PRD` sections 2 and 3, `weaver-admin-Spec` sections 8 and 11,
  `weaver-admin-coordinator-contract` sections 3 and 5, `weaver-coordinator-trace-contract`,
  `weaver-coordinator-Spec` section 6.1, `weaver-coordinator-loop-contract` section 6,
  `weaver-types-Spec` section 4.2 and `weaver-spu-Spec`'s carrier identity land in the admin acts' act, docs only. The code
  acts that build them follow it. Weaver Web's half, showing `elapsed_ms` and reading
  `admin.act` from the trace, is the other seat's, against section 8.15.
- The declared schema and Install state, version 8, on the operator's rulings of
  2026-12-11. Section 8.16 here, with sections 2, 4.1, 8, 8.2, 8.3, 8.7, 8.8 and 8.10,
  `weaver-admin-Spec` sections 1, 2, 3, 4, 6, 7, 8 and 9,
  `weaver-admin-coordinator-contract` sections 3, 5, 6 and 8,
  `weaver-coordinator-state-contract` section 2, `weaver-state-Spec` section 3 and
  `weaver-types-Spec` sections 2 and 4 land in the declared schema's act, docs only.
  The code acts that build them follow it. Weaver Web's half, admin-con's two asks, the
  schema file it writes, digests and keeps, and the rename of `seed_state` to
  `install_state` before the version that removes the alias, is the other seat's,
  against section 8.16.
- The held turn and the nine tables installed alone, version 9, on the operator's
  rulings of 2026-12-16 at 02:54 and 03:49 UTC, in the act of
  `state-management-spec-15`. Sections 8.17 and 8.18 here, with sections 2, 4.1, 8, 8.2,
  8.3, 8.7, 8.8 and 8.10, land in that Spec's pull request, docs only. So does the move
  of `seed`'s removal from version 9 to version 10, in sections 2, 8, 8.12, 8.14 and
  8.16 here, `weaver-admin-Spec` sections 2 and 4 and `weaver-admin-coordinator-contract`
  section 2, so version 9 carries the two asks of that Spec and no change to `seed`. The
  code act of that Spec's step 3 carries `weaver-admin-Spec` sections 2 and 4 (the three
  root lines), `weaver-admin-Spec` section 6 (`install-tables` standing a `Seeding`
  run), `weaver-admin-coordinator-contract` section 3 (the seventh exchange, the held turn's
  `turn.path` `refused` on the stop exchange's close, and the tables form's `Left`
  naming the restored prompt), section 2 there and `weaver-coordinator-Spec` section 6.1
  (section 8.18's tables form of the `Seeding` enter, with its state table, no longer
  `install-state`'s alone), `weaver-admin-Spec` section 3 (the held turn's `turn.path`
  `refused` in S3's fault cells, and `install-tables` in section 3.0's `Seeding`
  paragraph and table), the code `weaver-trace-Spec` sections 3, 5 and 11 already name
  (the hold's `turn.path` records, and the `state.clear` record a tables-form run alone
  authors, which the tee's floor carries whole whatever the election), and
  `weaver-coordinator-state-contract` section 2 and `weaver-state-Spec` section 4
  (`state.clear` carried by the tee and landed by deleting the nine tables' rows, and
  the read-back that confirms a tables-form landing as the run's own). Weaver Web's half
  is the other seat's, against sections 8.17 and 8.18: it shows a hold from the trace's
  `turn.path` `held` record, draws a release and a refuse button where the grants name
  each line, asks `held_turn`, and clears the hold as section 8.17 says, keeping the
  buttons until then, and asks `install_tables` to change the nine tables, showing a
  refusal at the run's leave as section 8.18 says.
  Section 8.19, a channel's conversation set, is version 9's twenty-second grant on
  the planning seat's answer of 2026-12-17. It lands with its code in the act's child
  that finishes version 9's grants, with sections 2, 4.1, 8.2, 8.3, 8.8 and 8.10 here,
  `weaver-admin-Spec` sections 2 and 4 (the `set-conversation` root line, the
  `conversations` file and its emptying), `weaver-admin-coordinator-contract` section 3
  (the eighth exchange) and `weaver-types-Spec` section 4.2. Weaver Web's half, asking
  `set_conversation` where the grants name the line and showing `at`, is the other
  seat's, against section 8.19.
- The trace streamed to Weaver Web, version 11, on the operator's approval of
  2026-12-17. Section 8.5 here states the feed, with sections 0 to 7, 8.1, 8.2, 8.6,
  8.7, 8.8 and 8.10. `weaver-admin-Spec` sections 0 to 10 retire the trace file, the
  trace door, the relay, its account, the trace group and `roles.toml`, and section 5
  states the intake. `weaver-admin-coordinator-contract` section 5 states the two flow
  lines, `weaver-coordinator-Spec` section 4 the hold at a turn's start, `weaver-types-Spec`
  sections 2 and 3.1 retire `trace-sink` and the door's shapes, and the trace's PRD and
  Spec state what is lost. The documents land first, in their own pull request, and the
  code follows in its own act. Weaver Web's half, the catcher, is the other seat's,
  against section 8.5.
- The install in a series, version 12, on the operator's approval of 2026-12-24. Section
  8.20 here states the ask, with sections 2, 8, 8.2, 8.3, 8.4, 8.5.2, 8.5.4, 8.7, 8.8,
  8.10, 8.16 and 8.18. `weaver-admin-Spec` section 4.1 states the root program's half,
  the bounds and the planning figures, with its sections 2, 3.0, 4, 5 and 9.
  `weaver-admin-coordinator-contract` sections 3 and 6 and `weaver-coordinator-Spec` section 6.1
  state the wider entries memfd, `weaver-coordinator-Spec` section 4 the one pressure
  reading of a `Seeding` run, `weaver-types-Spec` section 4.2 the answer
  `StateInstalled` and the refusal cause `bound`, `weaver-state-Spec` section 4 and
  `weaver-coordinator-state-contract` section 2 the nine tables in a series' first frame,
  `weaver-trace-Spec` section 3 the series' writes and its act record, and
  `state-management-spec-15` section 8 the nine tables' place in a series. The documents
  land first, in their own pull request, and the code follows in its own act. Weaver
  Web's half, the sender, is the other seat's, against section 8.20.
- The save points kept, version 14, on the operator's approval of 2026-12-29. Section
  8.22 here, with sections 2, 4.1, 8, 8.2, 8.3, 8.8, 8.10, 8.12 and 8.21,
  `weaver-admin-Spec` sections 2, 3, 4, 6, 8, 9 and 10,
  `weaver-admin-coordinator-contract` section 3 and `weaver-coordinator-Spec` section 6
  (the report's `idle_since`), `weaver-types-Spec` section 4.2 and `weaver-link-Spec`
  section 6 land with the code. Weaver Web's half, the number and the marks on its pages
  and the packs of old traces that mark one, is the other seat's, against section 8.22.
- A fork in the loaded agent, version 15, on the operator's approval of 2026-12-31.
  Sections 8.5.6 and 8.23 here, `weaver-coordinator-Spec` section 6.3 (the states),
  `weaver-admin-Spec` section 4.3, `weaver-state-Spec` section 3.3, `weaver-spu-Spec`
  section 4.2, `weaver-trace-Spec` section 3, and the coordinator loop's contracts with
  admin, the state member and the decode seam, with `weaver-gate-world-contract` section
  5. Sections 2, 4.1, 8.2, 8.3 and 8.10 here, `weaver-types-Spec` and `weaver-link-Spec`
  follow with the code. How the link marks the second feed, and the page's words, are
  Weaver Web's.
