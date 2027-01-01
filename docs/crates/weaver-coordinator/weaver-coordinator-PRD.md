# weaver-coordinator - PRD (crate charter)

**Status:** MERGED. In `main` and the source of truth. The crate PRD set is
written together and merged together, and no Spec is written against any member
before the whole set is merged. **Ratification became per-charter on 2026-08-23**, per
Working
Process section 2 as amended, so this document is ratified on its own terms rather
than waiting on the set. The set-wide act of 2026-08-04 established the pattern it
conforms to.

**Date filed:** 2026-07-28
**Document ID:** `weaver-coordinator-PRD`
**Parent:** `weaver-agent-PRD`
**Editorial:** Per the Working Rules.
**Landing PR:** #181

---

## 1. What the coordinator loop is

**One agent's interior coordinator.** One coordinator loop, one agent, one process, one
uid. The coordinator loop is a constituent organ of an agent rather than a resident
service that agents are loaded into and unloaded from. An agent whose coordinator loop
outlives it is not an agent, it is a session.

```graph
node: weaver-coordinator
kind: crate

edge: parent
from: weaver-coordinator
to: WeaverTools
```

This is load-bearing rather than pedantic. The apex rests the entire regulation
model on the agent being an operating-system user, and that boundary only means
something if the user owns the whole assembly rather than a slot in something
shared. A coordinator loop serving many agents would put the regulated behavior of
several principals inside one principal, which is the arrangement the architecture
exists to avoid.

The coordinator loop holds control. It holds no substrate storage, binds no socket work
arrives on, and implements no model of any kind. The one name it binds is the
coordination socket admin dials, inward and inside the sandbox, per section 2.
Model weights are resident in the SPU and
reached over the decode socket behind a provider interface, so the coordinator loop
drives generation without hosting it.

**There is no privilege window.** The coordinator loop runs inside the worker process,
and the worker runs as the agent uid for the whole of its life. `weaver-admin-PRD`
section 7 has admin's start step drop to the agent's account before it executes the
worker, on the operator's ruling of 2026-10-03 on #50, so the process begins at
`weaver-<name>` and never holds anything above it. Everything the coordinator loop does
happens under that identity, and the descriptors arrive into it.

**Custody rests on possession of the passed descriptor and not on the receiving
identity.** An earlier reading of this section had the worker begin under the admin
principal, receive its descriptors, and drop, and it argued the ordering of that
drop. That drop is retired: admin's start step drops before the exec, so there is no
interval in which worker code runs as anything else and the ordering has
no subject. What survives, and what this paragraph is kept to say, is the reason the
ordering never mattered. A descriptor passed over a Unix socket is a capability
rather than a permission, the kernel runs no permission check at the receiving end,
and possession is what custody of the sink rests on, so the worker writes into an
intake its own uid could not open. This is the sink's mechanism and not the coordination
channel's, which authenticates by credential since the inversion. A charter that
says only that the
coordinator loop runs as the agent leaves the mechanism protecting the trace
unexplained, which is why it is stated rather than assumed.

## 2. What the coordinator loop owns

**Loop 0 is the running agent service, per the operator's ruling of 2026-08-05.** It is
not a document set, not a milestone to reach and pass, and not a loop a builder
supplies. It is the object itself: the thing admin's start step boots, comes up as the
statically provisioned agent identity, binds the coordination socket inside its own
sandbox and listens on it, creates the unnamed pairs its organs are reached over, and
sits there being one sealed agent. **It binds exactly one name and listens on exactly
one socket**, per the inversion ruling of 2026-08-05: any socket connecting to the
coordinator loop is an internal connection, so the coordination socket lives inside the
sandbox and this crate is the party that creates it. It is dialable by construction and
the credential check is what refuses, root or refused, per
`weaver-admin-coordinator-contract` section 2, where the earlier form's unreachability
did the refusing and could not tell an elected tool from the worker. Nothing else here
is dialable: the organ pairs have no names. **That is why it is seated in this crate
directly and not in the loop container.** The container under `Loops/` holds the agent's
internal logic, which the running loop 0 service executes, and a loop 0 filed beside
those documents would read as one more supplied loop rather than as the service that
executes them. **There is one builder-facing surface, it is limited to loop 1 and above,
and it excludes loop 0.** It is the extension seam of section 6, and the loop is the
wire file root lays in the agent's loop folder, `/etc/weaver/<agent>/loop/<name>.py`, on
the operator's ruling of 2026-11-29 ("Loops are Python. The compiled-loop fallback is
dropped for this release."): no loop is compiled into the worker. Loop 0 supplies the
service and the crossing, and the socket-binding surface remains retired by the ruling
of 2026-09-15. The worker starts the laid loop as a process of its own under the
launcher's walls, and it composes through the same seat over
`weaver-coordinator-loop-contract`, by a relay the worker holds and never a socket it
binds (`weaver-coordinator-Spec` section 2.5).

**Loop 0, and the machinery loop 1 composes against.** The coordinator loop owns the
lifecycle interior of loop 0, the load and the unload, the same for every agent,
together with the engine machinery a loop is built from: tool dispatch, batch
partitioning, and the surfaces the rest of this section names. The loop itself, loop 1,
is the builder's, per the composability ruling of 2026-08-02, written against what this
crate exposes, which is the extension seam the children list of section 6 names. **The
deployed loop 1 is state management**, per the operator's rulings of 2026-10-02 on issue
#1 and `weaver-agent-PRD` section 5.5: it is the wire file the operator laid in the
agent's loop folder, no default loop being laid until a release decides one, and a
serving load with none laid does not start. No declaration elects a loop, its opinions
stand in that wire file and in the decode cap laid beside it, and admin-con lays it over
the management plane (`weaver-admin-operator-contract` section 8.9). The
Python-iterating worker and the declaration's `loop-file` retire on the operator's
ruling of 2026-10-20 (#180). A declaration carrying that key refuses at the parse as an
unknown field, named rather than ignored. What holds for every loop 1 alike is loop 0's
bracket discipline: the operator's interrupt arrives as the stop exchange of
`weaver-admin-coordinator-contract` section 3, aborts whatever is in flight, and returns
the agent to loaded and idle, whatever the loop's own semantics. The basic loops this
program ships are demonstrations built by the same path, native in the same way, and
each pass runs until the loop ends it or that interrupt arrives: the loop declares when
a turn ends, on the operator's ruling of 2026-12-02 (`weaver-coordinator-loop-contract`
section 3), which describes the demonstrations rather than constraining a builder's
loop, a judgment loop or a fixed-turn loop being licensed by the same ruling.

**What drives loop 1, and what only clerks, per the operator's ruling of
2026-08-12.** The seat is granted on work that arrives owed an answer, and on
nothing else. Between enter and leave the coordinator loop waits wherever a flow can
originate, and what an origination means is each seam's own contract's to
say. On the decode seam the direction of expectation is stated at
`weaver-coordinator-spu-decode-contract` section 2: every ask originates in the
coordinator loop and its answer returns what the ask produced, and the SPU's one
emission is a report owed nothing back at all and never an exchange, so
nothing interior to the agent originates work. The coordination seam carries no work
by its own contract. What remains is the boundary seam, whose turn exchange
is the one inbound flow that arrives owed an answer, so a turn begins at the
gate and nowhere else, read from the shipped contracts rather than
legislated over organs not yet chartered. A later organ's contract states
its own dataflow rule at its own chartering, and what such a rule licenses
is that act's question rather than a corner this one closes.

The invocation follows the criterion, and the wait stays loop 0's. The
reasoning-loop boundary has the loop calling through the gate rather than
sequencing it, and the agent's outer wait is content-blind coordination,
exactly what that document excludes from the loop. So loop 0 waits, and what
arrives is dispatched by what it is: a directive is the lifecycle
interior's, a report is clerked to the record with no turn opened and
nothing answered, the trace entry being the acknowledgment per the decode
contract's second ruling of 2026-08-12, and a frame grants the seat, loop 1
entered with the turn's content and the granted surface, the response
returning through the same exchange when the seat comes back. The mechanics
are the Spec's, at its section 6.2.

**The tool system.** The registry and the execution context. The permission modes this
paragraph named are retired (#29): the elected tool set and the shell's compiled command
list are the permission, and the kernel is the boundary. **Every outward tool
is external, on the far side of the gate**, the agent's boundary (the operator's ruling of
2026-10-15, #172, retiring the port test's split of 2026-08-07). A tool that binds a
listening port is a registered application the coordinator loop addresses across the
gate's agent-opened seam, and its containment is that application's own and the
operator's to provision. The shell the gate runs per call reaches what the agent's
account can, bounded by the kernel through that identity and by the agent's `tools/`
cgroup (#111). Loop code this crate runs, the `weaver-internal` callables, holds no
process of its own and reaches what the worker holds. Stating this plainly is the point:
a setting that reads as a security control when the kernel is the actual control is a
thing that gets trusted wrongly later, which is why the mode is retired rather than kept
as policy.

**Prompt assembly's deterministic floor, with the family render across the seam.** The
coordinator loop composes the canonical conversation: the identity prefix, which is the
system prompt together with the agent's fixed identity material, seated at every load
from what the state member answers, the prompt admin's `install-state` verb entered (the
operator's ruling of 2026-12-02) under a serving binding and the preloaded record's
under a diagnostic one, on the operator's ruling of 2026-10-06 that the system prompt is
state (#1), per `weaver-coordinator-Spec` section 6.1,
then the session's
message sequence read from the working structure, then the tool schemas, in that order,
always. **The schemas stop at the assembled prompt today**: no generation carries them,
and a model learns its tools from the seated system prompt, which holds the text admin
prints (the operator's ruling of 2026-12-25, `weaver-types-Spec` section 2.2). Sending
them from the coordinator loop is a later act. What moved on the framing ruling of
2026-08-02, ratified with the token workflow's act, is the per-model half: the family
template's application, the phrasing layer that reliably elicits a tool call from one
decoder and not another, seats in the SPU's family library per `weaver-spu-PRD` sections
13.4 and 14, because family knowledge lives in one home and the coordinator loop links
nothing of any model's. The coordinator loop sends canonical messages, the family
library renders, and the rendered reality returns on the report path, template identity,
token identifiers, and block partition, so the coordinator loop authors what the model
saw without having rendered it. No model is a build or run dependency of this crate, now
stronger than a discipline: the per-model knowledge lives across a seam entirely. The
deterministic assembly floor stands alone, always. Under a restoring load the store
answers from a save point and the prefix is the identity alone, on the operator's
rulings of 2026-10-02 on #58, which retire the record restore of issue
#432: the restored state reaches the model the way any held state does, through the
context the loop composes each turn.

**Decode against a resident session.** The coordinator loop issues decode requests over
the decode socket against a resident KV session rather than resending the conversation
each turn. The identity prefix is rendered once per session and held resident. Each turn
appends only its delta. The operator's loop decides when to flush, the coordinator loop
sends that decision, and the SPU owns the cache, so "flushed on the loop's terms" is an
obligation of the decode seam rather than a local policy. Permanence of the identity
prefix is an invariant of that same seam, honored by the SPU, not a guarantee this crate
can hold. The coordinator loop does not touch the cache and so cannot protect any region
of it.

The alternative this rules out is resending the full message history every turn. The
previous tree ran production on that path and measured a single exploration turn
climbing from 5,988 to 24,932 prompt tokens, with a concurrent request timing out
because the accumulated context made every call slow. **Proto-stateful in this program
means state management's holdings carry within and across sessions under custody,
through save points, and no memory, per apex section 2 as ruled 2026-10-02. It does not
mean the decoder is driven statelessly.** The previous tree used the old word stateless
for cold full-history resend, the opposite architecture, and the rename of 2026-08-01
retires that collision along with the overstatement.

Assembly is also where the model's view of the trace is settled. The operator's loop
decides which earlier turns and which results of a search the model is shown. The
coordinator loop holds the whole trace in an in-RAM working structure, and it renders
from that structure only the message sequence. The measurement events, the
lifecycle events, and the custody records stay in the coordinator loop's working state
and never enter a prompt. This is a discipline of the engine and not a property of the
model, and it is the seam a later recall feature would breach by rendering the
record back into context. Trace content reaches the model as the ordinary
conversation and in no other form.

The message model is provider-agnostic. The concrete transport is constructed at
the worker composition root and injected, so this crate names no wire format.

**Trace authorship.** The coordinator loop is the sole writer of the trace and the sole
broker of access to it. This is a first-order responsibility of the crate rather
than instrumentation attached to one. Section 5 governs it.

**Activity control.** Starting, stopping, cancelling, and interrupting a run inside
a loaded agent. Every one of these returns the agent to loaded and idle. None of
them unloads it. Activity is the only lifecycle layer the coordinator loop owns.

## 3. What the coordinator loop does not own

**The lifecycle transition goes to `weaver-admin`, and the fan-out inside it comes
back.** Authorizing a load or unload, opening the record, starting the worker and ending
it where it will not end itself, and rolling back what its own acts built are
`weaver-admin`'s, while the lifetimes of the organs the worker forks are the worker's,
which kills them at its death, per `weaver-coordinator-Spec` section 2.2. Admin runs as the
operator's tool, with root, one invocation per verb, per that charter's section 1 as
recut on 2026-08-05. Nothing of the program's is long-lived where the coordinator loop
is mortal: the agent leaves systemd on 2026-10-03 (#50), the worker detaches into its
own session, and restarting it is the packaging's. The coordinator loop is one of the
things a load assembles, not the thing that assembles it, and it cannot drive the early
steps of its own creation, because the worker spawn runs before the coordinator loop is
running as the coordinator loop at all. What the coordinator loop does own is the
interior of the enter and leave directives: admin holds one seam and no channel to the
SPU or the gate, per `weaver-admin-PRD` section 6, so the coordinator loop fans admin's
directive out along its own seams, collects each organ's confirmation, and returns one
aggregate. Sequencing the organs is the coordinator loop's because the seams are, and
the previous tree carried roughly four and a half thousand lines of multi-agent
coordination inside the opposite reading.

**Network ingress goes to `weaver-gate`.** The coordinator loop binds no socket the
world can reach and has no first-contact surface. Work arrives already authenticated.
**The coordination listener of section 2 is not a counterexample and the
distinction is the direction.** It faces admin rather than the world, it lives
inside the agent's sandbox, and it admits root alone, so no work and no external
principal reaches it. The gate holds the doors that face out and this crate holds
the one that faces in, which is each owning its own side rather than two owners of
one. The outward count became two with the egress ruling of 2026-08-07 and the
inward count is unchanged.

**Boundary verification and lifecycle supervision go to `weaver-admin`.** Provisioning
is the operator's rather than admin's, per `weaver-admin-PRD` section 1, and there is no
privileged startup window to assign. The operator produces the configuration file and
admin reads it, per `weaver-admin-PRD` section 2: this crate receives what the enter
carries, the sink's descriptor beside it, and the loop's path on the worker's vector,
and holds no parser and no path. **The `reads` edge this paragraph declared to
`agent-config` retired on 2026-09-04, per issue #311**, because it recorded a read the
crate does not perform and no chartered workflow exercises, which is the reserved slot
in graph form. The tool set returns as the shell's grant and shell-con's on the enter
(#29), admin reading the declaration, and the permission mode is retired.

**Encoding and decoding both go to `weaver-spu`, and so does everything that
serves them.** Model residency, GPU arbitration, decode compute, embedding compute,
and the KV cache are that crate's. The encoder is not a component of the coordinator
loop that happens to live near the decoder. It is the other half of the semantic
processing unit and is held to the same discipline: the same residency accounting, the
same GPU arbitration, the same lifecycle confirmation.

**The coordinator loop routes.** It sends work to the SPU and receives tokens or
embeddings back, and which of the two it asked for changes nothing about the seam. It
holds no weights, performs no forward pass, and has no in-process model of either kind.
A coordinator loop that hosts an embedder for latency reasons has taken half the SPU
into the interior and given up the arbitration that made residency accountable.

The operator's loop decides when a KV flush happens, and the coordinator loop asks the
SPU for it. The coordinator loop does not hold the cache and does not reach into it.
Eviction granularity is constrained by the append-only session protocol and is settled
in that crate's PRD and the contract, not here.

**The coordinator loop also names the span an elision removes**, per the operator's
rulings of 2026-08-22 and `weaver-spu-PRD` section 13.13. The same division holds and is
the reason the span is named on this side: which part of a context is worth keeping is
cognition and the operator's loop decides it, the SPU judges nothing, and naming
positions is this crate exercising a possession it already had rather than reaching into
a cache it still does not hold. **The span is state and never the record.** What the
elision removes is the SPU's resident sequence, and this crate's other obligation is
unchanged by it: the trace gains an event and loses nothing, because nothing in this
program removes anything from a record.

**This crate writes the span it named into that event.** The SPU is the
authority on the resident counts and this crate is the authority on the
ask, so the record carries both and a consumer can see them disagree. The
span is what makes the event replayable: an interior removal reporting only
counts says how much went and never which positions, and the reconstruction
`weaver-trace-PRD` section 3.2 promises needs the where.

**The trace primitive goes to `weaver-trace`.** The span type, the event schema, the
stream mechanics, the working structure, and the export
formatters are that crate's. The coordinator loop authors events. `weaver-trace` defines
what an event is and what it costs to commit one.

**The trait contracts go to `weaver-traits`, and the config file format to
`weaver-types`.**

**Safety adjudication of tool input is not a function of the coordinator loop at all.**
The coordinator loop does not inspect a command to decide whether it is dangerous. There
is no classifier here and none is coming, because a classifier would be a heuristic
standing where a boundary already stands.

**Where that boundary stands moved with the egress ruling of 2026-08-07.** This
paragraph said the harness executes the tool as the agent's constrained user and the
kernel decides what that user can touch. Apex step 7 now sends every outward tool call
to the gate and forks none: the shell is the gate's own verb, forked by the gate per
call as the agent's account into the agent's `tools/` cgroup (#111, #172), and a
registered service is addressed across the gate's agent-opened seam, what it may touch
being that application's own affair on the far side of the socket. Either way the
coordinator loop reaches a boundary rather than running inside it. **The seam this
requires is chartered and its contract is not written**, per apex section 3 step 7, so
this charter states the direction and owes the rest to the tool workflow: the exchange
that carries a tool call toward the gate, this crate's part in it, and what a tool's
death mid-call means are all that workflow's and none of them is shaped here.

**Memory in every form is out of scope.** No recall, no consolidation, no
surfacing, no substrate. When memory returns it returns as a socket peer under its
own contract, per apex 5.1, and this crate gains a seam rather than a dependency.

## 4. The seams

The coordinator loop is party to nine seams by this section's own enumeration, and every
one of them is governed by a named contract, per apex 5.1. Seven cross a process line
and are Unix sockets that authenticate their peer, by credential where the channel has a
name and by possession where it has none. The coordination seam is a named socket this
crate binds and authenticates by credential, root or refused, per
`weaver-admin-coordinator-contract` section 2 as of the inversion of 2026-08-05. Five are
unnamed pairs this crate creates before the far end exists and authenticate by
possession: the boundary pair, the residency and decode pairs whose far ends the SPU
child carries, the classify pair of the classify process, which this crate starts
beside its siblings per `weaver-spu-PRD` section 15.3, and the loop pair, whose far end
the loop's runner carries, per `weaver-coordinator-loop-contract` section 1. **Not all five
are organ forks**, the classify process and the loop being no organs and their seams no
organ channels, so what the five share is the creating act rather than the kind of peer
at the far end. **Not every pair stands in every run.** A serving run stands the
boundary, residency, decode and loop pairs, and the classify pair where a classifier is
declared, that submodule being optional by presence. A diagnostic run stands no
boundary pair and no loop pair, and a `Seeding` run stands none of the five. The
classify seam is in the count all the same, this enumeration counting the seams the
corpus holds and not the channels a run opens. The seventh socket seam is the state
seam of the 2026-08-18 charter, an unnamed pair since the operator's ruling of
2026-08-26: admin creates it at the member's spawn and this crate receives its end
inside the enter directive, beside the sink, so it authenticates by possession like the
pairs this crate makes itself.

The eighth and ninth seams are the ones to `weaver-trace` and to `weaver-diagnostic`,
the two record mechanisms this crate authors through. Neither crosses a process line,
so both are library boundaries tagged `link` rather than `socket`, and neither
authenticates anything because there is no second process to identify. They are seams
under contracts all the same, which is why the count here is nine and the table below
is seven.

**The egress ruling of 2026-08-07 adds no seam here, and the socket count above it is a
claim worth checking rather than an omission.** Apex section 3 step 7 has the
coordinator loop send every outward tool call to the gate: the shell's as an execution
exchange the gate runs itself, and a registered service's *through the gate's*
agent-opened socket. So this crate's counterparty is the gate it already holds a seam
with, and what is new is a direction on that seam rather than a party. The tool is the
gate's peer and not this crate's, which is why no row below is the tool's and why
nothing here authenticates a tool. **The exchange that carries a tool call is the
execution exchange of `weaver-coordinator-gate-contract` section 2**, which this crate
opens.

Every request carrying work across these seams carries the turn context and returns
it, per apex 5.2. Lifecycle directives on the coordination seam carry no turn context
because they belong to no turn, per 5.2 as scoped by the re-authoring of
2026-08-01.

**The three rows to `weaver-spu` carry this document's own words for those seams, and
two of the three are named for the infixes their contracts carry.** The residency row
is the exception. Its contract is `weaver-coordinator-spu-contract` and holds no infix,
the party rule alone having named it while it was the only seam between this pair, and
`weaver-coordinator-spu-decode-contract` section 0 records that the residency contract's
name stands unchanged where the two later names take one. `weaver-spu-PRD` section 6
is the authority on that crate's seams and names the same three residency, token and
label, in that order.

The seven sockets:

| Seam | Peer | The coordinator loop's role |
|---|---|---|
| Boundary | `weaver-gate` | Receives authenticated work inbound. Opens the exchange that carries a tool call outbound, per apex step 7, which the gate either runs as its own shell verb, forked into `tools/`, or relays to a registered service unread. Gate never reaches past this seam in either direction. |
| Residency | `weaver-spu` | Hands over the model binding it was given to admit, and later asks for its release. One arm of the enter fan-out and one of the unwinding. Consumes the confirmation or the typed refusal, which travels into the aggregate unchanged. |
| Decode | `weaver-spu` | Opens the resident session, appends each turn's delta, and issues the flush. Requests carry `turn_key` and `session_key`. Consumes the response and its measurement payload. |
| Classify | `weaver-spu` | Sends content with the turn's trace context to the classify submodule and consumes every label that artifact defines, each scored. The submodule's readiness and its faults arrive here. The submodule is optional by presence per `weaver-spu-PRD` section 15.3, so an agent declaring no classifier stands no end of it. |
| Coordination | `weaver-admin` | Receives lifecycle sequencing, the trace descriptor of section 5, and the operator's intent to stop. Reports readiness, confirmation, and the turn's fate on a stop. Opens no exchange of its own, the fault travelling as a `fault` event on the stream per the fault-carrier ruling of 2026-08-01. |
| State | `weaver-state` | Sends the tee's election at the channel's opening, the distillate stream after it, and its loops' asks on the same channel, each answered once against the holdings the stream carried before it. A dead peer costs the distillate or the answer and never the turn, per the contract's failure vocabulary. |
| Loop | the loop's runner | Opens a pass for each turn over `weaver-coordinator-loop-contract`, answers the loop's asks through the granted ports, records each answered ask, and closes the turn however the pass ended. The loop authors no event. |

**A fault the worker survives is a `fault` event, and the stream is its carrier.** The
fault-carrier ruling of 2026-08-01 retired the alert exchange: with one outbound path
carrying every event in order to the record's sink, a second carrier for the same fact
earned nothing. The coordinator loop authors the fault like every other event, no run
blocks on anything downstream of the emission but at the service's hold and full buffer
(`weaver-coordinator-Spec` section 4), and Weaver Web keys on the fault fields and comes
back by running a verb, per `weaver-admin-operator-contract` section 6.

The coordinator loop links `weaver-traits` and `weaver-types` as floor vocabulary, and
links `weaver-trace` and `weaver-diagnostic` as members of its own domain under
contracts. **It links no other internal crate**, the second record mechanism having
joined that list 2026-08-27 with the act that wrote its contract. The four are one
dependency surface and two classifications, which is what the blocks below project:
two `floor-link` records and two `seam` records tagged `link`. Calling all four
floor vocabulary would use the word `weaver-agent-PRD` section 5.1 reserves for
what every domain draws from and no domain contains. That is the whole
dependency surface, and it is checkable against this list.

**A second member stands beside the trace and is not a link.** `weaver-state`
is a member of this domain reached over a socket, per apex section 9's
re-entry door and its charter's seam section, so it adds a `seam` record and
no dependency: nothing of it is linked, and the dependency-surface claim
above stands unchanged. The coordinator loop declares the edge as the asking side,
the contract carrying the traffic's whole shape.

```graph
edge: seam
from: weaver-coordinator
to: weaver-state
via: weaver-coordinator-state-contract
tag: socket
```

**A third member joins the trace and is linked the same way, its contract landed
2026-08-27.** `weaver-diagnostic` is the mechanism this crate authors a
diagnostic-trace through, per `weaver-agent-PRD` section 6 as ruled
2026-08-24, standing to a diagnostic binding as `weaver-trace` stands to a
serving one. It is linked rather than dialed on the trace's own ground: apex
section 5.1 forbids a behavior reached by path dependency **across a process
line**, not a crate calling a crate inside one binary, and this call crosses no
process line. The coordinator loop does ask this crate to record, which is what makes
the record a `seam` rather than a `floor-link`, per Document Format section 4,
whose own example is this pair's sibling. **Its `seam` record tagged `link` is
declared below as of 2026-08-27**, the act that wrote
`weaver-coordinator-diagnostic-contract` and the member's Spec landing the `via` this
record needs and the surface `weaver-coordinator-Spec` section 9 held open.
**The graph and the manifest parted here on purpose and have since rejoined.** The
edge is declared by this document and the dependency by a manifest, so the graph went
to four with the act that wrote the contract and the manifest went to four with the
act that built the member. Both have landed. The member is built, the workspace
carries it, and this crate's manifest declares it, so the dependency-surface claim
above reads four crates the corpus links and four the tree compiles, with no split
left to disclose. `weaver-coordinator-Spec` section 1 reads the same four from the side
that reads against the manifest.

```graph
edge: seam
from: weaver-coordinator
to: weaver-diagnostic
via: weaver-coordinator-diagnostic-contract
tag: link
```

```graph
edge: seam
from: weaver-coordinator
to: weaver-trace
via: weaver-coordinator-trace-contract
tag: link

edge: floor-link
from: weaver-coordinator
to: weaver-traits

edge: floor-link
from: weaver-coordinator
to: weaver-types
```

The seams to the organs carry no records here, and the state seam is the one
socket seam that does. The organ rule of Document Format section 4 puts an
organ channel's declaration on the organ's side, so the boundary, residency and
coordination seams each resolve through their contracts with no record
declared here on any organ's behalf. **The decode and classify seams are not
organ channels**, per `weaver-spu-PRD` sections 13.2 and 15.2, so that rule does
not reach them and the Format's other branch does: on a seam with one asking
party the asker declares, and this crate is the asker on both. Their records
stand in `weaver-spu-PRD` section 6 all the same, each contract's section 0
putting the edge on the organ's side in its own words. **That is a disagreement
between the Format and the corpus, named here rather than settled.** A contract
does not decide a notation question the Format owns, per G2, and a charter act
that amended the Format to match would be the same level violation running the
other way, so the placement is owed a ruling and this document declares no
record that would double either edge. The state seam is a member seam rather
than an organ channel, the asking side declares, and its record stands in the
dependency block above with `weaver-coordinator-state-contract` as its `via`. A
seam without the contract that governs it fails G3 rather than passing
incompletely, and none is in that state now. The diagnostic member was the last
one that was, its relation standing while its edge waited on
`weaver-coordinator-diagnostic-contract`, and the contract, the edge and its `via`
landed together 2026-08-27 as the paragraph above said they would. The seams as
they stand: the boundary seam, named turn ingress until the egress ruling gave it
a second direction, resolves through `weaver-coordinator-gate-contract` as of the gate
pair's merge on 2026-08-01, and the SPU's three through
`weaver-coordinator-spu-contract`, `weaver-coordinator-spu-decode-contract` and
`weaver-coordinator-spu-classify-contract`. The loop seam resolves through
`weaver-coordinator-loop-contract`. No record is declared for it here, its asking side
being the loop and not this crate.

The coordination seam is no longer in that state. `weaver-admin-coordinator-contract` is
written and declares the seam from admin's side, per the Document Format rule that on
an organ channel the organ declares. That contract is the `via` this seam
resolves through, and no record is declared here on admin's behalf.

## 5. Trace authorship and custody

The trace is the primary artifact and this crate authors it. Three rules govern
that, and they are separable.

**Verification sits outside the loop, on latency grounds alone**, absorbed here from
`verification-placement` on 2026-08-23 when that document was retired into this one.
The placement says nothing about verification's importance. It is the loop's own cost
model applied: a check on the hot path is paid on every event, and the loop's named
purpose is processing meaning rather than auditing it.

**What holds instead is split by when it runs.** At author time, the vocabulary
guard: this crate authors every event and enforces the kind-to-payload pairing and
the payload's conformance at the one submit call, which is where the splice's opacity
is paid for. After emission, the observability consumer: the record leaves through
admin's egress and faithfulness is checked where the record lands, **outside the
process whose account it is.**

**Corrective mechanisms are allowed for and none is built.** Nothing here precludes
admin-level sockets for verification, remedial context, or other correction. What is
ruled is that such mechanisms and their monitoring are external and secondary to the
loop's named purpose. One consistency fact binds any of them: the coordination seam's
contract guarantees that no directive carries work of any kind, **so a
corrective-context path cannot ride the existing admin seam.** It arrives as a new
socket under a new contract, which is the feature-add pattern this corpus already
mandates. **Nothing is reserved for it meanwhile: no slot, no field, no dormant
party.**

The security model this rests on is the apex's role-scoped socket handoff and is not
restated here.

These rules defend against one adversary, the model reaching for its own trace
through legitimate operation, whether an elected tool call or a recall path that
renders the record back into context. Against that adversary the walls below are
complete, because the model receives only what the coordinator loop hands it. They do
not defend against a compromised coordinator loop. Owning the deterministic engine is
owning the agent, and no trace custody changes that. That risk is bounded where
multi-agent isolation is bounded, at the operating system, by uid separation and least
privilege. Custody stops what the model can reach through normal operation. The
kernel stops what a compromise would reach. Neither asks the model to be
trustworthy.

**The coordinator loop authors, components report.** No other component writes to the
trace. The SPU returns its generation and measurement payload tagged with the `turn_key`
it was given, and the coordinator loop writes `model.request`, `model.output`, and
`model.measurement`. The coordinator loop writes `turn.started` and `turn.closed` around
every turn, the message events, and the tool-call events. It records the
`load` event that opens each run, which for a session's first run is both that
session's first entry and the record of `weaver-admin`'s initial contact. One
emission per event,
authored against the durable event schema, feeding the outbound stream and the
working structure together.

**Sole writer means the coordinator loop authors whatever occurs, and filters nothing.**
`weaver-trace-PRD` section 5 carries no recording level since the ruling of
2026-08-02, so there is no class of event the coordinator loop declines to emit and no
policy for it to apply on the recorder's behalf. What an operator elects at load
governs what the agent produces, the residual readout being the reference case, and
the coordinator loop authors what production yields. A later run finding the file
changed adopts the new value as its own load condition, which is the mechanism working
rather than a conflict to refuse.

```graph
edge: writes
from: weaver-coordinator
to: session-record
```

**One emission, one rendering, two holders.** The outbound stream and the working
structure hold the same canonical rendering of the same authored emission, per the
ruling of 2026-08-01 that retired the relational projection: nothing is derived, so
nothing can diverge and no reconciliation is owed. The durable event schema is the
only schema, and there is no second representation and no view this program takes
responsibility for: a consumer who wants rows, an index, or a front end builds one
on the output, on the consumer's own compute.

**The turn path waits on the sink only under the service's `hold` setting.** The
coordinator loop reads its own trace from the working structure in RAM. Even a fast sink
is too much latency to block a turn on, so the stream write runs off the hot path and a
failing sink never slows the interior read. The two are failure-isolated. Under pressure
the stream side reports its growing queue rather than absorbing it, `weaver-trace-PRD`
section 4.2 leaves it no cadence to elect and no window to tune, and what happens past
the sink under a full buffer is the service's setting, which Weaver Web owns
(`weaver-admin-operator-contract` sections 8.5.2 and 8.5.4). **A turn waits on the
record at two points and no others**: before it begins, while the service holds the
agent (`hold` until `go`), and inside it, at a record's submit, only where the service
has stopped reading past its full buffer and the recorder's queue has filled behind it
(`weaver-trace-Spec` section 6; `weaver-coordinator-Spec` section 4). Both arise under the
`hold` setting alone: under `mark_gap` the service never holds and never stops reading,
and no turn waits (`weaver-admin-operator-contract` section 8.5.2). It may never shed
silently, because the trace is measurement data and a silently partial account renders a
plausible and wrong story of the turn. A line the service holds and Weaver Web has not
yet taken is lost where the service stops or dies or the machine loses power
(`weaver-admin-operator-contract` section 8.5.5), as the writer's queue is lost at the
worker's death.

**Custody is structural, not policy.** The stream's sink is connected by
`weaver-admin` under root, the role's principal, to the weaver-admin service's intake
(`weaver-admin-Spec` section 5), and the record the stream accumulates lives past it:
the service holds it in RAM until Weaver Web has stored it
(`weaver-admin-operator-contract` section 8.5). So the record is readable there with
no coordinator loop involved, replay and audit are acts over Weaver Web's store, per
`weaver-admin-PRD` sections 7 and 8, and the agent that produced it holds nothing of
its own.

**The agent holds no route to the sink, twice over.** The first lock is the service's
admission: it admits the intake from root's uid alone and sends the worker nothing on
it but the two flow lines `hold` and `go`, so a tool the agent elects, the shell above
all, can neither open an intake nor read the record back. The kernel's peer credential
decides before anything else is consulted. The second is the descriptor discipline.
**The coordinator loop never resolves a trace path.** The descriptor is connected by a
`weaver-admin` principal and passed to the worker over the coordination socket using
`SCM_RIGHTS`, so the coordinator loop receives a handle, never a path, and writes
through it. The agent is never told the name and could not act on it if it were. Neither
lock is redundant, because they answer different adversaries. The service's admission
stops the agent's tool surface from reaching the record. The descriptor discipline stops
the coordinator loop from being the leak, since a component that never resolves a path
holds no path to disclose and cannot be induced to open one. The write capability rides
the descriptor rather than a mode, so custody takes nothing the agent needs for its own
home directory and work.

**The trace descriptor is close-on-exec, and the crate is broken without it.**

Without `O_CLOEXEC`, the trace descriptor would cross every later exec: the coordinator
loop forks its organs, the gate among them, and the gate forks a shell per tool call
(`weaver-gate-Spec` section 8), so a writable handle to the trace would reach the gate's
image and from it every shell, and the agent would write into its own audit record
through a descriptor requiring no path and passing no check.

The flag rides the descriptor and does not cross with a passed handle, so the
receiving call is the only place it can be supplied and supplying it is this crate's
obligation rather than the sender's. `weaver-admin-coordinator-contract` section 5 holds
that obligation.

It is invisible at runtime until exploited, and a test that opens a trace normally
will never see it. **It is not reachable by a compile-time pin.** A behavior on the
receive path is not a type property. What a pin does reach is the shape of the
receive: one receive site, taking no flag argument, returning a handle the rest of
the crate cannot construct another way. That pin is real and it is a different claim.
The flag itself takes the perturbation-verified test of apex section 11, and the test
counts only when it has been watched to fail with the flag removed.

**What this crate itself raises, which the organs' enumerations cannot
cover.** The coordinator loop is an organ too, per apex section 5.4, the one whose
domain is coordination, so the `fault` event's case set is incomplete without
its sources and they are named here with the organs': the recorder surfacing
commit pressure while the sink stays writable, a stream write failing against
a live process, an organ's death observed as channel closure after the
enter aggregate was answered, and a message-kind record of its own working
structure that does not decode at assembly, the hole authored as the fault it
is rather than handed to the model as context, and a seated identity prefix
whose `recall` the record cannot account for. The third is why this enumeration cannot be
derived from the organs' own: a dead party is exactly
the one that cannot report, so the SPU's cases at `weaver-spu-PRD` sections
13.10 and 15.6, one set per submodule since the classify submodule raises its
own, and the gate's at `weaver-gate-PRD` section 13.4, are silent about their
own deaths by construction, and the coordinator loop's observation is the only account
there is. The fourth was authored by the built crate before it was named
here, which is the enumeration read against standing practice and found one
short: the assembly fault predates the case set's typing and no case of the
three covered it, so the charter records the condition its crate already
raises rather than leaving the record's one unclassified fault standing.

**The fifth is the enumeration read against the seated prefix, and it is
named for the same reason the fourth was.** The enter asks the member for the
prefix it seats and records the answer as a `recall` before the open is built
from it, per `weaver-trace-Spec` section 3, and a recall the recorder will not
take is this crate's own observation with nowhere to go: the prefix is seated
at the session's open regardless, and a dropped miss leaves the record with no
account of what the model received, which a replay reads as a divergence it
then blames on the model. So the miss is the fault `identity_prefix_unrecorded`,
one case for the hole and not its cause, and the load is not refused on it: a
run that has already bracketed does not die on a record it could not write,
so what is owed is the account rather than the abort, best-effort where the
recorder is what failed. Until the operator's ruling of 2026-10-06 (later,
#1) the case also named a load's own authoring of the prefix it seated, and
the identity door's refusals on that authoring; a load authors no prefix
since that ruling, the prefix's text standing on the trace in its seed's run
(admin's `install-state` verb, on the operator's ruling of 2026-12-02) and in the save
point the load's lineage names, and the door's refusal at the seed is the
seed's own refusal, per `weaver-coordinator-Spec` section 6.

**The sixth is the unwind's containment of the agent's `tools/` cgroup**
(`weaver-admin-Spec` section 6.1, #111, on the operator's ruling of 2026-10-15).
Every leave lowers the gate and then sweeps `tools/`, the coordinator loop's own write
of its `cgroup.kill` or one pidfd-pinned pass over its processes, and where the gate
lowered cleanly while that write and that pass both failed, no kill reached what
`tools/` still holds. That is the fault `tools_containment_undelivered`: the processes
left unsignalled are held by the run end's kill of the agent's cgroup (6.1, C2), and the
leave answers `Left` all the same. It is not an organ's death, which the gate's
lowering was not, and naming it as one would record a death that never happened in
the record that is this program's primary artifact.

**The seventh is a broken pass of the loop** (`weaver-coordinator-loop-contract` section 4,
on the operator's ruling of 2026-12-02). The relay alone sees a loop's frame break the
grammar, its bound expire or its channel end, and the loop, being the party that
broke, cannot report it. That is the fault `loop_broken`, carrying the break's reason
line, authored directly before the turn's close, which is how a reader tells a broken
pass from a refused one: both close `Stopped { reason: loop }` and both keep service,
the broken loop replaced by a fresh copy unless a leave is held (the operator's approval
of 2026-12-28). **A pass a directive or a fault had already halted keeps
its halt's close** when it then breaks: the `loop_broken` fault stands before that close
instead, as `weaver-types-Spec` section 4 and `weaver-coordinator-Spec` section 6.1 state.

**The eighth is a fresh copy of the loop that did not start**, on the same approval. The
coordinator loop alone starts it, and the loop that is not there cannot say so. That is
the fault `loop_not_started`, turnless, carrying the reason. The agent stays loaded, and
the next message tries once more. The loop of a load that does not start is the same
fault, and that load is refused.

**The ninth is the agent's state that stopped**, on the operator's approval of
2026-12-28. Where the tee is lost or the state seam died, turns go on and nothing later
is remembered or saved. Only this crate sees it, and until this case only a refused save
point said it. That is the fault `state_lost`, once a run, after the turn's close that
finds it (`weaver-coordinator-Spec` section 4).

With these nine named the corpus-wide case set closes across all three
organs, and the payload's shape is the trace act's to elect against it.

**The coordinator loop reads, the model does not.** The coordinator loop reads the trace
continuously, because the working structure is its own copy of the record and every
prompt assembly is a read of it. That is work inside the coordinator loop on its own
state. Sole broker names the coordinator loop holding the only handle, not a service it
offers the model. There is no model-facing read path, and the pin in section 2 is what
keeps that true: trace content reaches the model as the rendered message sequence and in
no other form. This is what apex section 4 means by writing the trace where the agent
cannot reach it, stated precisely. The record leaves the agent's machine through the
weaver-admin service, the tool surface has no path to it, and the model has no path to
the content.

## 6. Children

Specs to be written against this charter once the PRD set is ratified. Named here
so the set is bounded, not drafted here.

- The extension seam where loop 1 composes, and the machinery it composes
  against.
- Prompt assembly, including the per-model scaffolding this layer is re-erected
  from for each decoder integrated into the SPU.
- The tool system and the execution context.
- Activity control, covering stop, cancel, and interrupt.
- Trace authorship, covering the event set this crate writes and the descriptor
  discipline of section 5.

Contracts this crate is party to are written with the PRDs of their other parties,
one per seam in section 4, and are not children of this document.
