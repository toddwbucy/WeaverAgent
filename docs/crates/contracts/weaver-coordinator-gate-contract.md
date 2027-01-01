# weaver-coordinator / weaver-gate - contract

**Status:** MERGED. In `main` and the source of truth, per the human's ruling
of 2026-08-01 that a document on `main` is merged and not a draft. This content
replaces the placeholder of 2026-07-29 at its own name, which is the consumption the
v0.6 stub ruling shapes. It governs the lifecycle half of this seam, the raise, the
quiesce and the lower, and the exchanges that carry work, per section 2.

**Date filed:** 2026-07-31
**Document ID:** `weaver-coordinator-gate-contract`
**Parent:** `weaver-agent-PRD`, invariant 5.3
**Editorial:** Per the Working Rules.
**Landing PR:** #53

---

## 0. What this document is

The agreement over the seam between the interior coordinator and the agent's mouth
and ears: what crosses it, what each crossing means, what each party may rely on, and
how it fails. It is read alongside `weaver-coordinator-PRD` and `weaver-gate-PRD`, and
none of the three is complete without the other two.

It carries no representation. The types it names have a definition site and no field
list here, the ordering it fixes is stated as a rule rather than as a state machine,
and how any of it is encoded is the Spec's.

**The seam has two initiators and there is one document for it.** Either party may open
an exchange. That is not a feature this seam happens to have, it is what makes the gate
an organ under apex section 5.4, which requires a domain and a two-initiator channel
with the coordinator loop, both properties and not either. The gate's domain is the
agent's external boundary, its job simplified by the demotion and its standing
unchanged. This is an organ channel, so sections 1 and 2 draw `weaver-organ-channel` the
way the coordination and residency contracts do, keeping only what is this seam's own.

**The gate's own direction arrived with the token workflow's act of
2026-08-02.** The lifecycle pair stays the coordinator loop's, and the gate now opens
the turn exchange that carries a client's work inward and the fault report,
the channel carrying two initiators exactly as this section anticipated. The
name records the initiator of the governed lifecycle signals and stands, per
`weaver-gate-PRD` section 6.

```graph
node: weaver-coordinator-gate-contract
kind: document

edge: party
from: weaver-coordinator-gate-contract
to: weaver-coordinator

edge: party
from: weaver-coordinator-gate-contract
to: weaver-gate

edge: draws
from: weaver-coordinator-gate-contract
to: organ-envelope

edge: draws
from: weaver-coordinator-gate-contract
to: gate-instruction

edge: draws
from: weaver-coordinator-gate-contract
to: lifecycle-refusal

edge: draws
from: weaver-coordinator-gate-contract
to: lifecycle-directive

edge: draws
from: weaver-coordinator-gate-contract
to: lifecycle-answer

edge: draws
from: weaver-coordinator-gate-contract
to: turn-frame

edge: draws
from: weaver-coordinator-gate-contract
to: fault-report
```

**The seam edge is declared by the organ and appears in `weaver-gate-PRD` section 6.**
On an organ channel the organ declares and the coordinator loop does not, per Document
Format section 4. This document names its parties and does not restate the edge.

## 1. The channel, and what is this seam's own

`weaver-organ-channel` states the elected mechanics. Four facts are this seam's.

**The creating party is the coordinator loop and the pair is unaddressable.** The
coordinator loop creates the connected pair during the enter fan-out, after the SPU has
confirmed residency, then creates the gate's process holding one end, the same act the
residency seam uses. The pair is created and inherited inside one act, with no third
process holding an end in transit.

**Possession is the authentication on this pair, and the named socket this seam
raises is the opposite case on purpose.** The interior channel has no name and no
second opener. The client socket the gate binds is named and dialable, which is why
it authenticates every connection by credential under the boundary predicate of
`weaver-gate-PRD` section 2. One seam, both of apex section 5.1's cases, each where
its argument holds.

**The channel lives exactly as long as the gate process.** It is not reconnected, not
reopened, and not shared with a second gate. A coordinator loop that observes closure
has lost the agent's reachability, not a connection to it, and section 5 says what that
means. A gate that observes closure closes its listener and exits, which is how a gate
process never outlives the interior it fronts.

**The child carries this end and the means to place each execution in its containment, and nothing
else.** At the moment the gate's process is
created the coordinator loop holds the trace sink handle, its channel to admin,
and its channel to the SPU, every one withheld from children, the received ones by the
receive
rule and the created ones from creation, per `weaver-admin-coordinator-contract` section
5 and `weaver-coordinator-spu-contract` section 1. That discipline is what keeps all of
them out of the gate's process: **the gate is given this seam's end and the means to place each execution in its containment** (#111, `weaver-admin-Spec` section 6.1 and
`weaver-coordinator-Spec` section 2.2 stating how), **and nothing else beyond them, and a build in which the gate holds a trace, coordination, or
residency handle is broken whether or not it uses one.** The gate re-establishes the
property on its own end after its final image
replacement, and makes its memory unreadable to its own principal in the same act,
per `weaver-gate-PRD` section 7.

## 2. The exchanges

Seven, and no others in this pass. Five are opened by the coordinator loop, raise,
quiesce,
lower, the tool execution as of the tool workflow's opening act of 2026-08-17, and the
save of the agent's files, and two by the gate, the turn and the fault report, which is
the two-initiator
channel carrying both directions as of the token workflow's gate act. **The
egress ruling of 2026-08-07 gave the gate a second seam toward the world**, the
agent-opened socket for registered applications, and no exchange of this seam
reaches it: the shell executes inside the gate, as of the tool boundary ruling of
2026-08-18, and shell-con, the first registered tool, is reached by the gate alone,
which dials it once for each call of `run_python` or `write_file`
(`weaver-gate-shell-con-contract` section 1). The coordinator loop opens the execution
exchange here as for the shell and never meets shell-con.

**The list of changed files.** A call of a tool of shell-con's that ran has one message
before its answer: at the continue position of the open execution, `ToolFiles`, a
string, which is the object of shell-con's `files` line as it came
(`weaver-gate-shell-con-contract` section 3). The gate judges the call's `id` and the
object's size and reads nothing else of it. The exchange then closes with the answer. A
`Refused`, an `Errored` and a call of the shell have none. **The coordinator loop writes
it to the trace as `tool.files`**, under the gate, with the call's `exchange` and before
its `tool.call.completed`, and gives it to no model. A text that is not a list of that
contract's shape with this call's `id`, and a second one of a call, are not written, and
the worker's log says so; the call goes on to its answer. One that arrives after its
execution has closed is passed by.

**Specified, not yet built:** `weaver-shell-con-amendment` takes the shell out of the
gate.

**Raise the hook.** Opened by the coordinator loop, last in the enter fan-out, carrying
the gate instruction admin supplied in the enter directive, and beside it the shell's
grant where the declaration elects the shell (#29, `weaver-types-Spec` section 2), and
the shell-con's grant where it elects `run_python` or `write_file`
(`weaver-gate-shell-con-contract` section 9), each carried unaltered by the coordinator
loop, which reads only the shell's presence and its `answer_bytes`, and shell-con's
`tools`, `clock_max_seconds` and `answer_bytes` (`weaver-coordinator-Spec` sections 5
and 6), and from the loop seam's version 7 the access rule the coordinator loop derives
(below). **Beside shell-con's grant it carries `files`**, the SHA of the list of files
to lay, absent for an empty folder and absent where no grant stands
(`weaver-shell-con-Spec` section 12.1). The gate resolves the instruction, builds the
shell's confinement where the grant is present (`weaver-gate-Spec` section 8.1), has
shell-con lay the folder where shell-con's grant is present, then binds the socket it
names, and answers ready, or it refuses. So nobody is admitted to an agent whose files
are not there. A lay that fails refuses `BoundaryUnverified`, and the gate's line on
standard error names shell-con's word. **Ready is sent only after the bind has
returned,** so the coordinator loop's own ready answer to admin rests on a bound
listener and never on a starting process. The refusal carries a reason the coordinator
loop places in the enter aggregate without translation, which is what makes
`weaver-admin-coordinator-contract` section 6's refusing-organ case one refusal rather
than a report to parse. The answer, either way, closes the exchange.

**From the loop seam's version 7 the raise carries the access rule the coordinator loop
derived**, not one the declaration names (`weaver-coordinator-loop-contract` section
2.5, `state-management-spec-15` VB-ROUTE). The coordinator loop reads `routes` from
state at load, before the raise, and the rule it hands the gate is every `uid` route's
uid and every `group` route's gid. The gate judges a peer against it with the peer's
groups as well as its uid, and refuses one no route names before reading a byte. The
rule is the routes the load read, so a restore that brings back older routes brings back
their rule. The declaration's access rule retires in the code act that lands version 7.

**The unload's half of this seam is the lifecycle state table's**, approved by the
operator on 2026-10-09 and recorded on #1, whose text is `weaver-admin-Spec` section 3;
the two exchanges below implement its graceful and forced unloads and cite their rows.

**Quiesce the hook.** Opened by the coordinator loop, the graceful leave's first step,
at the moment `weaver-coordinator-Spec` section 6, item 1, and `weaver-admin-Spec`
section 3, the graceful unload, step 2, name. The gate closes the listener, closes every
connection owed nothing, stops reading the rest, and answers `GateQuiesced`. **Every
turn frame the gate admitted precedes that answer on the channel**, the gate sending
what waited on writability before it answers, so the coordinator loop reading to
`GateQuiesced` has met every request it will ever be sent, and it answers each it had
not started with the `refused` close naming the unload while the connection still
stands, recording the refusal with `Unloading` (S4 x dialer request; I5).

**Lower the hook.** Opened by the coordinator loop, after the drain and the wind-down on
a graceful leave, or at once on a forced one. **From a quiescing gate, `GateStopped` is
sent only once every response the coordinator loop sent has been written to its
connection**, so a dialer the drain answered has its answer before the gate goes, inside
the lower bound, 10 s (`LOWER_BOUND_MS`, `weaver-coordinator-Spec` section 6), a
delivery the bound outruns being lost and not the turn (step 5). **From a raised gate,
the forced path** (the forced unload (sole)), the listener and every connection close at
once, every frame the gate admitted reaching the channel ahead of the answer so the
coordinator loop records each refused with `Unloading`, its connection closing
unanswered (I5). **Stopped is sent only after the closes have returned,** so nothing new
can arrive anywhere in the interior once the coordinator loop proceeds. **A force that
joins a leave whose gate is quiescing or draining sends `Lower` as well** (the forced
unload (joining)): the gate sends every frame it admitted and had not yet sent ahead of
its answer, the coordinator loop recording each refused with `Unloading`, writes what it
owes inside the lower bound, 10 s (`LOWER_BOUND_MS`), closes, and answers stopped (I5).
Closing the coordinator loop's end of this channel is only the escalation, where the
gate does not answer `Lower` inside the lower bound, 10 s (`LOWER_BOUND_MS`), the gate
then meeting closure per section 1. **A lowered gate's process stands until its channel
closes.** Where the agent's files are still to be saved the coordinator loop holds the
channel open past `GateStopped`, until they are saved or the run is released, so a leave
that stopped at its save point can try again.

**Save the files.** Opened by the coordinator loop, `FilesSave`, with no execution open:
from a raised gate, a draining one or a lowered one (`weaver-shell-con-Spec` section
12.1). The gate has shell-con save the folder and answers `FilesSaved`: `saved` with the
list's SHA and the counts `files`, `bytes` and `skipped`, or `failed` with one of the
words `store_full`, `store_failed`, `time_out` and `shell_con_lost`, and a `detail`. A
save before the raise, or on a gate with no shell-con grant, is refused `OutOfOrder`.
The whole exchange has `FILES_BOUND_MS`, 120 s (`weaver-types-Spec` section 3), and what
ending a lost shell-con takes.

**A gate that loses shell-con ends.** shell-con is lost as
`weaver-gate-shell-con-contract` section 7 says, met at a call, a save or a lay. The
gate ends everything shell-con started, gives the open exchange its answer, writes
`{"fault":"shell_con_lost"}` as the last line of its standard error, and exits. The
folder went with shell-con, so the coordinator loop ends service rather than go on with
a state that remembers files that are gone (`weaver-coordinator-Spec` section 6).

**Carry a turn.** Opened by the gate, one exchange per client request, from the token
workflow's act of 2026-08-02. The gate relays the client's line inward as a
`turn-frame`, opaque octets it has not read, **and, as of the operator's ruling of
2026-10-06 (#1), the dialer**: the frame's `dialer` member is the peer uid the gate read
from the kernel at accept, the same credential its predicate judged, set on every
inbound frame and absent on a response, so the coordinator loop judges nothing the gate
did not read. The coordinator loop marks the turn's line by it, `operator` where it is
the uid the enter's `operator` names and `external` where it is not
(`state-management-spec-15` VB-ORIGIN), and refuses no line by it. **The frame carries
`dialer_groups` beside it**: the peer's groups that the access rule names, its primary
gid from `SO_PEERCRED` among them beside the supplementary groups `SO_PEERGROUPS` reads
at accept, each once, in ascending order, and absent on a response (`weaver-gate-Spec`
section 3). The coordinator loop reads the member from the loop seam's version 7, and a
coordinator loop below it ignores the member. From version 7 the coordinator loop picks
the turn's loop from the two, by the first route that matches
(`state-management-spec-15` VB-ROUTE, `weaver-coordinator-loop-contract` section 2.5),
and the gate stays opaque to the line. Every `system` line is refused, from every
dialer, on the operator's ruling of 2026-12-02, because the system prompt enters state
through admin's `seed` verb (`weaver-admin-Spec`) and only the outside world's turns
cross this seam. The exchange's identity, the opening party and its ordinal per the
channel's own mechanics, is the correlation the response returns on. The coordinator
loop interprets the line, runs the turn, and answers with the response frame, which the
gate relays to the client by the path the request took. The gate carries no `turn_key`
inward and mints nothing, the turn not existing until the coordinator loop opens it, per
`weaver-gate-PRD` section 9. A line the coordinator loop cannot parse answers as a
refused turn inside the frame, content to the client and an ordinary answer on this
seam, per `weaver-gate-world-contract` section 2.

**A frame may carry a report and not a request**, on the operator's approval of
2026-12-29 of the gate table: the client's line that says it holds a reply
(`weaver-gate-world-contract` section 2). To the gate it is one more line. It opens an
exchange for it as for any other, reads nothing of it and is owed one answer, which the
coordinator loop sends. **Nothing on this seam changes for it, and the gate mints and
keeps nothing new**: the exchange's identity, which it gave the frame, is the ID that
the coordinator loop writes on the record (`weaver-trace-Spec` section 3, `exchange`).

**Turns serialize at the coordinator loop, and the ruling is ratified with this
act.** The channel's layer permits concurrent exchanges, so the gate opens
one per request as clients speak, and the coordinator loop serves one turn at a time
in arrival order, answers returning as turns close. Order per connection is
the gate's own relay discipline, per the world contract, and no promise is
made across clients. A gate that refused instead of relaying while a turn
was in flight would push the one-turn loop's shape onto every client as an
error surface, where waiting is what a conversation already means.

**Report a fault.** Opened by the gate, carrying a `fault-report` naming a
case of `weaver-gate-PRD` section 13.4 that arose outside any exchange, the
listener lost above all. A failure inside a turn exchange, the client gone before its
response above all, is that exchange's own account instead. The coordinator loop
authors what it is handed as the `fault` event, per the fault-carrier
ruling, and answers received, promising authorship and nothing else.

**Execute a tool.** Opened by the coordinator loop, one exchange per call the model's
emission recovered, valid only inside the raised window like the turn. The
coordinator loop supplies the call - the tool's name, its arguments as the family
parse recovered them, and the caller's clock - and interprets nothing.

**One clock, the caller's.** Every invocation carries a timeout the caller states. The
tool declares a maximum, the caller's number must be equal to or less than that maximum,
and the gate adopts the caller's number as the kill clock for that invocation. **The
kill fires at the caller's number, and the exchange completes within the caller's number
plus the containment bound, or plus twice it where the gate dies during its own wait**,
answered by the gate or closed by the coordinator loop, the bound being the one
`weaver-admin-Spec` section 6.1 states once, the wait for the invocation's containment
to empty after the kill. **A call of a tool of shell-con's completes 10 seconds later**,
the time of the comparison for its list of changed files (below). That bound is no
second clock: it moves no kill, and a caller that waits for the answer waits on that
sum. A clock beyond the maximum refuses rather than clamps, because a clamped clock
silently changes the caller's wait and the two-clock disagreement returns by the back
door. **What the clock holds is every process still in the invocation's containment**
(the operator's ruling of 2026-10-14 on #111, `weaver-admin-Spec` section 6.1 stating
the mechanism). At the clock, and at every other end of the invocation, the gate ends
every such process before it answers, so nothing left in the invocation's containment
outlives the wait and no stale return arrives at a decision point that is already gone.
A descendant that leaves its process group or its session is ended all the same. The
group kill this clause promised until then let such a descendant outlive the exchange
(measured on 2026-09-21, the ruling of 2026-09-26 on
#642). **The one exception is that section's**: a command running as the
agent's account can move itself out of the invocation's reach, and is then
ended at the run's end, not the invocation's.

**The caller's number is each tool's own, by an interim rule** (the operator's approval
of 2026-12-24, `weaver-coordinator-Spec` section 6): 30 s for `sh`; the declared maximum for
`run_python`, 240 s by default (`weaver-gate-shell-con-contract` section 4), which the
shell-con's grant carries to the coordinator loop as `clock_max_seconds`; and 30 s for
`write_file`, or the declared maximum where that is lower. It stands until
`state-management-spec-05`'s TOOL-CLOCK gives each tool a declared clock. **The number
is lowered to what is left of the turn's tool time** where that is less (the operator's
approval of 2026-12-25): the calls of one turn share the declaration's
`turn-tool-seconds`, 180 by default (`weaver-coordinator-Spec` section 6). The gate is told
the one number and is not told which it is.

**A call is one message, so a call past it is refused.** The execution opens with one
message of this channel, at most 65,536 bytes (`MAX_ENVELOPE_BYTES`,
`weaver-organ-channel`), holding the tool's name, its arguments and the clock. The
arguments are JSON text carried as a JSON string, so the message holds the model's code
or content escaped twice: a tab or a line end costs 3 bytes, a double quote or a
backslash 4, any other control character up to 7, and any other byte itself. **Code or
content past about 60 KB is therefore refused**, and less where it holds many of those
characters. A schema states 60,000 bytes and what an escaped character costs to the
model (`weaver-types-Spec` section 2.2). The coordinator loop judges the message before
it sends and closes the call `Refused` in its own word, naming the bound
(`weaver-coordinator-Spec` section 6). No exchange opens, the channel takes no fault,
and the gate does not exit.

**The gate runs one call at a time, and other dialers wait while it runs.** The gate
executes a call on the thread that serves its dialers, so a dialer of the gate's socket
is neither accepted nor answered until the call ends: up to the caller's number plus the
containment bound, and 10 seconds more for a tool of shell-con's, which at the defaults
is at most 180 s and 40 more. The coordinator loop
serves one turn at a time, so a second dialer's turn waited on the turn in flight before
this rule: what a long clock adds is the length of the wait, and that the gate accepts
no dial during it.

**What the consumer states of its own waits, as of 2026-12-24.** Weaver Web states that
none of its connectors times out under 240 s, and that a person's turn page answers 202
after 60 s by default while the turn goes on. These are the consumer's stated behaviour
and no guarantee of this repository's. **The turn's tool time is set under the shortest
of those connector waits**, which is for the whole turn: 180 s of tools leaves 60 s for
the model's own generations. **The last call's ending comes out of the 60.** Its kill
fires by 180 s and its answer may take the containment bound more, and a call of a tool
of shell-con's the 10 seconds of its comparison beside it, so in the worst case the
tools take 220 s and leave 20. Where the gate cannot contain a call it may take twice
the bound, and that turn is lost (section 5). Nothing here bounds the generations, so a
slow model can still outlast a connector that waits 240 s. An operator who raises
`turn-tool-seconds` weighs it against the consumer's waits, and one who wants a program
to run past it raises `clock-max-seconds` as well.

**Cancel the execution, on the operator's ruling of 2026-09-22.** Sent by the
coordinator loop inside an open execution exchange, at the continue position the channel
has carried unused until this act, and carrying nothing beyond its kind: the operator's
stop reached the coordinator loop while the tool ran, and the coordinator loop wants the
exchange closed now rather than at the clock. The gate on receipt ends every process
still in the invocation's containment exactly as the clock would, descendants included,
and the exchange completes with its one answer as every execution does, or, where the
gate cannot contain the execution, the gate exits and the coordinator loop closes the
execution `Killed { by: fault }` (section 5). The cancel is the caller's clock brought
forward on the caller's word, so it adds no second clock: the kill fires by the number
that crossed at the open whether or not the cancel is heard, and the exchange completes
within the completion rule above (section 2, one clock), the caller's number plus the
containment bound or twice it. A gate that never reads the cancel still kills by the
clock. **A cancel that crosses the answer in flight is dropped by the gate**, neither
refused nor queued, because the exchange it names is already closed from the gate's side
and the coordinator loop learns what became of the invocation from the answer it is
about to read. The coordinator loop accepts any of the four contents after a cancel, or
closes the execution `Killed { by: fault }` itself where the gate cannot contain it and
exits (section 5), for the same reason: the supervisor answers with whatever it observed
first, the exit or the kill, and a tool that finished as the cancel arrived answers in
its own words. The stop that causes a cancel is `weaver-admin-coordinator-contract`
section 3's, and what the coordinator loop does with the turn it has stopped is
`weaver-coordinator-Spec` section 6.2's. The ruling took this route over two others,
closing the turn and abandoning the exchange, which makes an orphaned process the common
case, and narrowing the stop promise to the next point the coordinator loop listens,
which contradicts the charters' unconditional wording, per the W1c characterization of
#646.

**Interrupt the execution for the unload.** `ToolInterrupt`, sent by the coordinator
loop as the cancel is, inside an open execution at the continue position, where an
unload, graceful or forced, meets a tool call out (`weaver-admin-Spec` section 3, S4 x
tool return). The gate ends the execution as at a cancel and answers `Killed { by:
unload }`, so the record names the unload in the gate's own word and the call reads as
never finished, re-runnable at the reload. It adds no clock, as the cancel adds none,
and one that crosses the answer is dropped as a cancel is. **The first outcome wins**:
where the tool's result is already sent when the interrupt reaches the gate, the result
stands, the call is recorded completed with its result and delivered to the turn as in
S3, and it is never re-runnable, so a completed tool, perhaps one with side effects,
never runs again after the reload; only a call the interrupt actually ended is answered
`Killed { by: unload }` and is re-runnable.

**Every opened execution is answered by the gate with one of four contents, or closed by
the coordinator loop `Killed { by: fault }` where the gate cannot contain it** (section
5, `weaver-admin-Spec` section 6.1), the contents told apart by tag alone, the rule
beneath the four being who speaks in the return:

- **Result.** The invocation ran and the tool answers in its own words. For
  the shell, a nonzero exit status is a result and not an error: the exit is
  the shell's answer, accounted in content.
- **Refused.** Nothing ran, and the refuser speaks in its own voice. On this seam that
  is the gate, and for shell-con's two tools shell-con as well: shell-con's own
  `refused` words (`weaver-gate-shell-con-contract` section 3) cross through the gate as
  it received them, as its `errored` words do. The coordinator loop speaks a `Refused`
  of its own, outside this seam, for a call naming a tool the enter did not grant, one
  too large for one message, or one asked with the turn's tool time used up, each of
  which opens no exchange (#29, `weaver-coordinator-Spec` section 6), and the record
  tells the two apart by the event's subsystem. The gate's: a name it does not hold, or
  the shell where the raise carried no grant for it (#29), or `run_python` or
  `write_file` where it carried no shell-con grant - never a nearest match, the registry
  discipline of the family table applied one organ over - malformed arguments, or a
  clock beyond the declared maximum. No side effect exists and a corrected call is safe
  to re-ask.
- **Errored.** The invocation machinery failed - the fork, a pipe, the supervisor - and
  the account's speaker is the infrastructure, never the tool. **For shell-con's two
  tools the gate has two words of its own** (`weaver-gate-shell-con-contract` section
  7): `shell_con_untrusted`, the peer was not shell-con's uid, and nothing was sent; and
  `shell_con_lost`, shell-con was lost and the gate killed everything the call started
  before it answered, after which the gate ends. **`shell_con_lost` is the one `Errored`
  whose outcome is indeterminate**: the program may have run part way or the write may
  have landed, so the call is never re-run automatically. shell-con's own `errored`
  words cross as the gate received them. **An execution the gate cannot contain gets
  none of these answers** (#111, Codex on #161): where the gate cannot end every process
  still in the invocation's containment, it exits with the execution unanswered, so the
  coordinator loop meets the gate's death and closes the execution `Killed { by: fault
  }` itself (section 5). An answer sent first would let the coordinator loop advance the
  turn while the command still ran.
- **Killed.** The caller's clock expired, the caller cancelled, or the
  unload interrupted, and the gate ended every process still in the invocation's containment, descendants included,
  because a kill that reaped only the leader would leave the pipes held open
  and the promise above false. The case carries no account from the tool by
  construction - the absence of the tool's words is the fact - and output
  drained before the kill rides the case as an attachment, never folded into
  a result, so a partial cannot masquerade as an answer. The case names
  which of the three ended it, the clock, the cancel or the unload, because
  the record holding the answer cannot otherwise tell a tool that ran out of
  time from one the operator stopped or one the unload ended and owes a re-run, the
  three being alike in every other field.

**The model is given at most `tool-answer-bytes` of one answer** (the operator's
approval of 2026-12-25). The shell's answer the gate cuts to it, and shell-con builds
its own to it (`weaver-shell-con-Spec` section 8), the gate judging the number. The
number is the declaration's, 16,384 where it is silent and 1,024 to 61,440 where it
names one (`weaver-types-Spec` section 2), and each tool's grant carries it. **It bounds
every answer of every tool**, a refusal, an error and a kill among them, and this is how
it is counted:

- **What is counted is the answer as the JSON string it crosses as**: the text with its
  escapes, and its two quotes. No character is spelled in fewer bytes than it holds, so
  the model reads at most the number, and fewer where the text holds many quotes,
  backslashes or line ends. The same spelling is what bounds a value a loop writes to
  state.
- **The coordinator loop's own words are inside it.** The coordinator loop gives the
  model a `Result`'s text as it crossed, and sets a phrase of its own before a
  `Refused`, an `Errored` and a `Killed`'s partial (`weaver-coordinator-Spec` section
  6). The gate leaves 100 bytes for the phrase in those three, `TOOL_ANSWER_LEAD` in the
  floor, which `weaver-coordinator`'s suite holds to the words.
- **What either party says in its own voice fits the least number, 1,024**, whatever is
  declared. A refusal quotes at most 256 bytes of the call. The gate's own text that
  would still pass, a quote of many escaped characters, keeps its start and ends `...
  [cut: N bytes dropped]`, and in a `shell_con_` word its `detail` keeps its start and
  `detail_dropped` counts what is gone. The coordinator loop's own refusals and kills
  never cross this seam and are not cut: each is at most 1,024 bytes as counted here, a
  refused name quoted in fewer bytes where its spelling is long.

**An answer keeps the start of stdout and the end of stderr and says what it dropped**,
the shell's by a marked line (`weaver-gate-Spec` section 8) and shell-con's by its
`_dropped` counts (`weaver-gate-shell-con-contract` section 3). An answer that fits
crosses uncut. **It is cut once**, by the gate or by shell-con: the coordinator loop
shortens nothing, so the record and the model hold the same answer. **An answer's size
is never a channel fault**: the number's top is inside the one envelope of at most
65,536 bytes an answer crosses in, so the coordinator loop reads every answer the gate
sends, and a gate that exits with an execution unanswered has met one of section 5's
failures, never an output too long.

**shell-con's calls keep this section's one clock, and complete 10 seconds later.** The
call's deadline is the caller's number plus the containment bound and the 10 seconds of
the comparison for the list of changed files: shell-con's own kill takes at most 15
seconds of the bound, the gate waits for the answer until 29 seconds past the clock, and
its kill at a loss takes at most 10 more, with a second left to answer it
(`weaver-gate-shell-con-contract` section 5). A gate that cannot contain the loss exits
by the deadline, and the coordinator loop's close falls within twice the bound and those
10 seconds. The shell's sum is unchanged.

All four are content rather than channel faults, per the layer split every
seam of this program runs, because each is a fact the model must learn: a
tool that does not exist is an answer the next turn reasons over, not a hole
in the conversation.

**Executions are serial and ordered by the emission.** The coordinator loop opens at
most one at a time, in the order the family parse recovered the calls, and the next
opens after the previous answered. Correlation is the channel's own exchange identity,
opening party and ordinal, which the coordinator loop writes on the call's two lines of
the record, so no call identifier rides the payload, and the conversation's ordering is
the emission's: the coordinator loop authors the tool-result turns in the order it
opened the executions, which is the order the model spoke them.

**The answer crosses this seam exactly once per call and nothing else mints what it
grants**, which is the half of the loop closure this contract carries: the coordinator
loop's granted tool-result value is constructed at this exchange's completion and
nowhere else, whichever of the four contents arrived, the coordinator loop's own `Killed
{ by: fault }` where the gate exits unable to contain the execution being that
completion by closure (section 5), per `weaver-coordinator-Spec` section 6.

**The instruction crosses once, in the raise.** It is not re-sent, revoked, or
replaced. A gate that needs an instruction it was not given has a failed raise rather
than a second request to make.

**No exchange carries a path this crate did not need.**
The instruction names the sockets the gate must hold, which is the one name this seam
exists to deliver, operator-declared and admin-validated. The gate learns no trace
path, no record name, and nothing of the interior.

**No exchange carries turn context, because no exchange here belongs to a turn.**
The same scoping the coordination and residency seams carry, filed once at
`weaver-admin-PRD` section 11, and this contract is a further case of that edit
rather than a new one. A tool call belongs to a turn and would carry it under apex
section 5.2, which is one of the things the tool workflow settles when it charters
that exchange.

## 3. Ordering

- Raise is first and happens exactly once on a channel.
- Quiesce, where it comes, comes once, after the raise and before the lower.
- Lower is last of the three, happens at most once, and ends the channel's window. The
  save of the files alone may follow it.
- A save of the files is opened after a completed raise, with no execution open: while
  the gate is raised, draining or lowered.
- A lower with no completed raise before it is refused and is not queued, because
  there is no listener for it to close.
- Turn exchanges and tool executions are opened only between a completed raise
  and a quiesce, or a lower where no quiesce came, the window being the raised
  hook; their responses and answers, and fault reports, are valid until the
  lower.
- More than one turn exchange may be open at once, the coordinator loop serving them
  one at a time in arrival order, per section 2.
- Messages within one exchange are ordered.
- A cancel or an interrupt is valid only inside an open execution exchange,
  after its open and before its answer, and at most one of them crosses per
  exchange. One that crosses the
  answer is dropped rather than refused, per section 2, the two directions
  crossing being the channel's ordinary case and not an ordering fault.
- A directive that arrives out of this order is refused and is not queued.
- An answer to raise arrives only after the bind has returned, an answer to quiesce only
  after the listener's close and every admitted frame, and an answer to lower only after
  the closes have returned and, from a quiescing gate, every response the coordinator
  loop sent is written or its bound has passed, so each answer is a fact about the
  listener rather than a statement of intent.

**Closure is not an answer, per `weaver-organ-channel` section 2, and it is not
restated here.** What a closure means on this seam is section 5's.

## 4. What each party supplies and guarantees

This section is derived from section 2 rather than prose beside it, because every
exchange payload change is a supplies change by construction, and a Spec writer reads
this list.

**The coordinator loop supplies** the gate instruction it was handed in the enter
directive and the shell's grant and shell-con's beside it where each was handed, the
list of files to lay where shell-con's grant was handed and the run holds one, the
directives to quiesce and to lower, the ask to save the files, and, per call, the tool
execution's name, arguments as the family parse recovered them, uninterpreted, and the
caller's clock, the tool's own (section 2), opened serially in emission order, and at
most one cancel or interrupt per execution while its exchange stands open from the
coordinator loop's side.

**The gate guarantees** that every execution opened inside the raised window is
answered, carrying one of the four contents of section 2, or that, where it cannot
contain the execution, the gate exits and the coordinator loop closes the execution
`Killed { by: fault }` (section 5). It guarantees the kill clock is the caller's number
and the kill reaches every process still in the invocation's containment. It guarantees
that a cancel it reads brings that same kill forward, that the exchange still completes
with exactly one answer or by that same exit and closure, and that a cancel arriving
past the answer changes nothing. **What the turn can rely on is a closed execution
either way**: the coordinator loop's grant construction site fires exactly once per
opened call, from the gate's answer or from the coordinator loop's own `Killed { by:
fault }`, and a call never dangles. A call the coordinator loop opens no exchange for,
one asked after the leave, one naming a tool the enter did not grant (#29) or one too
large for one message (section 2), closes in the coordinator loop's own word, never
crossing this seam.

**The coordinator loop guarantees** that the instruction it sends is the instruction
admin sent it, unaltered and uninterpreted. It guarantees that it opens no exchange this
document does not enumerate, and that a turn it has stopped opens no further execution,
the calls the emission still held going unopened rather than cancelled one by one. It
guarantees that it creates this seam's channel and passes that end, and the means to
place each execution in its containment, to the child it creates and no other, **every
other handle it holds being withheld from that child at the moment it is created**, per
section 1. It guarantees that it raises the gate last in the enter fan-out and, at a
leave, quiesces it first and lowers it before the leave's save point, per apex section 6
and `weaver-admin-Spec` section 3, the graceful unload. It guarantees that every turn
frame it reads is answered or recorded refused: a frame met before `GateQuiesced` and
not started is answered with the refusal naming the unload and recorded, and a frame a
forced lower meets is recorded refused, its connection closed by the gate (I5). It
guarantees that it does not treat an answer as authorization for anything beyond the
exchange that produced it.

**The gate supplies** its confirmation of ready, its confirmation of quiesced, its
confirmation of stopped, its answer to a save of the files, its
refusal with the reason, the turn frames it relays inward, and its fault
reports.

**The gate further guarantees**, from the token workflow's act: that every
frame it relays crossed its predicate's admission, that order holds per
connection in both directions, that it opens one exchange per client request
and correlates the response to it, that it reads no frame and retains none
past its answer, and that a delivery it cannot complete becomes the turn
exchange's own account rather than silence.

**The coordinator loop further guarantees** that it serves turn exchanges one at a
time in arrival order, and that every answer is the turn's close rendered as
the frame the world contract fixes, clean or stopped with its kind named.

**The gate guarantees** that ready follows the bind, quiesced follows the listener's
close and every frame it admitted, and stopped follows the closes and, from a quiescing
gate, every owed write inside the lower bound, 10 s (`LOWER_BOUND_MS`). It
guarantees that a refusal leaves nothing held, no listener and no half-bound socket,
so a refusal is true about the boundary rather than merely true about the attempt. It
guarantees that it answers a refusal rather than exiting on one. It guarantees that
it admits only the principals the boundary predicate names and that the predicate
excludes the agent's own principal, per `weaver-gate-PRD` section 2. It guarantees that
it
authors no trace event, holds nothing beyond this seam's end, the means to place each execution in its containment (section 1) and its listener, retains nothing across a
raise and a lower, and exits on observing closure.

## 5. Failure

Refusals are typed and enumerable, and every one of them is the gate refusing an ask,
because the coordinator loop answers nothing on this seam. The cases:

- the instruction does not resolve to a socket this crate can bind
- the bind fails, with the reason carried
- the shell is granted and its confinement cannot be built: a Landlock ABI below 6, a
  ruleset the kernel refuses, a home that is not the gate's own directory below `/`, a
  granted binary that is not a regular file or a `commands/` that is not root's
  directory, a ruled rlimit above the gate's hard limit, or a `.tmp` that is not a
  directory (`BoundaryUnverified`, #29, failing closed, `weaver-gate-Spec` section 8.1)
- shell-con's folder cannot be laid (`BoundaryUnverified`, the word `store_full`,
  `store_failed`, `list_missing`, `list_damaged`, `folder_full`, `time_out` or
  `shell_con_lost` on the gate's standard error), or the raise's `files` is not a
  SHA-256
- the directive is out of order for the channel's state

**The refusal reuses `lifecycle-refusal`,** so the enter aggregate carries it
unchanged, and whether that type's case set grows to hold bind failure rides the cell
`weaver-spu-PRD` section 10 holds.

**A refusal leaves the gate in the state it was in before the directive,** which for
a refused raise is nothing held at all, so admin's rollback treats a refusal from
this arm as needing nothing undone here.

**A gate that dies has refused nothing, and what the coordinator loop reports depends on
when.** Before the enter aggregate is answered, the death is a refusal on the enter
exchange naming this arm, per the rule `weaver-admin-coordinator-contract` section 4
applies to a fault before ready. After the aggregate, the death is the loss of the
agent's reachability, observed through closure and authored to the stream as the `fault`
event, per the fault-carrier ruling of 2026-08-01, the operator's tooling keying on it
there. A tool execution open when the gate dies has no answer coming: the coordinator
loop closes it `Killed { by: fault }`, **its outcome indeterminate and never re-run
automatically**. The coordinator loop first delivers an end to every process still in
the execution's containment, or, where it cannot, ends service with that failure
recorded and leaves the rest to admin's run end (#111, `weaver-admin-Spec` section 6.1
stating the mechanism and its stated exceptions). Where the end was delivered, nothing
of the command left in its containment does further work. Where it could not be, the
command may run on until the run's end. Either way the command may have completed before
the end reached it (`weaver-admin-Spec` section 3, the organ-death table, and Codex on
#109, round 43). **The gate ends every process still in each execution's containment at
every end of it**, a command that left its process group or its session included, or,
where it cannot, exits with the execution unanswered (section 2, `weaver-gate-Spec`
section 8).

**A gate that ends for a lost shell-con is met differently** from another death. Its
last word is `{"fault":"shell_con_lost"}`: the coordinator loop authors the `fault` with
it, closes a turn in flight `Stopped` for the fault, takes no save point and ends
service, and a leave under way turns forced.

**Nothing on this seam retries.** A refused directive returns to the coordinator loop,
which unwinds, and a re-sent directive would put two attempts behind one operator
intent.

**A refusal on this seam is clerked, 2026-08-22.** Per the operator's ruling
that a refusal is clerked in one kind for every seam. The organ's refusal
travels to the coordinator loop, and the coordinator loop authors the record's `refusal`
naming this seam and carrying `lifecycle-refusal`, per `weaver-trace-PRD`
section 3.1's twenty-first kind. **The organ authors nothing**, which is
unchanged, and the refusal still reaches admin in the enter aggregate as it
did.

**Where the refusal falls before the run's bracket stands it reaches no
record**, the `load` event being what opens the run. That is named at
`weaver-admin-coordinator-contract` and is not closed by this act.

## 6. Prohibitions

**On the coordinator loop.** It opens no exchange this document does not enumerate. It
does not alter or interpret the instruction. It does not pass a handle across the gate
child other than this seam's end, and gives it nothing beyond that end but the means to
place each execution in its containment (section 1). It does not treat the gate as a
peer of the organs it sequences: the gate confirms inside the aggregate like every other
arm of the fan-out.

**On the gate.** It opens no exchange this document does not enumerate, the
turn exchange and the fault report being its two. It reads
no content and translates nothing, in either direction. It authors no trace event and
holds no handle to the record. It dials no interior socket and
holds no channel to `weaver-admin` or the SPU. **It holds the two seams the
instruction names and no third**, a count the egress ruling of 2026-08-07 raised from
one, and which end binds the agent-opened seam is that seam's own contract's to say,
per `weaver-gate-PRD` section 2: shell-con binds and this crate dials
(`weaver-gate-shell-con-contract` section 1). What this prohibition still forbids is a
surface the
gate opens on its own judgment. It retains nothing about a turn after the response
returns.

**On both.** Neither party carries a fact about the other's interior. The coordinator
loop does not know who is connected and the gate does not know what a turn contains, and
the exchanges above are the whole of what either learns in this pass.

## 7. Vocabulary

Every contract names the vocabulary it depends on, grouped by the crate that defines
it, and a group is stated even when empty.

**Drawn from `weaver-types`:** `organ-envelope`, `gate-instruction`,
`lifecycle-directive`, `lifecycle-answer`, `lifecycle-refusal`, `turn-frame` and
`fault-report` from the token workflow's act, and `tool-name` from the tool workflow's.
`turn-frame` is one definition for both directions, a client line carried opaque, inward
as the ask and outward as the answer, refusals riding inside it as content the
coordinator loop authored, named for the seam's currency under the naming ruling's
ratified extension. `fault-report` is what section 2's fault exchange carries, and it is
drawn rather than invented here because every reporting seam hands the coordinator loop
the same fact and the coordinator loop authors all of them into one event kind. Both are
owed to `weaver-types-PRD` section 2.3 by this act and land with it, entering the
envelope's payload as the variants that carry them, the frame under that enum's
later-loop rule and the fault report on the different ground that Spec's section 4.1
states.

`organ-envelope` is the carrier every organ channel draws, drawn here as the
coordination and residency contracts draw it.

`gate-instruction` is a field of the agent's configuration file, defined at
`weaver-types-PRD` section 2.1 beside `model-binding` per `weaver-gate-PRD` section 10,
drawn here because it is what crosses and not interpreted here beyond being carried. The
operator writes it, admin validates it, the coordinator loop carries it, the gate
resolves it.

`lifecycle-refusal` is drawn rather than twinned, per section 5.

`tool-name` is drawn as of the tool workflow's opening act, defined at
`weaver-types-PRD` section 2.3 on this clause's demand: the execution
exchange carries it, and it is the same definition the family parse mints
from an emission, so the name that crosses is the name the model spoke.

The cancel takes no vocabulary node here, and neither do the ask and the
answer it sits between. `weaver-types-Spec` section 4.1 represents all three
and records that the ask's and the answer's nodes are owed to the charter by
a contract act, and this act extends the representation without settling
that owing.

**Drawn from `weaver-traits`:** nothing, as of the tool boundary ruling of
2026-08-18. The act of 2026-08-17 drew `tool-trait` here on the reading that
the trait was the gate's executor surface, and the ruling retires that
reading: the gate holds the shell, its own verb dispatched with no table, and
dials shell-con's two tools by their own contract, `weaver-gate-shell-con-contract`,
whose vocabulary is its own JSON lines and draws no trait. `weaver-traits-Spec`
section 5's constituency sentence confined the trait to the elected outward corner,
the registered service on the egress seam, which no exchange of this seam reaches. The
trait stays chartered where it is for the corner it constitutes, and this clause draws
it again on the day a registered tool's contract draws it.

```graph
edge: draws
from: weaver-coordinator-gate-contract
to: tool-name
```

**This seam draws loop 0's trio and owes the floor nothing, per the naming ruling
of 2026-08-01.** Wire vocabulary is named for the loop whose traffic it carries,
and this contract draws the cases that cross its seam: raise and lower on the
directive, ready and stopped on the answer, this seam's refusals on the refusal.
The seam-owned reading an earlier version chose to prevent drift is answered at
its root rather than kept: the closed case sets have one owner, the floor, and
contracts draw rather than grow them, so the drift two independent enumerations
invited cannot occur.

**Drawn from `weaver-trace` and `weaver-coordinator`:** nothing. The gate reports and the
coordinator loop authors, and no event kind or envelope field crosses this seam. The
turn frame is the floor's definition above rather than the trace's, and what
the record holds of a turn is authored inside, on the other side of this
seam.

## 8. What this document changes elsewhere

Named here because a document whose reach cannot be read for the reach is a trap.
These are owed by this act, and `weaver-gate-PRD` section 11 is the authoritative
register under G5.

- `weaver-types-PRD` sections 2.1 and 2.2, per that register: the instruction
  field and the predicate's consumer citation, both landed. The seam pair once
  owed to 2.3 dissolved with the naming ruling of 2026-08-01, the loop trio
  covering it.
- `weaver-coordinator-PRD` section 4: the sentence holding turn ingress open until this
  crate is chartered resolves by pointing at this contract, gaining no record there,
  the organ declaring in its own charter. On merge.

**What this act closes.** The fault cases a running hook raises are named at
`weaver-gate-PRD` section 13.4, and with them the corpus-wide case set behind
the `fault` event closes across all three organs: the SPU's at its section
13.10, the gate's at its 13.4, and the coordinator loop's at
`weaver-coordinator-PRD` section 5, the first five landed in this same act. The payload's shape
lands with the trace act against the closed set.
