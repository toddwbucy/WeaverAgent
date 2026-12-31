# weaver-gate / world - contract

**Status:** MERGED. In `main` and the source of truth. Written on the human's
ruling of 2026-08-01: the two external boundaries take contracts before any Spec is
written, this document and `weaver-admin-operator-contract` in one act, and both
are blockers on the Spec phase. One party is an external principal rather than a
crate, the second instance of the category that ruling settles.

**Date filed:** 2026-08-01
**Document ID:** `weaver-gate-world-contract`
**Parent:** `weaver-agent-PRD`, invariant 5.3
**Editorial:** Per the Working Rules.
**Landing PR:** #533

---

## 0. What this document is

The agreement over the client socket: how the world reaches a loaded agent and how
the agent's responses return. It governs the boundary `weaver-gate-PRD` section 2
names, and it is read alongside that charter and `weaver-coordinator-gate-contract`.

Three parties act at this boundary and only two sign. The client speaks, the gate admits
and relays, and the coordinator loop interprets. The gate stays opaque per its charter,
so the framing of section 2 is an agreement between the client and the coordinator loop
that the gate carries without reading, delimiter and octets, never fields. The
coordinator loop is bound to this page through `weaver-coordinator-gate-contract` when
the token workflow charters the turn exchanges, and this document does not restate that
seam.

**The filename carries the `-contract` suffix like every contract,** per
`weaver-admin-operator-contract` section 0, whose naming correction of 2026-08-01
this document shares.

```graph
node: weaver-gate-world-contract
kind: document

edge: party
from: weaver-gate-world-contract
to: weaver-gate
```

The second party is the world: a local client principal admitted by the boundary
predicate. The graph carries no node for a principal outside the program, so the
party is named in prose and the missing category rides
`weaver-admin-operator-contract`'s register entry rather than taking a twin.

**So no seam record names this document as its `via`, and that is the party list
above read out rather than a gap in it.** Stated here as of 2026-09-16, because
`weaver-web-PRD` carried such a record until that date and a later reader with the
same client in hand would write it again. A seam is declared from the declaring
side and its `via` names the contract governing the pair, so a record naming this
page asserts that the crate at its far end signed it. None did, the far end of
this boundary being the world. A client is built against this page and nothing
else, per section 2, which is the same fact from the client's side: the page owes
it an interface and the page binds it to nothing. The category a client falls in
is the world, and a crate that happens to be a client is an instance of that
category rather than a party alongside it.

**What the deleted record was reaching for is real and is stated where it belongs.**
`weaver-gate-PRD` section 2 has the world dialing and this crate binding and
accepting, and `weaver-web-Spec` section 1 (`git show
112bc65:docs/crates/weaver-web/weaver-web-Spec.md`, in the web's own repository since
2026-09-26) has that crate reaching the agent exactly as an outside consumer does, a
socket dialed by path. Both crossings are this boundary working. **What neither carries
is a seam edge, and the absence is the graph's rule rather than a ruling that the
boundary is not a seam.** A seam edge runs between two crate nodes, the far end of this
one is the world, and the graph carries no node for it, so the `party` edge above is the
whole of what the graph can hold here. `weaver-admin-PRD` section 6 says the same of its
own two outward boundaries and names this page as the shape they share, so a later
reader meets one reading rather than two. **The world at this boundary is a local
principal**, per the party prose above and the named local Unix sockets of
`weaver-gate-PRD` section 2, so a client stands on the box the agent runs on by
construction and no document owes a placement clause to put it there.

## 1. The channel

The named endpoint the raise directive carries, named by admin's start step, supplied by
the coordinator loop and bound by the gate, per `weaver-gate-PRD` section 2. **What kind
of endpoint it is and where it lives are the Spec's**, and a consumer needs neither: it
is given the name and finds a listener there. The access rule beside it is the
operator's, so what the world meets is a door the program placed and a predicate the
operator wrote. **From the loop seam's version 7 the operator writes it as routes**
(below). It exists from the raise until an unload closes it, at the quiesce of a
graceful unload or the lower of a forced one, and at no other time: a dial before ready
or after that close finds no listener, which is the boundary the lifecycle protects.

**Admission is by verified peer identity.** Every connection carries a principal
identity **the channel authenticates rather than the caller asserts**, and that
identity is judged by the `authorization-predicate` of `weaver-types-PRD` section
2.2, admitting front-end principals only. **The predicate excludes the agent's own
principal**, so an elected tool cannot dial the agent's own mouth and prompt it
through its own front door. Whoever connects gets to converse with the agent and gets
nothing else.

**The world at this door is one declared caller per box**, on the operator's rulings of
2026-11-10: `weaver-gatecon`, the box's system account that runs gate-con,
which an agent's access rule names alone. **It reaches the endpoint by the agent's gate
group**, `weaver-<agent>-gate`, the group of the door the endpoint stands in, and never
by the agent's own group, per `weaver-gate-Spec` section 3 and `weaver-admin-Spec`
section 6. Neither the operator's uid nor root is in such a rule, and the operator holds
no gate group. A rule may name the operator's uid as well only where the operator joins
the agent's gate group, which admin's validate checks. An agent laid before the gate's door has no gate group, and its
load refuses naming it. The box's admin-con account, `weaver-admincon`, and the
weaver-admin account, `weaver-admin`, are in no gate rule either, per
`weaver-admin-operator-contract` section 0, so no account reaches another's door. Many
people and many turns are WeaverWeb's to carry over gate-con's one admission, per #70
item 1. **The rule names one caller by `deploy/create-agent.sh`'s convention, and
nothing refuses a rule naming more**: enforcing it in code is later work under #70.

**Every source is declared to a loop, and the access rule is derived from the
routes**, on the operator's ruling of 2026-12-16 at about 17:25 UTC: "Input from the
gate should ALWAYS be explicitly declared for processing. Input comes in and is pointed
at an existing set of actions, those actions may or may not trigger other actions, but
any input not labeled for processing is rejected at the gate."

- **A route names a source and a loop** (`state-management-spec-15` VB-ROUTE): a
  caller's uid, or a group its peers hold, and the agent's laid loop that the caller's
  turns run. The operator writes the routes in Weaver Web, and they are rows of the
  agent's state. The first route that matches a caller wins, so a caller gets exactly
  one loop.
- **The access rule is the routes' callers**, derived by the coordinator loop at load
  from the routes it reads, and handed to the gate (`weaver-coordinator-gate-contract`
  section 2). A peer no route names fails the predicate and is refused before any byte
  of its ask is read, as every refused peer is. There is no default route and no
  fallback.
- **The match is on the verified peer alone**: its uid and its groups as the channel
  authenticates them, never the content of a line.
- **Routes per application wait on more than one caller per box** (#70). While gate-con
  is the one declared caller, every client behind it gets gate-con's one loop.

**The mechanism is the Spec's.** What this page requires is that the identity be
verified by the channel rather than claimed in the message, and that a peer failing
the predicate be refused before any byte of its ask is read. What supplies that
verification is a property of the substrate the seam runs on and is named in
`weaver-gate-Spec`. **A consumer builds against the property and not against the
mechanism**, which is what lets the same page stand if the substrate changes.

## 2. What crosses in, and its format

One turn's work: a prompt. **The format is newline-delimited JSON, UTF-8, one request
per line.** The field list of a request is the Spec's, and so is the line's
bound. The framing is this document's,
because a client is built against this page and nothing else.

The gate does not parse the line. Delimiting and meaning are the coordinator loop's
question, and the gate relays octets in order, per its charter's opacity rule. A line
that does not parse as one JSON value is a refused turn, and the refusal returns by the
path the line took.

**No line enters the system prompt.** The system prompt is state, on the operator's
ruling of 2026-10-06 (#1), and it enters state through admin, never through this
boundary, on the operator's ruling of 2026-12-02: "The only thing that... goes in and
out of GateCon is anything that's coming from the outside world." The prompt arrives over
`weaver-admin-operator-contract`'s `install_prompt` ask, or from a root shell, as
admin's `seed` verb, which stands a run under the `Seeding` binding with no gate raised
(`weaver-admin-Spec`, `weaver-coordinator-Spec` section 6.1). **A request that carries
`role`** is a refused turn from every dialer, by section 3's path, the refusal naming the
role in its JSON rendering, quoted to at most 256 octets and marked where cut, and the
connection stands.

**A request may name its conversation and its person**, on the operator's approval of
2026-12-29, each a member beside `text` and each optional:

    {"text":"...","conversation":"garden","person":"pe-0123456789abcdef"}

- Each is a string of 1 to 64 bytes of ASCII letters, digits, `.`, `_` and `-`. Any
  other value refuses the line, naming the member.
- **`conversation` wins over the channel's setting** (`weaver-admin-operator-contract`
  section 8.19), which stands for a line that names none.
- **`person` is the client's word.** The channel verifies the account that dials, and
  many people stand behind one account, so the account answers for the name. A client
  sends the key by which it knows the person, and never the person's own name: what it
  sends stays on the record and in the agent's state.
- **Neither admits anybody to anything**, and neither chooses the loop: section 1's
  match stays on the verified peer alone. Neither is shown to the model by this page.

**A request may name the run it is meant for**, a member `run` beside the others and
optional too, a string of 1 to 128 bytes:

    {"text":"...","run":"<run>"}

- **Where it is there and is not the run that serves, the line is refused.** No turn
  opens, no loop meets the text, and the close is
  `{"kind":"refused","reason":"the line is meant for another run"}` with its
  `exchange`. A value out of its bounds refuses the line, naming the member.
- **It is judged when the line's turn would open**, and not when the line crosses, since
  a line may wait behind a turn, a fork's beginning or a fork's end.
- A line that names no run is served as before, by whichever run stands.
- The name is the one that a close carried (section 3), or the one that the agent's
  trace shows. The refusal does not tell which run serves: the client looks, and shows
  its person what changed before the words are sent again.

It guards a talk from words that were meant for another: after a load that came between,
and at each edge of a fork (`weaver-admin-operator-contract` section 8.23).

**A line may be a report and not a request**, on the same approval. It says that the
client holds a reply:

    {"delivered":{"run":"<run>","exchange":{"opener":"gate","ordinal":5}}}

`run` and `exchange` are the ones the reply's close carried (section 3). The line holds
nothing else. It opens no turn, no loop meets it, and it is owed one answer as every
line is. **Holding the reply is what it says**, and not that a person has read it. A
client may send it on the connection the reply came by or on a new one, and a client
that sends none is served as before.

**Specified, not yet built:** the channel's setting, which waits for the loop's code act
D4b (`weaver-trace-Spec` section 3). Until then a turn whose line names no conversation
is recorded with none.

A build that does not take a member, or takes no report, refuses a line that carries
one, by the rule on an unknown member. This page names no version, and a client
does not find out by trying: **a client that comes by gate-con reads the capability
`line_names` in its hello** (`weaver-link-Spec` section 7), and sends `conversation`,
`person` and `run`, and a report, to an agent whose gate-con states it and to no other.
A client that dials the gate itself is set up by the operator who runs it.

## 3. What crosses out, and its format

The turn's close: one JSON line per turn, carrying the response, or carrying the
close reason where no response exists, a stopped turn closing with the stop reason
marked in its place per the grammar of the basic loop. The close names its kind, so
a client can tell a clean close from a stopped one without reading anything else.
An answered close whose generation was cut short carries one more member,
`finish`, and carries it only then: `"length"` where the generation was cut at the
turn's token limit, and `"capacity"` where it was cut because the agent's context
filled, its last generation stopped at the model's capacity and the turn closing
clean, with no stop directive or forced unload cutting it (the operator's ruling of
2026-12-02). Absence means
the model reached its own end, so a client renders a cut answer as cut and pays
nothing on the whole ones.

**The response is the reply the source's loop ends the turn with**, as the loop wrote
it. The agent puts no answer into English, and a loop that answers in STE answers the
client in STE (`state-management-spec-15` section 1).

**A close that answers a request is one of four kinds.** The agent's loop chooses
`answered` or `ended`, or `stopped` by refusing its turn, since the end of a turn is the
loop's to declare (the operator's ruling of 2026-12-02,
`weaver-coordinator-loop-contract` section 0):

- `answered`, carrying the response as `text`: the turn closed clean with a reply.
- `ended`, carrying no response: the turn closed clean and the agent's loop chose to
  answer nothing, `{"kind":"ended","run":"<run>","turn":"<turn>"}`. It is not a stop
  and not a refusal: nothing went wrong, and nothing was said.
- `stopped`, carrying `reason`: the turn ended without its loop's answer, by the
  operator's stop, the agent's unload, a refusal or a fault of the interior's, a hold
  that ended without a person's release, or the agent's loop refusing the turn, breaking
  in it, or asking past its decode cap and giving no reply, the reason naming which. The
  last reads `the agent's loop reached its limit of 8 decodes in one turn`, with the
  loop's own number (`weaver-coordinator-loop-contract` section 2.2). A loop that broke answers `the agent's loop
  failed`, or the reason of what had halted the turn before it broke, such as the
  operator's stop or a refusal, and the agent serves the next request
  (`weaver-coordinator-loop-contract` section 3.3, invariant 10). **An answer too long
  for one message to the gate** answers `the answer is too long to send in one message`:
  the turn closed clean, the record holds the answer whole, no part of it is sent, and
  the agent serves the next request. **An answer of 8,108 bytes always fits**, whatever
  the bytes and the names are, since JSON spells a control character in six. Of text that
  JSON does not escape 48,650 bytes always fit, and 48,973 with the shortest names.
- `refused`, carrying `reason`: the request was refused and its work never ran, by
  section 2's rules or the agent's state. An agent whose loop broke and whose fresh copy
  did not start answers `the agent's loop did not start`, naming no turn, and tries once
  more at the next request.

**A report has two answers**, on the operator's approval of 2026-12-29: `noted`,
`{"kind":"noted","exchange":{...}}`, where the record holds the reply's end, and
`refused` with its `reason` where the report names another run, or a reply that this
caller was not given or has reported before. A client sends no report of a `noted`.

**Every close carries `exchange`**, on the same approval, the ID under which the line it
answers crossed: `{"opener":"gate","ordinal":5}`, a `refused` close and a `noted` one
included. It counts within the run. On a `refused` close it is the one thing by which
the line can be found on the record, which holds the first 1024 such lines of a run
(`weaver-coordinator-Spec` section 6.2).

**A close that answers a turn names it, and names the run that turn belongs
to**, per `weaver-gate-PRD` section 1, so a client can refer to a turn rather
than only receive one. Both cross because one does not identify: a turn key
counts within its run and restarts with the next, and the run reference is what
distinguishes runs. A turn refused by the interior carries them like any other,
that being the close a client is most likely to need to name.

**A close that answers no turn names none, because there is nothing to name.**
A line that does not parse as a request is refused before any turn opens, so no
turn exists for the close to identify and the close says only what it is. The
distinction is the client's to read and is worth the reading: a named close
reports what became of a turn, and an unnamed one reports that a line never
became a turn at all.

**They are labels and not keys to anything.** Neither admits a client to any
seam, every seam authenticating by peer credential and none accepting a name as
a reason, and neither reaches the record, which streams to Weaver Web on the far
side of a sink this boundary never touches. What crosses is the ability to
refer.

The crossing delivers and does not clock. A response returning through this socket
belongs to a turn already closed in the record, per `basic-inference-loop` section 4,
so a client that never receives its line has lost a delivery and not a turn. **Section
2's report is how the record learns that a reply arrived.** Without it the record says
that the reply went out, and no more.

**One line in and one line out is the resting shape, and streaming is deferred.**
Streaming, partial output, and whatever else elaborates the response path arrive when a
client needs them, as extensions to this page rather than replacements of it.

## 4. Ordering

- Order is preserved per connection, in both directions.
- A response returns by the path its request took, and by no other.
- One turn is in flight per agent, per the basic loop, and a second request
  waits rather than being refused. The token workflow's gate act of 2026-08-02
  settled it: clients may speak at once, the gate relays each as its own
  exchange, and the coordinator loop serves them one at a time in arrival order, per
  `weaver-coordinator-gate-contract` sections 2 and 3. A client is owed order on
  its own connection and is promised nothing across clients. From an unload's
  start a waiting request is refused rather than served, per section 5.

## 5. Failure

- A peer that fails the predicate is refused at accept, before any content is read.
- **What a dialer sees, state by state**, per the lifecycle state table approved by
  the operator on 2026-10-09, recorded on #1, whose text is `weaver-admin-Spec`
  section 3, and `weaver-coordinator-Spec` section 6. No request the gate admitted is
  dropped unanswered and unrecorded while the agent's worker lives (I5).
  - **The worker dying** (any state): every connection, the one whose turn is running
    and any waiting behind it, closes unanswered. The record ends there unclosed, a
    turn started and never closed being the trace's account that its request was not
    completed, and the agent's next load records the reset (`weaver-admin-Spec`
    section 3, S8b and I5).
  - **Serving, at rest**: the request is admitted and its turn runs (S2 x dialer
    request).
  - **Serving, a turn in flight**: the request is admitted and queued behind the
    turn, and served after it (S3 x dialer request).
  - **Unloading, gracefully** (S4 and S5), with no time limit unless the agent's
    declaration sets one, `force-unload` being the recourse: once the agent stops listening a dial finds no
    listener, and a connection that has sent no request is closed. While a tool call
    of the turn in flight is still being interrupted, the agent still listens: a dial
    then connects, and its request is refused as the unloading below, once the tool
    call has ended. A request whose turn is running gets that
    turn's answer on its connection, the turn finishing what it can without further
    input; a tool call it had out is interrupted and the turn closes there, its
    answer given, unless the call's result had already come back, which stands
    and is delivered to the turn (the first outcome wins). A request the gate received and the agent had not started is
    answered on its still-standing connection with the refused close naming the
    unload, `{"kind":"refused","reason":"the agent is unloading"}`, which names no
    turn, and the refusal is recorded as `Unloading` (S4 x dialer request). Lines a connection sends after the gate stopped reading it
    are never read. The agent then runs one wind-down turn of its own, which answers
    no dialer.
  - **Lowering, and after** (S6 onward): the gate goes down only after the answers
    above are written, inside the bound `weaver-coordinator-Spec` section 6 names; a
    client that has not read its answer when that bound passes loses the delivery,
    not the turn, per section 3. From then a dial finds no listener: connection
    refused, by absence and not by a typed answer.
  - **Unload stopped at its save point** (S9): the run stays loaded with the hook
    lowered until the operator retries the unload or forces it, so a dial finds no
    listener (S9 x dialer request).
  - **Forced unload**: the listener and every connection close at once with no
    answer, once any tool call of the turn in flight has been interrupted (until then
    the agent still listens: a dial connects, and its request is recorded refused as
    `Unloading` when the gate closes), the turn in flight cancelled and recorded as a stop naming the unload,
    and every request the gate admitted and the agent had not started is recorded
    refused as `Unloading` (`weaver-admin-Spec` section 3, the forced unload; I5). A force that
    joins a graceful unload closes every connection still standing the same way.
- **A fork stands** (`weaver-admin-operator-contract` section 8.23): the listener and
  every connection stay. While the fork is made or ended a request waits, as behind a
  turn. While its turns are fed, and where they did not all come out again, a request is
  answered on its connection with the refused close,
  `{"kind":"refused","reason":"the agent stands in a fork"}`, which names no turn. Else
  it is a turn of the side run, for every caller whose line names no run or that one. A
  line that names the real run is refused by section 2, whatever the fork does. So is a
  report of a reply that the real run gave, and the client sends it again after the
  fork.
- **The model gone** (the agent's model process died, the agent standing until it is
  unloaded): a turn in flight closes as a failed turn, its answer an error; a request
  after it is answered on its connection with the refused close
  `{"kind":"refused","reason":"no model is resident"}`, which names no turn, and is
  recorded as a refusal carrying `NoResidency` (`weaver-admin-Spec` section 3, ruling
  (B) of 2026-10-09).
- A line that does not parse is a refused turn, per section 2.
- **A report that is late or lost costs the reply nothing.** One that comes during a
  turn waits as a request does, and is recorded after that turn. One that was in when an
  unload began is recorded and answered `noted` in the drain. One sent after the gate
  stopped reading is never read, and one for a run that is over is refused. The reply
  then has no end on the record, which reads "not known", and nothing sends it again.
- A line that exceeds the Spec's bound with no delimiter found has left the
  framing, and the connection closes at that layer, below any turn: nothing
  was refused because nothing was ever a line. The bound is inclusive, a
  line of exactly the bound followed by its delimiter being legal.
- A gate death mid-turn is the loss of the delivery and not of the turn: the record
  holds the close, and what the coordinator loop does with the death is the coordination
  seam's, per `weaver-coordinator-gate-contract` section 5.

## 6. Prohibitions

**On the client.** It holds no channel to the program but this socket. It reaches
nothing past the gate, learns nothing of the interior, and receives responses and
refusals and nothing else.

**On the gate.** It reads no content and translates nothing, in either direction. It
retains nothing about a turn after the response returns. It admits no peer the
predicate does not name, and it does not degrade the predicate to a warning.

**On both.** Neither party carries a fact about the other's interior. The client
does not know what serves it and the gate does not know what a prompt means, and the
crossings above are the whole of what either learns.

## 7. Vocabulary

**Drawn from `weaver-types`:** `peer-identity`, `authorization-predicate`,
`gate-instruction`.

**Drawn from `weaver-traits`:** nothing. The clause is present with that answer
because `weaver-types-PRD` section 5 asks for it even when it is empty.

**Drawn from `weaver-trace`:** nothing, and the close's two identifiers do not
change that. They are the floor's, minted by admin and the coordinator loop and carried
in `weaver-types` shapes, and the record uses them rather than owning them, so
what crosses is the program's own label and not an envelope field. No event
kind, envelope field, or payload shape crosses this boundary, and what the
record holds about a turn is authored inside, by the coordinator loop, on the other side
of the gate.

**They add no draw either**, because neither is a vocabulary definition. The
floor holds them as identifier choices whose representation carries no
vocabulary weight, per `weaver-types-Spec` section 6, and a satellite of that
kind takes no node, so there is nothing here for a `draws` edge to point at.
The claim is about the graph and nothing else: these identifiers do cross this
boundary, which is what section 3 records.

**The clause above is stated in edge form here**, per Document Format section 4,
which makes `draws` the vocabulary clause a query can walk and is what turns G4 from a
reading into a query. The block sits at the clause it argues rather than in section 0
beside the party edge, per that format's section 6.

```graph
edge: draws
from: weaver-gate-world-contract
to: peer-identity

edge: draws
from: weaver-gate-world-contract
to: authorization-predicate

edge: draws
from: weaver-gate-world-contract
to: gate-instruction
```

The turn frame definitions this boundary implies are owed on demand when the token
workflow charters the turn exchanges, and nothing enters `weaver-types-PRD` section
2.3 before that demand fires. **They take no edge until they exist**, an edge to an
undeclared node being the dangling target Document Format section 4 rules out.

## 8. What this document changes elsewhere

- `weaver-gate-PRD` section 10: the client-boundary cell and the wire-framing cell
  close against this document. Landed in the same act.
- `basic-inference-loop` section 7: the wire-framing cell leaves, settled here at
  the delimiter level with the field shapes staying with the spec seat. Landed in
  the same act.
- `WeaverTools-Document-Format.md`: the external-principal party category rides
  `weaver-admin-operator-contract`'s register entry.
- `weaver-admin-operator-contract` sections 0 to 2, `weaver-admin-PRD` section 7,
  `weaver-admin-Spec` sections 2, 4 and 9, `weaver-gate-Spec` section 3,
  `weaver-types-Spec` section 3.1 and `weaver-coordinator-Spec` section 6.1: the box's two
  connector accounts and section 1's one declared caller, on the operator's rulings of
  2026-11-10. Landed in the same act. WeaverWeb's own documents are its repository's to
  change.
- `weaver-coordinator-loop-contract` version 2, `weaver-coordinator-Spec` section 6.1 and
  `weaver-trace-Spec` section 3: section 3's `ended` close and the loop's stopped close,
  and section 2's retirement of the seeding line, on the operator's rulings of
  2026-12-02. Landed in the same act. WeaverWeb's reading of `ended` and of
  `finish: "capacity"` is its repository's to change.
