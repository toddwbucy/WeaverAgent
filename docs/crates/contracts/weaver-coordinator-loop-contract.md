# weaver-coordinator / the loop - contract

**Status:** MERGED. Version 8 of the loop seam, `weaver-loop/8`, on the operator's
rulings of 2026-12-02 (Loop Page v0.3, amendment 2, with the answers to its survey), for
the state write, the planning seat's acceptance of 2026-12-03 of act 4's plan, for the
adapter's scale, the operator's approval of 2026-12-15
(`weaver-spu-adapter-scale-Spec-amendment`, SCL-0 and SCL-1), for the named query, the
operator's rulings of 2026-12-11, and, for the change of a row, the operator's approval
of 2026-12-28, and, for the ask of a further model, the operator's approval of
2026-12-30 (section 0). Version 7, the loops by source and the vocabulary's asks, is
drafted here ahead of its code on the operator's rulings of 2026-12-16 (section 2.5). It
governs the loop seam: how the operator's wires ask the coordinator loop, one socket,
one closed list of asks, and who ends a turn. Merged on the operator's call like every
document.

**Date filed:** 2026-11-25
**Document ID:** `weaver-coordinator-loop-contract`
**Parent:** `weaver-agent-PRD`, section 5.5
**Editorial:** Per the Working Rules.

---

## 0. What this document is

The agreement over the loop seam: how a loop outside the worker hears a turn, how it
asks the coordinator loop, how it ends the turn, what each party may rely on, and how
the seam fails. It is read alongside `weaver-coordinator-Spec` section 6 (the ports) and
the operator's rulings of 2026-11-11 (relay through the harness, a wire is one ask and
one return).

**The coordinator loop is named first because it opens every pass.** The loop opens
every ask inside a pass, and nothing reaches the loop that the coordinator loop did not
send.

**The loop owns the end of the turn**, on the operator's ruling of 2026-12-02:
"WeaverAgent declares the taxonomy of a turn: the kinds of thing a turn can contain. It
does not declare when a turn ends. The operator declares that in the loop, and any
condition in any loop can end a turn with nothing else happening." One pass is one turn.
The coordinator loop opens the turn's bracket when it opens the pass, the loop decodes
as often as it chooses and ends the pass with or without a reply, and the coordinator
loop closes the bracket however the pass ended: "the harness closes every opened turn on
the trace and records why, if the loop fails or never ends it."

**The relay is the worker's one loop**, and from version 7 each laid loop has its own
(section 2.5). Loops are Python, on the operator's ruling of 2026-11-29, and no loop is
compiled into the worker (`weaver-coordinator-Spec` section 1). The worker hands the
coordinator loop one function, called once per turn with the granted `Ports` and the
turn's text. The relay is that function: it opens the pass, and for each ask the loop
makes it calls the `Ports` method this document names. **The coordinator loop authors
every event.** The loop authors nothing and reaches nothing but this socket.

**This document does not draw `weaver-organ-channel`.** The loop is not an organ. It
holds no exchange of its own with admin or with any organ, and the organ envelope does
not cross here. The one piece of organ channel mechanics it takes, the segment series,
is stated in section 2.4 as its own.

**What builds against version 8:** version 2's turn split (the bracket per pass and the
decode port), its relay with the record of every ask, and its board client and runner,
version 3's state write and read (`write` and `read` in section 2.2), and version 4's
adapter scale, `decode`, `flush` and `fullness` each carrying `scale` (section 2.2, the
adapter scale amendment, SCL-1), all of which stand. Then the named query (`query` in
section 2.2): the query port, the relay's row 10, the member's ask and the board's
method, which version 5 took. Then the change of a row (`change_state` in section 2.2),
which version 6 took: the change port, the relay's row 13, the member's `prepare` ask,
the two kinds that record a change and a remove, and the board's method. Then the ask of
a further model (`consult` in section 2.2), which version 8 takes: the consult port, the
relay's row 19, the two kinds that record a consult, and the board's method. Version 7
is drafted in section 2.5 and is not built. **The version is the runner's and the
relay's, not the wire file's.** The runner sends the `hello` with its own version
(section 7), and a wire file names none. A runner of another version does not run under
this relay: its `hello` names the other version and the load refuses it (section 3.1),
so a runner and a relay installed out of step are refused at the load and not broken in
a pass. **An agent that stands loaded keeps the runner and the worker it was loaded
with**, and meets the new ones at its next load. A copy of its loop started after the
runner under it was replaced names the new version to the old relay and is refused
(invariant 10), so the operator unloads an agent before its binaries are replaced. A
wire file written for version 2, 3, 4, 5 or 6 runs under version 8's runner unchanged:
every ask of those versions keeps its row's meaning, and the board sends `scale` `null`,
the declared scale, on `decode`, `flush` and `fullness` where the wire file names none
(section 7). A frame written for version 3 sends those three asks without `scale`, and
breaks (section 4), so a frame fixture carried forward adds `"scale": null` to each of
the three.

**The relay names only what it can see.** Every break in section 4 is one the relay
observes on its own end, and each has a test that fails when the relay stops refusing
it. A rule the relay cannot observe is the loop's, kept and tested in the board client.

## 1. The channel

- **Kind:** one connected `SOCK_SEQPACKET` pair, as every organ channel
  (`channel.rs`:160).
- **Place:** none. The pair has no path, so there is no mode or owner to get wrong.
- **Who makes it:** the worker, before the loop process exists.
- **Who holds it:** the worker holds one end. The loop process holds the other as
  descriptor 3, and holds no other socket. Nothing else can open it.
- **Life:** one pair per load. When the worker closes its end, the loop reads end of
  file and exits. When the loop's end closes, the relay's next read or send fails
  (section 4).

## 2. The frames

Every message is one JSON object in UTF-8, the encoding the organ seams use. **Every
frame carries `kind`.** Each kind's members are fixed. A member outside them, a member
missing, or a member named twice in one object is a break, on both sides. Python's
`json` keeps the last of two members of one name unless told otherwise, so the board
client refuses a repeated member by its own code.

**Integers** are JSON integers from 0 to 2^64 - 1, written as digits with no sign, no
fraction and no exponent. `-0`, `1.0`, `1e2` and `true` where an integer stands are each
a break. A derive over `u64` takes `-0`, so the relay checks integers by hand, and the
board client reads each integer from its literal text. **A temperature** is a JSON number
written with no sign, read as a double, and carried as the decode wire's `f32` rounded to
nearest. `true` where it stands is a break, and so is a value that rounds to infinity.
**A scale** is `null` or a JSON number, read as a double and narrowed to `f32` rounded to
nearest (the adapter scale amendment, SCL-1). A number below 0 is a break, and so is one
that is not finite once narrowed, `1e39` for one. `-0` is `0`. `true` or a string where
it stands is a break. **Strings** hold Unicode scalar values only: an escape that
decodes to a lone surrogate is a break.

### 2.1 The five kinds

| Kind | Direction | Members | When |
| --- | --- | --- | --- |
| `hello` | loop to coordinator loop | `version`, `wires_sha256` | once, the loop's first frame, read when the relay is made |
| `pass` | coordinator loop to loop | `pass`, `text` | a turn begins |
| `ask` | loop to coordinator loop | `pass`, `tag`, `ask`, and the ask's arguments (2.2) | inside a pass |
| `return` | coordinator loop to loop | `pass`, `tag`, `value` | answers one ask |
| `refuse` | loop to coordinator loop | `pass` | ends a pass, its turn closing stopped by the loop |

- **`hello`:** `version` is `"weaver-loop/8"`. `wires_sha256` is the lowercase hex
  sha256 of the bytes the runner read and compiled, 64 characters. The relay compares it
  with the digest admin handed the worker for the laid wire file.
- **`pass`:** `pass` is an integer, counting up from 1 within one load. `text` is the
  turn's text as the coordinator loop received it.
- **`ask`:** `tag` is an integer, 0 to 2^64 - 1, chosen by the loop and unique within
  its pass.
- **`return`:** `value` is the port's answer in the form of 2.2. A return carries no
  ordering promise across tags (ruling 2 of 2026-11-11).

The loop sends only `hello`, `ask` and `refuse`. A `pass` or a `return` from the loop is
a break, though each is a known kind with valid members.

### 2.2 The closed list of asks

A pass asks in whatever order its wires choose. Rows 1 to 10, row 13 and row 19 are
answered by a `return`. Row 11, `end`, and the frame `refuse`, row 12, end the pass and
are answered by nothing. Version 7's rows 14 to 18 are answered by a `return` as well
(section 2.5), and row 19 is numbered past them.

| # | `ask` | Arguments | `Ports` call | `value` | Events the call authors |
| --- | --- | --- | --- | --- | --- |
| 1 | `seated` | none | `seated()` | `true` or `false` | `loop.ask` |
| 2 | `first_turn` | none | `assembled()`, true where absent or empty | `true` or `false` | `loop.ask` |
| 3 | `fullness` | `scale`: `null` or a number (below), present either way | `fullness(scale)` | `null`, or `{"resident": n, "capacity": n, "prefix": n}` | `loop.ask` |
| 4 | `flush` | `keep`: integer, and `scale`: `null` or a number (below), present either way | `flush(keep, scale)` | `null`, or `{"resident_before": n, "resident_after": n}` | `flush` or the refusal, then `loop.ask` |
| 5 | `recall` | `last_turns`: integer or `null`, present either way | `recall(last_turns)` | `null`, or a list of recalled events (below) | `recall`, then `loop.ask` |
| 6 | `shape` | none | `session_shape()` | `null`, or `{"runs": [{"run": s, "kinds": [[s, n], ...]}, ...]}` | `loop.ask` |
| 7 | `decode` | `delta`: a list of messages (below); `sampling`: `null` or an object (below); `adapter`: `null` or a string (below); `scale`: `null` or a number (below); each present either way | `decode(tag, delta, sampling, adapter, scale)`, `tag` the ask's | a generation, or a halt (below) | the decode's messages and model events, its tool rounds, then `loop.ask` |
| 8 | `write` | `key`: a string; `value`: a written value (below) | `write(key, value)` | `true` or `false` | `state.write`, then `loop.ask` |
| 9 | `read` | `key`: a string | `read(key)` | `null`, `{"found": false}` or `{"found": true, "value": v}` | `loop.ask` |
| 10 | `query` | `name`: a string; `params`: an object (below); both present always | `query(name, params)` | `null`, `{"refused": r}` or `{"columns": [s, ...], "rows": [[v, ...], ...], "more": b}`, with `"frame": s` last where the query is a row that holds one | `loop.ask` |
| 11 | `end` | `reply`: `null`, `{"text": s}` or `{"decode": n}`, present either way | none, the coordinator loop closes the turn | no return, it ends the pass | `turn.closed` |
| 12 | the frame `refuse`, not an ask | none | none, the coordinator loop closes the turn | no return, it ends the pass | `turn.closed`, stopped by the loop |
| 13 | `change_state` | `name`: a string; `values`: an object (below); both present always | `change_state(name, values)` | `null`, `{"landed": true}` or `{"refused": r}` | `state.append`, `state.change` or `state.remove` where the member would run it, then `loop.ask` |
| 19 | `consult` | `name`: a string; `messages`: a list in the form of `delta` (below); `sampling`: `null` or an object (below); each present always | `consult(name, messages, sampling)` | a consult's answer, or a halt, a cap or a refusal (below) | `consult.request` and `consult.output`, or `refusal` or `fault`, then `loop.ask` |

- **A `recall` that is too large for the state member's answer returns its newest whole
  turns.** The list does not say so, and the record's `recall` event does, by `omitted`
  (`weaver-trace-Spec` section 3). Where the newest turn alone does not fit the return
  is `null` and never an empty list, which says that the session holds no message.
- **Every ask that is answered is recorded**, on the operator's ruling of 2026-12-02
  ("Each ask writes an event with its name and what it returned"): one `loop.ask` event
  inside the pass's turn, after the port's own events and before the `return` is sent,
  carrying the ask, its tag, its arguments and the value returned, per
  `weaver-trace-Spec` section 3. `end` and `refuse` author no `loop.ask`: the turn's
  close records them.
- **`fullness`, `flush`, `recall`, `decode`, `end` and `consult` carry their arguments
  either way.** `scale`, `last_turns`, `sampling`, `adapter` or `reply` absent is a
  break. A derive over an `Option` takes a missing member as `None`, so the relay checks
  their presence by hand.
- **A recalled event** is `{"kind": s, "run": s, "turn": s or null, "sequence": s,
  "pairs": [[key, value], ...]}`, the members of `Recalled` (`state.rs`). The pairs keep
  the member's order, and each value is the member's string unchanged. In a run that
  plays on, the source's turns carry this run's `run`, and `first_turn` is `false` where
  a turn was fed (`weaver-coordinator-Spec` section 6.1). `turn` is still unique within
  a `run`, and `sequence` is not.
- **The runs of a shape** keep the member's order, the order custody first saw them, and
  each run's kinds keep theirs.
- **`flush` is valid between decodes** as well as before the first: the loop may cut the
  context back after a decode, a rejected attempt included, before it decodes again.
  Its `keep` is recorded on the `flush` event, or on the refusal where the flush is
  refused, and in the `loop.ask`'s arguments either way.
- **Context management is the loop's**, on the operator's ruling of 2026-12-02: "That's
  context management. And context within the rules of context management is KV cache
  management. That is a loops concern." The coordinator loop flushes only when a pass
  asks `flush`, records each flush, and performs or enforces no cut of its own. No ask
  reads a turn-context election, the declaration's `turn-context` retiring
  (`weaver-types-Spec` section 2), and a loop that never flushes carries every turn's
  context into the next until the context fills. A loop that wants a turn to start clean
  sends `flush` with `keep` 0 once for each scale it used (the adapter scale amendment,
  SCL-3). **What the loop reads to choose a scale is its own**: this contract says
  nothing of it, since context management is the loop's (SCL-1).

**A delta, checked by hand.** `Message`'s derive (`weaver-traits` `message.rs`) refuses
no unknown member and takes roles, blocks and empty lists this seam does not, so the
relay reads the delta itself. A delta is a list of at least one message. Each message is
an object of exactly `role` and `content`. `role` is `"system"` or `"user"`. `content` is
a list of at least one block, and each block is an object of exactly `type`, which is
`"text"`, and `text`, a string. **An empty `text` is legal**, since the turn's text may be
empty and a loop may send it unchanged. **A `text` is read as text**: a special token of
the model's vocabulary spelled in it, under either role, reaches the model as plain text
(`weaver-spu-Spec` section 5), so no text ends its own turn or opens another, and a loop
writes no framing of the model's. **The rule does not cover a tag the vocabulary
declares no token for**, such as `<tool_response>` under some vocabularies: that tag is
ordinary text wherever it stands, and a loop that frames a tool's words or a state row
by such a tag cannot rely on it to hold. Each of these is a break where it fails:

- an empty delta, or a delta that is not a list.
- a message with a member other than `role` and `content`, or missing one.
- the role `assistant`, `tool_result` or any other but `system` and `user`.
- an empty `content` list.
- a block of another `type`, a block with another member, or a `text` that is not a
  string.

**A step's sampling** (the operator's ruling of 2026-12-02, ruling 5): `null` decodes
with the load's sampling, or an object of one or both of `temperature` (section 2's
form, at least 0, `weaver-spu-Spec` section 8's range) and `seed` (an integer), and no
other member. A value it names replaces the load's for every generation the decode runs,
its tool rounds included, and the rest of the load's sampling stands. Where it names no
`seed`, each generation's seed is derived from the declared seed, the turn, the decode
ask's `tag` and the generation's round within that decode, on the operator's ruling of
2026-12-09 that the seed is keyed to the loop's ask (`weaver-spu-Spec` section 8.5), so
several decodes in one pass draw distinct seeds whichever reaches the SPU first. A tag
used twice in one pass is a break (section 4), so no two decodes of a pass share a key.
The seed is then as free of timing as the loop's choice of tag: the board client
numbers its tags in its send order (section 7).
`model.request.sampling` records the values each generation used. An empty object, or a
temperature outside the range, is a break.

**A step's adapter** (the operator's ruling 29 of the design v0.5, "Choosing the adapter
for a decode is required, and joins fix 1"): `null` decodes under the load's adapter, or
the base model where the load declares none, as `sampling`'s `null` decodes with the
load's sampling, so a wire file that names no adapter runs as it does today. A string
names a declared adapter, and `"base"` names the base model with no adapter, a name no
declared adapter may take. The adapter a decode names runs for every generation the
decode runs, its tool rounds included. A name the load does not declare is the SPU's
refusal, which reaches the loop as a halt with `halted` `"refused"`. `model.request`
records the adapter each generation ran under, the base included, so a replay re-feeds
it (`weaver-spu-adapter-scale-Spec-amendment` SCL-4 puts it in the request's splice,
and `weaver-spu-Spec` section 6 renders it in the generation's measurement). **Until the
declared set and the switch land** (the adapter amendment's ADP-7, which leaves "the
declared set and per-request selection" open by name), the only declared adapter is
the load's one, attached once at the session's open (`weaver-spu-lora-loading-Spec-amendment`, LORA-4),
and the native decoder carries none: so `null` is the only value that decodes, and a
string, `"base"` included, reaches the loop as a `"refused"` halt. A string that is
empty, or longer than 255 bytes, is a break.

**A step's scale** (the operator's approval of 2026-12-15, the adapter scale amendment,
SCL-1): `null` decodes at the declared scale, so a wire file that names no scale runs
as it does today. A number decodes at that scale, section 2's form, for every
generation the decode runs, its tool rounds included. `0` decodes with the base model,
in a context with no adapter attached (SCL-3). A number where the load declares no
adapter, `0` included, or where the native decoder serves the load, is the SPU's
refusal, which reaches the loop as a halt with `halted` `"refused"`. The `loop.ask`
event records the argument as the loop sent it, `null` or the number, and
`model.request` and `model.measurement` record the scale each generation ran at (SCL-4).
**A cache computed at one scale is never used at another**: the SPU holds one context
for each scale the session uses, at most two, the load's at the declared scale and one
more, and a third distinct scale is the SPU's refusal (SCL-3). Each context keeps its
own resident tokens, so each side of a translation keeps its own history. **The
adapter a decode names is not its scale**: `adapter` stays as stated above, and a
scale moves no adapter. **The gate does not choose it**: a turn line names no scale,
and only the loop sends a decode ask.

**`flush` and `fullness` name a context by `scale`** the same way, present either way.
`null` names the declared scale's context, and a number names the context at that
scale, with section 2's breaks. A `flush` naming a number where the load declares no
adapter, or naming a scale that has no context, is the SPU's refusal, recorded as any
refused flush is and answered `null`. `fullness` answers `null` for a number where the
load declares no adapter, and for a scale with no context or none of its generations
yet, as it answers before any generation. The coordinator loop keys each context by its
resolved scale, so `null` and the declared number written out name one context.

**`prefix` is the tokens of that context's identity prefix**, as the SPU told them when
the context opened: with nothing seated, the start marker of the model's family or 0
(the planning seat's answer of 2026-12-28). No cut goes below it, so `resident` equal to
`prefix` is a context that holds nothing of the conversation. **A later turn can meet one**: a stop may end a pass between its flush
and its decode, and a stop or a refusal may end one before the context's first
generation, where `fullness` answers `null`. What a loop does about it is the loop's. The
library's loops that keep a context read the conversation back, as after their own
flush, and the `loop.ask` of that `fullness` shows why the `recall` follows it.

**A generation** is the value of a decode the seat completed:
`{"decode": n, "text": s, "finish": f, "resident": n, "capacity": n, "cut": c}`, and no
other member. `decode` counts the pass's decodes from 1. `text` is the emission of the
decode's last generation verbatim. `finish` is that generation's, `"completed"`,
`"stopped"` or `"length"`, as `model.output` records it. `resident` and `capacity` are
the token count of the context the generation ran in as it closed, terminator
included, and that context's ceiling (the adapter scale amendment, SCL-3), so the
loop can see the cost of what stayed resident before it decodes again. `cut` is `null`,
or `"unload"` where a held graceful leave cut the decode's tool
round (section 3.2). **Each decode leaves its delta and its answer resident**: a rejected attempt
stays in the context of the next decode unless the loop flushes it.

**A halt** is the value of a decode the seat did not complete, `{"decode": n, "halted":
r}`, and no other member. Once a pass halts it stays halted, and only a forced unload
after a stop, or a loss, changes its `r` (section 3.2). `r` is one of:

| `r` | What halted the pass | The pass's close |
| --- | --- | --- |
| `"directive"` | the operator's stop directive, heard in the decode or before it | `Stopped { reason: directive }`, the partial standing in the record |
| `"unload"` | a forced unload, a join, or a held leave's bound passing | `Stopped { reason: unload }` |
| `"refused"` | the decode seam refused the append (an overflow among them) | `Stopped { reason: refused }`, the refusal's reason to the dialer |
| `"faulted"` | the SPU's fault emission | the fault's close, as the seam renders a faulted turn |
| `"unlicensed"` | a message of the delta not licensed for its role | the unlicensed turn's close |
| `"lost"` | an organ's channel failed or the record latched | none the dialer receives; service ends where no organ hung up |

**The loop's decode cap.** Each laid loop declares its own, `max_decodes`, an integer
from 1 to 63, or 8 where its install named none (`weaver-admin-Spec` section 4). The
bound is 63 since `end` counts among a pass's 64 asks. The cap counts the `decode` asks
of one pass that reached the seat, and the next pass has its cap whole. **An ask past it
runs nothing and returns `{"capped": n}`**, `n` the cap, and no other member: it reaches
no seat, takes no decode's number, counts among the pass's asks and is recorded by its
`loop.ask`. The pass stays open, so the loop can still end with an earlier decode as its
reply, or with its own text. Asking again returns the same, until the bound of asks. **At a
cap of 63 a loop counts its own decodes**: 63 and the capped ask are the pass's 64, so
no ask is left for its `end`. In
a halted pass a decode answers the halt and not the cap. **A pass that asked past its
cap and ends with no reply, or by `refuse`, closes `Stopped { reason: capped }`**, and
the dialer receives the stopped close naming the cap. The board refuses its wire file a
65th ask, and the runner then refuses the pass, so a loop that never stops asking ends
here too. **The tool rounds inside a decode are not counted by it.** Their own bound, 32,
is the turn's over all its decodes, so a turn runs at most its cap and 32 more
generations (`weaver-coordinator-Spec` section 6). The version stays 5, and a
wire file that asks within its cap never meets `{"capped": n}`. **The shared rounds can
reach a loop inside its cap**: where an earlier decode of the turn used all 32, a later
decode that asks for a tool ends at that ask, with no call run.

**A consult** asks a further model of the declaration (`spu-instruction.consults`,
`weaver-types-Spec` section 2) by its name, on the operator's approval of 2026-12-30.
`messages` is a delta's form with the same breaks, an empty list included, and
`sampling` a step's, laid over that model's own six values. `name` is any string: one
the load did not start is refused, not a break. **The answer is the loop's alone.** No
message event records it, no tool schema is sent with the ask, a call spelled in the
answer is not run, and nothing of it enters the decoder's context or a later recall. It
has no place in a reply's `{"decode": n}`; a loop that wants it delivered ends with its
own text.

**Each consult starts empty.** Before every ask, the first included, the coordinator loop flushes
that model's context to nothing but its identity prefix
(`weaver-coordinator-spu-contract` section 2), so no consult reads an earlier one.

The value is one of these, with no other member:

- `{"text": s, "finish": f}`: the model's answer and how its generation ended, `f`
  spelled as a generation's `finish`.
- `{"halted": h}`: the pass is halted, `h` as a halt's `r` above. A stop or an unload
  cancels the running consult on that model's own channel, the partial answer standing
  in the record with `finish` `"stopped"`.
- `{"capped": n}`: the pass had asked its `n` consults, and nothing ran.
- `{"refused": r}`: `r` is `"unknown_name"`, `"lost"`, or the kind of the model's own
  refusal as the wire spells it (`weaver-types-Spec`, `TokenRefusal`).

**A refused consult does not halt the pass.** The model that talks is well, and what
follows is the loop's matter. **A further model that dies, or whose channel faults, is
`"lost"`**: one `fault` of the case `organ_death_observed` inside the turn, and every
later consult of it answers `"lost"` with no new fault (`weaver-coordinator-Spec`
section 3). A fault its SPU reports is recorded as a decode's is, and answers `"lost"`.

**A pass asks at most 8 consults**, `CONSULTS_DEFAULT` in `weaver-types`, over all the
names together, and no setting changes it yet. A consult past it reaches no seat, counts
among the pass's asks, is recorded by its `loop.ask`, and leaves the pass open. It is
not the decode cap, and a pass that met it closes as any other pass does.

**A reply** names what the dialer receives at the pass's close. `{"decode": n}` names a
decode of this pass that returned a generation, and the dialer receives its `text`,
marked with that generation's cut where it was cut (`weaver-gate-world-contract`
section 3). `{"text": s}` is the loop's own text, received as it stands, with no cut
marked. `null` is no reply: the dialer receives the `ended` close. A reply naming a
decode that returned a halt, or no decode of the pass, a capped ask's among them, is a
break. **At most one reply
reaches the dialer per pass, and only at its close**, since a response belongs to a turn
already closed in the record (`weaver-gate-world-contract` section 3), so a reply sent
before the close, and a second reply, have no form here. Streaming stays deferred.

**A state write** puts a value into state for a later pass to read back, on the planning
seat's acceptance of 2026-12-03 of act 4's plan. The coordinator loop authors one
`state.write` event carrying the key and the value, inside the pass's turn and before
the write's `loop.ask` (`weaver-trace-Spec` section 3), and the state tee carries that
event whole under every election (`weaver-trace-Spec` section 11), so the value reaches
the state member whatever the operator elected, and no other ask's value does. Nothing
enters state except off the tee: the write sends the member nothing of its own, and the
coordinator loop is owed nothing back, as for every distillate
(`weaver-coordinator-state-contract` section 2). **The value returned** is `true` only
where a tee stands and the feed of this very `state.write` took it whole, and `false`
otherwise: where the load stood no tee, where the tee was lost before the write, or
where this write's own feed lost it. In each `false` case the write stands on the record
and not in state. **`true` reports the tee's taking, not the member's landing.** A
loop's write lands in the neutral substrate and never in a table the agent's laid schema
declares, a cut the operator approved on 2026-12-11, so a declared table's constraint
refuses an Install state row and never a loop's landing (`weaver-state-Spec` section 4).
A landing the store fails rolls back whole as any distillate's does (`weaver-state-Spec`
section 3): the write stands on the record and not in state, and a later read finds the
value before it, or none. The recorder feeds the tee inside the submit, on the
coordinator loop's own thread, before the line is queued for the disk, and keeps whether
it has lost a tee (`weaver-trace` `writer.rs`, `tee_lost`). That alone reads `false` on
a load that never stood one, so the code act adds the recorder's reading of whether a
tee stands now, and the port reads it after the submit returns: a tee standing then took
this write whole. A `state.write` the record refuses is the row of section 3.2 for a
record that cannot be authored.

- **`key`** is a string of 1 to 255 bytes. An empty key, or a longer one, is a break.
- **A written value** is a JSON value built of objects, arrays, strings, integers,
  `true`, `false` and `null`, with `null` allowed inside an object or an array and not
  as the whole value, so a read can tell a member that did not answer from a value
  written. An integer is section 2's form with one leading minus allowed, from -2^63 to
  2^64 - 1, and `-0` is a break. **A number with a fraction or an exponent is a break**:
  a written value carries no double, so the loop and the coordinator loop spell every
  value it holds alike. Arrays and objects nest at most 64 levels deep. A member named
  twice and a lone surrogate are breaks, as everywhere in section 2.
- **Its spelling** is the value written compactly: no whitespace outside strings, an
  object's members in the order the loop sent them, and each string escaping only `"`,
  `\` and the characters below U+0020, the five with short forms as `\b`, `\f`, `\n`,
  `\r` and `\t` and the rest as `\u00` and two lowercase hex digits, every other
  character as its UTF-8 bytes. That is the spelling `serde_json` writes, and the
  spelling Python's `json.dumps(value, ensure_ascii=False, separators=(",", ":"))`
  writes for the same value, which is how the board sends every frame. The record holds
  that spelling.
- **The bound** is `STATE_WRITE_VALUE_BOUND`, 61440 bytes (60 KiB) of the spelling
  (`weaver-trace-Spec` section 3). A value past it is a break.

**A read** asks the state member for the newest value written under a key, by the `read`
ask of `weaver-coordinator-state-contract` section 2. `key` is a string of 1 to 255
bytes, as the write's. **The value returned** is `null` where the member did not answer
(its leg down, its answer malformed or late, as `recall` and `shape` answer `null`),
`{"found": false}` where it holds no write under the key, the name of a table an install
filled among such keys (`weaver-state-Spec` section 4), and `{"found": true, "value":
v}` otherwise, `v` the written value in the spelling the record holds, so the loop reads
back the value it wrote. **The record names the write a read answered**, on the
operator's ruling of 2026-12-09 that state clerks the order it admits writes in: the
member's answer carries `written`, the chosen write's run, sequence and landing ordinal
(`weaver-coordinator-state-contract` section 2), and the read's `loop.ask` records it
(`weaver-trace-Spec` section 3), so a replay answers the read from the record and does
not rerun the order. The return to the loop carries no `written`, and this version's
return does not change. **The newest write wins**, keyed, on the operator's ruling of
2026-12-04 between keyed and appended: every write still stands in the record, and every
write the member landed in its rows, and the rule chooses only what a read answers. A
write the pass recorded before the read, whose feed the tee took and whose landing the
member held, is in its view, since the tee's feed and the state ask both run on the
coordinator loop's serving thread (`weaver-coordinator-Spec` section 6). A write that
returned `false` stands on the record and not in state. Where no tee stood at the load,
a read finds the value before it, or none. **Once the tee is lost, a read answers `null`
without asking** (the planning seat's decision of 2026-12-04), as a `recall` does on the
operator's approval of 2026-12-28 and a `shape` with it, and cannot answer the value
before it: part of the losing write's feed may stand on the socket the state leg shares,
where an ask would be glued to it. The member's leg is then the dead member's, by the
operator's ruling of 2026-10-08 on #99 (R1), as the save point reads it. An ask that was
cut on that socket loses the tee too (`weaver-coordinator-Spec` section 4). A read
answers within the declared session, so a value written in an earlier load of the
session reads back in a later one, carried by a save point the member took. A session
landed through the preload door holds a write only where its election carries both of
the write's pairs, `key` and `value`, since that door's contract draws the
turnless-system exception alone (`weaver-analysis-state-contract` section 3). It authors
no event of its own: its `loop.ask` carries the answer whole.

**A query** runs a named query of the agent's laid schema, by the `query` ask of
`weaver-coordinator-state-contract` section 2, on the operator's rulings of 2026-12-11 that
the agent owns its schema, that nothing on the agent's side changes it, and that named
queries are in January. The loop names a query the schema declares and never supplies
SQL (`weaver-types-Spec` section 2.1).

- **`name`** is the name of a query the laid schema declares, under the schema file's
  identifier rule (`weaver-types-Spec` section 2.1). **`params`** is an object holding
  exactly the query's declared parameters, each once, by name. A `text` parameter is a
  string, an `integer` one an integer from -2^63 to 2^63 - 1, and a `boolean` one `true`
  or `false`. A parameter is never `null`. Both members are present always.
- **The relay judges the shape and nothing else**: `name` a string of 1 to 64 bytes, and
  `params` an object whose members are strings, integers written as a written value's
  integers are and from -2^63 to 2^63 - 1, or `true` or `false`, its spelling, the
  spelling of a written value above, at most `QUERY_PARAMS_BOUND`, 4096 bytes. A shape
  outside that is a break, as a malformed `read` is (section 4). The relay parses no
  schema, so whether the name is declared and the parameters are the declared ones is
  the member's to judge, and the member answers a refusal.
- **The value returned** is `null` where the member did not answer: its leg down, its
  answer malformed or late, as a read answers `null`, or the tee lost or the pass
  halted, when the query asks nothing (above, and section 3.2). It is `{"refused": r}`
  where the member refused the ask, `r` one of `unknown-query` (no query of that name is
  laid), `parameters` (the parameters are not exactly the declared ones, or a value is
  not of its declared type), `value-type` (a result value is a real number, a blob,
  text that is not valid UTF-8, or a `json` column's value that is not a written value
  in its own compact spelling, none of which the write grammar carries), `interrupted`
  (the query ran past its time bound), `bound` (the result's column names alone pass
  the answer's bound) and `engine` (the engine raised an error while the query ran: a
  text given to `json()` that is not JSON, an integer overflow, a value grown past the
  run's length limit; the member and the seam stand, on the planning seat's ruling of
  2026-12-17). Otherwise it is
  `{"columns": [s, ...], "rows": [[v, ...], ...], "more": b}`. `columns` are the
  statement's result column names, in order, and a name may repeat. Each row holds one
  value per column, as the engine holds it: `null`, an integer, the value of a `json`
  column, or a string. A `boolean` column's value is the integer 0 or 1. A result column
  that is a declared table's `json` column read as it is carries that column's value
  spliced raw, its stored compact spelling, so the loop reads the value itself. Every
  other text is a string, an expression over a `json` column among them. The member
  finds which result columns are a `json` column's once, when it proves the query at
  open (`weaver-state-Spec` section 3). The engine names the origin of a compound
  `SELECT`'s column by its leftmost arm, so the member splices a marked column's value
  only where it is a written value whose text is its own compact spelling (above), and
  a value that is not refuses the answer `value-type`: a marked column never carries a
  double, a member named twice, a nesting past 64 or a spelling the record would not
  hold. A later arm's text that happens to be a written value answers as that value,
  which ordering the arms is the schema author's to avoid. `more` is `true` where the
  member stopped before a row that would take the answer past its bound, or, for a query
  held as a row, past the row's `most_rows`.
- **`frame` is the operator's sentence that hands the rows to the model**, on the
  operator's approval of 2026-12-28 (`state-management-spec-15` VB-QUERIES). It stands
  last, a string, only where the name is a row of the agent's `queries` table that holds
  one, and never beside a refusal. A loop that shows the rows to the model puts it before
  them, and uses its own sentence where the member is absent. **It takes no new
  version:** the ask is as it was, no query of a schema answers it, and a loop that reads
  the answer by its members' names runs unchanged over it.
- **The bound** is `QUERY_ANSWER_BOUND`, 65280 bytes of the value's spelling, the
  spelling of a written value above. 65280 bytes is 63.75 KiB, chosen so that the
  return, 81 bytes beside the value, crosses as one message (the table below), and so
  that every row Install state can land fits inside one answer (below). The column names
  count inside it, and a `frame` does: where the value with `columns` and no row,
  `{"columns": [...], "rows": [], "more": false}` spelled compactly, the `frame` with it
  where there is one, would pass the bound, the member answers `{"refused": "bound"}`.
  Otherwise the member adds a row only where the value spelled with `"more": false`
  stays inside the bound, so a statement that ends there answers `more` `false` inside
  the bound. It stops at the first row that would pass it and answers `more` `true`, a
  spelling one byte shorter. At least zero rows are returned: a first row past the bound
  answers `rows` empty and `more` `true`. An answer outside these forms, its spelling
  past the bound among them, is malformed, and the loop receives `null`.
- **Every row Install state can land fits inside one answer.** An Install state entry
  holding a table's rows is at most 61,440 bytes of spelling (`weaver-admin-Spec`
  section 4), and a query whose result columns are that table's own columns, each once
  under its own name, answers any one of its rows in at most 2,235 bytes more than the
  entry. A column the row holds costs the answer what it costs the entry: its quoted
  name and a comma in `columns` and its value and a comma in the row, against its quoted
  name, a colon, its value and a comma in the entry. A `boolean` value is one byte in
  the answer against four or five in the entry, and a `json` value is its compact
  spelling in both. The answer's frame, `{"columns":[`, `],"rows":[[` and
  `]],"more":false}`, is 38 bytes against the entry's 4, `[{` and `}]`. A column the row
  leaves absent costs the answer at most 71 bytes, a 63-character name quoted with its
  comma and `null` with its comma. So the worst is a lone row holding its key alone in a
  table of 32 columns: 61,440 + 34 + 31 x 71 = 63,675 bytes, 1,605 inside the bound. A
  `frame` at its own bound of 1024 bytes costs 1,035 of those, its name, quotes, colon
  and comma included. A table's rows together may still pass it, and `more` answers
  that.
- **The time bound** is `QUERY_TIME_BOUND`, 500 milliseconds (`weaver-state-Spec`
  section 4), counted from the moment the member reads the ask's frame, the statement's
  preparation included. The member's progress handler, called every 1000 virtual-machine
  steps, interrupts the statement once the bound has passed, and the member answers
  `interrupted`, so a recursive query that does not end never holds the member. One
  function call is one step, so a call growing a value is held by length instead: the
  member holds `SQLITE_LIMIT_LENGTH` at 1 MiB for the run, and a call past it answers
  `engine` at once (`weaver-state-Spec` section 4). **The bound does not cover three
  things.** The member lands the distillates standing ahead
  of the ask before it reads the ask's frame, the exposure every small ask has, a
  `read`'s included, under the state seam's answer bound of two seconds
  (`weaver-coordinator-state-contract` section 2), and a query adds at most its
  500 milliseconds and its answer's rendering to that. The handler runs once every 1000
  steps, so the steps between two of its calls, one that sorts or walks a JSON value
  among them, can run past the bound by their time. And
  a late answer is no answer: the query answers `null`, a `fault` `state_unanswered` says
  how long it was waited for, and the next ask is sent
  (`weaver-coordinator-state-contract` section 2).
  So the answer a given store gives may
  differ between machines at the bound, and the record holds what was answered.
- **Row order** is the statement's. A query without `ORDER BY` answers in the engine's
  order, which may differ between engines or builds. The record holds the answer, so a
  replay reads it and runs nothing. Writing `ORDER BY` is the schema author's.
- **Declared tables carry no session**, so a query reads the agent's declared tables
  whole, the rows Install state laid, and not the declared session's alone. A loop's
  `write` never lands in a declared table (above), so no query reads a loop's write, and
  the loop reads its own writes through `read`. A loop's `change_state` (below) and an
  action row's append do land in one, so a query reads the rows they left
  (`state-management-spec-15` VB-APPEND). A query over a table
  that takes appends selects its `origin` column, or the laying is refused and the
  member refuses it at open, so the reader sees whose rows the answer holds. The
  coordinator loop never reads an origin out of the columns: the answer's mark is the
  member's (`weaver-state-Spec` section 4).
- **The record**: the query's `loop.ask` carries `name` and `params` as its arguments and
  the value returned whole (`weaver-trace-Spec` section 3), the two bounds keeping the
  line far inside its own (the table below), so a replay answers the query from the
  record. The query authors no other event.

**A change** adds, changes or removes one row of a declared table, by the `prepare` and
`append` asks of `weaver-coordinator-state-contract` section 2, on the operator's
approval of 2026-12-28. The loop names an append or a prepared write of the laid schema
(`weaver-types-Spec` section 2.1) and hands it values. It names no table, supplies no
SQL and states no origin. The order is fixed: the member says what the change would do,
the coordinator loop records it, the member runs the record, and the coordinator loop
reads the outcome.

- **`name`** is the name of an `[[append]]` or a `[[write]]` the laid schema declares.
  **`values`** is an object of column to value. Both are present always.
- **The relay judges the shape and nothing else**: `name` a string of 1 to 64 bytes, and
  `values` an object whose members are strings, integers from -2^63 to 2^63 - 1, `true`,
  `false` or `null`, its spelling, the spelling of a written value above, at most 61,440
  bytes. A shape outside that is a break (section 4). Whether the name is declared and
  the values are its own is the member's to judge, and reaches the loop as a refusal.
- **`values` names the columns the change takes**, those the coordinator loop fills left
  out. A change and a remove name every one of them, `null` where the column may be
  empty and is no part of the key, so nothing is emptied by being left out. An add may
  leave out a column the table does not require. To keep a value, a loop reads the row
  and sends the value back.
- **The value returned** is one of three. `{"landed": true}` says the row stands, or is
  gone, as asked. `{"refused": r}` says nothing was changed. `null` says it is not
  known: the change may have landed, and a query reads whether it did.

  | `r` | When | What the record holds |
  | --- | --- | --- |
  | `unknown-write` | the schema declares no append and no write of that name | the `loop.ask` alone |
  | `values` | the values are not the change's columns, by name, type and presence, or they, with what the coordinator loop fills, or the old row, pass 61,440 bytes of spelling | the `loop.ask` alone |
  | `no-row` | a change or a remove names a row that is not there | the `loop.ask` alone |
  | `row-stands` | an add names a key that is there | the `loop.ask` alone |
  | `landing-refused` | the change was recorded and the member did not run it: the table refused it, the row was no longer the recorded one, or the member holds no outcome for it | the change's record, then the `loop.ask` |

- **`null`** answers a halted pass, whose change asks nothing (section 3.2), a tee that
  is lost or was never stood, and a member that did not answer inside its bound. A
  record of the change stands only where the tee fell at it or the member did not answer
  after it.
- **The record** is `state.append` for an add, `state.change` for a change and
  `state.remove` for a remove, authored before the `loop.ask` (`weaver-trace-Spec`
  section 3). The last two hold the whole old row. **The change's `loop.ask` names that
  record** as `written`, its `run` and `sequence`, wherever one stands, and carries no
  `written` where none does, so a reader tells a refused add from a landed one. The
  `return` the loop reads never carries it.
- **The coordinator loop fills the columns the schema gives it**, and a value for one is
  refused `values`. In a prepared write these are `turn`, `at` and `origin`, and in an
  append the ones bound to those inputs: the turn, spelled `<run>/<turn>`; the UTC time,
  `YYYY-MM-DDTHH:MM:SSZ`; and the origin, which it computes from the turn's line, the
  old row and what the pass was handed (`state-management-spec-15` VB-ORIGIN).
- **A number the store gave a row is not given again** (`weaver-state-Spec` section 4).
- **Not kept until the save.** A change stands in the member's memory at once, and is
  kept at the next save point, as every holding is.

**Why 61440 bytes: the value crosses every line whole, the tee's socket among them.**
Every spelling on the path splices the value as written: the tee's distillate and the
member's answers carry a pair as the raw JSON that crossed (`weaver-trace` `tee.rs`,
`weaver-state` `store.rs`), and the loop's frames carry it in the spelling above. So each
line is the value's spelling and a fixed allowance, and the tightest is not a line bound
but the tee's own socket. **The tee writes without blocking and gives up the seam on a
partial write** (`weaver-trace-Spec` section 11): measured on a nonblocking Unix
socket pair that nothing drains, a 264,000-byte write was taken for 219,264 bytes and
refused the rest, against the Linux default send buffer of 212,992 bytes
(`net.core.wmem_default`), while a 63,440-byte write and a 140,000-byte write were taken
whole. A distillate past the buffer would lose the tee on a healthy member, and every
later distillate and the run's save point with it. The worst inputs, encoded: a value of
exactly 61,440 bytes of spelling, and a key of 255 `U+0001` characters, whose spelling
is 1,532 bytes, every integer at 2^64 - 1 and the envelope's identifiers empty. A
query's answer is held to its own bound, `QUERY_ANSWER_BOUND` (section 2.2), and its
worst inputs are a value of exactly 65,280 bytes of spelling under a declared name of 63
characters, a name of 64 `U+0001` characters where the shape alone is judged, and a
`params` of exactly 4,096 bytes of spelling.

| Line | Its bound | The worst | Why |
| --- | --- | --- | --- |
| the `state.write` distillate on the tee's socket | the send buffer above, 212,992 bytes by default, shared with any distillate the member has not yet read | 63,100 bytes with its newline, beside the envelope's three identifiers | under a third of the default buffer. A burst of writes can still fill it (below) |
| the `state.write` line | the recorder's refusal past the bound | 62,989 bytes of payload, with the envelope beside it | the value stands as its spelling |
| the write's `loop.ask` | 1 MiB with its newline, `LOOP_ASK_LINE_BOUND` | 63,058 bytes of payload, its value `false` | both of its forms stay whole while the rest of the line, the envelope and the newline, takes less than 985,518 bytes |
| the `write` ask on this seam | one message, 64 KiB, section 2.4 | 63,071 bytes | it needs no series |
| the state member's answer to a `read` | 1 MiB, the state seam's answer line | 61,567 bytes with its newline, and the run reference's length, so at most 61,823 at a run id's bound | the member splices the `value` pair as it crossed, and the answer carries no envelope, so the line is fixed but for `written`. `written` adds 83 bytes, its members' names and punctuation with two integers of at most 20 digits, and the run reference as JSON spells it. A minted run reference is a timestamp, the agent name and 16 hexadecimal characters joined by hyphens (`weaver-admin-Spec` section 7), every character one JSON leaves unescaped, so its spelling is its length. A run is bounded as a run id is, at most 128 printable ASCII bytes, and the coordinator loop refuses an answer past it (`weaver-coordinator-state-contract` section 2), so its spelling inside its quotes is at most 256 bytes, each `"` and `\` escaped in two |
| the read's `loop.ask` | 1 MiB with its newline, `LOOP_ASK_LINE_BOUND` | 63,149 bytes of payload, and the run reference's length, `written` included, at most 256 bytes more at a run id's bound | both of its forms stay whole while the rest of the line, the envelope and the newline, takes less than 985,427 bytes less the run reference's length, at least 985,171 at that bound |
| the `read` return on this seam | one message, 64 KiB, section 2.4 | 61,544 bytes | it needs no series |
| the `query` ask on this seam | one message, 64 KiB, section 2.4 | 4,583 bytes, the name at 64 `U+0001` characters | it needs no series |
| the `query` ask on the state seam | the member's inbound frame, 8 MiB (`weaver-state-Spec` section 4) | 4,516 bytes with its newline, the name at 64 `U+0001` characters, and 4,195 under a declared name | the ask carries the loop's name and `params` with 67 bytes less than the loop's ask |
| the state member's answer to a `query` | 1 MiB, the state seam's answer line | 65,322 bytes with its newline | the answer carries no envelope, so the line is the value and 42 bytes, its mark `origin` included (`weaver-state-Spec` section 4). A refusal is at most 49 bytes |
| the query's `loop.ask` | 1 MiB with its newline, `LOOP_ASK_LINE_BOUND` | 69,544 bytes of payload, its `origin` included | both of its forms stay whole while the rest of the line, the envelope and the newline, takes less than 979,032 bytes, and the line stays well under the tee socket's default buffer where an election carries its paths |
| the `query` return on this seam | one message, 64 KiB, section 2.4 | 65,361 bytes | it needs no series, 175 bytes inside the message |
| the `state.change` distillate on the tee's socket | the send buffer above, 212,992 bytes by default | under 150,000 bytes: the values and the old row at 61,440 bytes of spelling each, and a source for each of a pass's asks at a run id's bound | it crosses in one piece. No other line of the record is as wide |
| the `change_state` ask on this seam | one message, 64 KiB, section 2.4 | 61,440 bytes of values, the name and the frame's own members, under 62,000 bytes | it needs no series |
| the `prepare` ask on the state seam | the member's inbound frame, 8 MiB | under 62,000 bytes with its newline | the ask carries the loop's name and values |
| the state member's answer to a `prepare` | 1 MiB, the state seam's answer line | under 62,000 bytes with its newline | the old row at its bound, and the names of the table and the filled columns |

The bound is a fixed number and not the buffer read at run time: a box whose default is
smaller loses the tee by the rule that already stands for any distillate.

**A burst of writes can lose the tee on a healthy member, and this version states it as
a limit.** The tee never waits (`weaver-trace-Spec` section 11), and a write reaches no
SPU, so a loop that sends four writes at the bound back to back puts about 252,000 bytes
on the socket while the member may still be landing the first, and a write whose
`loop.ask` paths an operator elected puts its value there twice. Where that fills the
buffer, the write whose feed met it answers `false`, the tee is lost, and every later
distillate and the run's save point with it, as for any distillate the member has not
read. **A `read` between writes drains the socket**: the member answers asks in the
order they arrive, after every distillate before them, so the read's answer means the
member has taken every write before it. Whether the write port should wait for the
member itself, which would put the member's pace on the pass, is left to a later
version.

### 2.3 What the seam does not carry

`Ports` offers more than the seat. None of these crosses, and an ask naming one is a
break:

- `seed`. The system prompt enters state through admin's `install-state` verb, in a run under
  the `Seeding` binding that raises no gate and runs no loop (`weaver-coordinator-Spec`
  section 6.1, `weaver-admin-Spec`).
- `elide` and `replay`.
- `classify` and `score`, which the seat does not offer (backlog B9).
- The stop directive, which the coordinator loop hears and which halts the pass.
- The tool rounds, which run inside each decode and are never shown to the loop: each
  round generates, recovers the calls, executes them through the gate and feeds the
  results back. Their number and the time their calls take are bounded per turn, so a
  later decode of a pass has what the earlier ones left: with no round left its calls
  are not run, and with no time left they are refused to the model
  (`weaver-coordinator-Spec` section 6). Showing a round to the
  loop is the tool-round debt of 2026-11-11, still later.
- The wind-down turn of a graceful unload, which is the coordinator loop's own and never
  reaches the loop.

### 2.4 Frames past the envelope: the segment series

One message on the pair holds at most `MAX_ENVELOPE_BYTES`, 64 KiB (`wire.rs`:34). A
frame whose serialized form is longer crosses as the segment series of
`weaver-types-Spec` section 4.4, in either direction: one preamble `{"segments": N,
"bytes": M}`, then exactly N slices of at most 64 KiB whose concatenation is the M bytes
of the frame. The preamble is known by its missing `kind`. M must exceed 64 KiB and must
not exceed `DECODE_MESSAGE_BOUND`, 8 MiB (`wire.rs`:42). N must be exactly M divided by
64 KiB, rounded up. **A series is contiguous:** its sender sends nothing between the
preamble and the last slice. Each slice is read and sent under the bound of section 5. A
preamble that breaks a rule, a slice that does not come in time, or slices that total
other than M is a break.

**Which frames need it.** A `return` of `recall`, `shape` or `decode` can, since the
state seam reads an answer line of up to 1 MiB (`state.rs`:64) and a generation's text
has no bound of this seam's, and so can a `decode` ask, which carries a re-entry and the
turn's text, and an `end` whose reply carries text. A `write` ask, a `read` return, a
`query` ask, a `query` return and a `change_state` ask never do: the bound on a written
value, which a change's values take too, and the bounds on a query's `params` and its
answer, keep each within one message (section 2.2). **A
`pass` frame never does.** Its text is the decoded member of a gate line of at most
48,894 bytes (`weaver-gate` `relay.rs`:52), and `serde_json` writes the shortest escape
for every character, so no text re-encodes longer than it arrived. Encoding the worst
lines (text of `U+0001`, of `"`, of a four-byte character, and of ASCII, each at the
largest length the line bound takes) gives `pass` frames of 48,933 to 48,936 bytes with
the pass number at 2^64 - 1. The relay still sends any frame over 64 KiB as a series, so
the rule has no exception.

**The coordinator loop's side.** The series' writer is the segmenting function over
bytes that takes the send as a closure, which `send_decode` (`channel.rs`) calls, and
the reassembler is `reassemble_if_series`, over bytes. The relay supplies its own send
and receive, which wait under the pass's deadline.

### 2.5 Version 7: loops by source, and the vocabulary's asks

**Version 7 is drafted here ahead of its code**, as the named query was, on the
operator's rulings of 2026-12-16 that every source at the gate is declared to a
predefined loop (`state-management-spec-15` VB-LOOP and VB-ROUTE). In his words of about
17:25 UTC: "Input from the gate should ALWAYS be explicitly declared for processing.
Input comes in and is pointed at an existing set of actions, those actions may or may
not trigger other actions, but any input not labeled for processing is rejected at the
gate." And in chat: "this way any set of predefined loops defined within our agent can
be called based upon the source coming from the gate". Version 7 is `weaver-loop/7`, and
it takes the number after the change of a row's version 6. Its code act amends sections
2.1, 2.2, 3.2 and 4 in its own act. Until then, this section is the whole of version 7,
and a sentence elsewhere in this document that it changes is named here.

**Several named loops, one per source.**

- **An agent lays loops by name.** Admin's `install-loop` takes a name and lays that
  loop's wire file (`weaver-admin-Spec` section 4). A name is 1 to 64 bytes of `a` to
  `z`, `0` to `9` and `-`. An agent holds at most 8 laid loops, `LOOPS_LAID`.
- **Each laid loop runs in its own runner**, made at load with its own relay, its own
  `hello` and its own pass count. A failed `hello` from any one refuses the load
  (section 3.1).
- **The source picks the loop.** A turn's loop is the one its source's route names
  (`state-management-spec-15` VB-ROUTE): the first `routes` row, by `position`, that
  matches the frame's `dialer` or one of its `dialer_groups`
  (`weaver-coordinator-gate-contract` section 2). The gate admits only a peer some route
  matches, so every turn has a loop. A loop a route names and that is not laid refuses
  the load, naming the route.
- **Turns still serialize at the coordinator loop**, one at a time across every loop.
  Only one pass is open in the agent at any time.

**The decode cap counts `translate` too.** The cap of section 2.2 counts the `decode`
and `translate` asks of one pass, and a `translate` past it returns `{"capped": n}` as a
`decode` does. A translation the `lookup` ask runs on an external tool's return is
bounded by `turn_actions` (`state-management-spec-15` VB-TOOLS), not by this cap.
**Every pass ends whatever the loop does**: it holds at most 64 asks (`LOOP_PASS_ASKS`),
it has 10 seconds of the loop's own time (section 5), each ask below is bounded, and the
coordinator loop closes a turn the loop never ends (section 0). So no laying has to
prove that a loop ends. The settings of `state-management-spec-15` VB-SETTINGS stay six.

**The `pass` frame** gains `carried`, a list, empty where nothing is carried. It holds
the answers an earlier pass carried into this one (`end`'s `carry`, below) and the
answers of the supervisory pass that ran at the earlier pass's end
(`state-management-spec-15` section 4). Each answer is `{"match": m, "answer": s}`, `m`
being the sequence of the `acted` match that gave it. **`end` gains `carry`**, present
either way: a list of match sequences, each the sequence of an answer a `lookup` of this
pass returned. An entry naming any other match is a break. The coordinator loop holds
what is carried in memory until the next pass opens, in whatever loop. An unload drops
it, and the trace records the drop (`weaver-trace-Spec` section 3, `answer_dropped`).

**Five asks join the closed list**, answered by a `return`, as rows 14 to 18:

| # | `ask` | Arguments | `value` | Events the call authors |
| --- | --- | --- | --- | --- |
| 14 | `translate` | `text`: a string | `{"ste": s}`, `{"untranslated": true}`, or `{"capped": n}` | `turn.path` `untranslated` where it fails, then `loop.ask` carrying `translate_ns` |
| 15 | `tripwire` | `text`: a string or `null`; `of`: a tag or `null`; exactly one of the two not `null` | `{"held": false}`, `{"held": true, "released": true}` after a person's release, or `{"held": true, "refused": c}` | where it holds, `turn.path` `held`, then the hold's end, then `loop.ask` |
| 16 | `hold` | none | `{"held": true, "released": true}`, or `{"held": true, "refused": c}` | `turn.path` `held`, then the hold's end, then `loop.ask` |
| 17 | `lookup` | `side`: `"gate_input"` or `"model_output"`; `text`: a string | `{"answers": [{"match": m, "answer": s, "origin": o}, ...], "withheld": b}` | the `match` records of the pass and its chains, each action's own records, then `loop.ask` |
| 18 | `script` | `tool`: a string; `input`: a string | `{"output": s}` or `{"failed": c}` | `loop.ask` carrying `script_ns` |

- **`translate`** is one pass of the STE adapter at scale 1, under the coordinator
  loop's own instruction and the token bound the code act sets
  (`state-management-spec-15` VB-TOOLS). The loop chooses the text: the pass's `text`, a
  decode's answer, or any text it holds. The STE is marked `model`
  (`state-management-spec-15` VB-ORIGIN). An answer the adapter cannot put into STE, or
  one that reaches the token bound, is `{"untranslated": true}`. The adapter decode
  authors no message event of its own. Its text stands in the `loop.ask`, and the record
  of the decode's time is `translate_ns`.
- **`lookup` matches STE pairs.** It reads `text` on its side for the verb and noun
  pairs of `state-management-spec-15` section 5, and a text that yields no pair finds
  NoMatch, which the trace records. The loop chooses the text: in the default loop, the
  STE a `translate` ask returned; from a source that already speaks STE, such as another
  agent, the pass's `text` as it came (`state-management-spec-15` VB-LOOP). The
  lookup runs the pass's queue, its chains and the per-turn budget as
  `state-management-spec-15` sections 1, 5 and 7 state, a gate-input row with side
  effects at once. It returns the answers of the matches that acted, in the order they
  acted, each with its mark (VB-ORIGIN). An external tool's untranslated return is
  among them, marked `external`. `withheld` is `true` where a `stop` row fired in this
  turn, so the turn's reply will not be released.
- **`tripwire`** reads the risky-words table (`state-management-spec-15` VB-TRIPWIRE).
  With `of`, naming a `translate` ask of this pass that returned STE, it reads that
  ask's text beside its STE, as the table's rule states. With `text`, it reads that text
  alone, before any translation. An `of` naming any other ask is a break.
- **`hold`** holds the turn for a person, whatever the text.
- **A held ask waits.** `tripwire` and `hold` return only when the hold ends: on a
  person's release they return `{"held": true, "released": true}`. On a refusal, at
  `hold_ms`, at an unload, at the operator's stop or at a fault, the pass halts with
  `"held"` (below) and the ask returns `{"held": true, "refused": c}`, `c` being the
  `turn.path` `refused` record's cause. The wait is the person's time, not the loop's,
  so section 5's 10 seconds do not count it.
- **`script`** runs one `tools` row the operator placed `internal`, whose
  `side_effects` is `[]`, on `input`, under the gate's confinement, from the bytes in
  RAM (`state-management-spec-15` VB-TOOLS). Its output is `tool`, derived from what it
  was handed (VB-ORIGIN). `c` is `timeout`, `digest` or `unresolved`, the last for a
  name that names no such row. A tool with side effects runs only as a behaviour row's
  action, through `lookup`, under the supervisory pass at the pass's end
  (`state-management-spec-15` section 4). The run
  counts toward `turn_actions`, and its output's bytes toward `turn_bytes`.
- **In a halted pass** the five asks run nothing, author `loop.ask` with `null`, and
  return `null`, as a halted `query` does.

**The halt `"held"`** joins section 2.2's halts: a hold that ended without a release.
The pass's close is `Stopped { reason: held }` (`weaver-trace-Spec` section 3), and the
reply is not delivered.

**What version 7 changes in the sentences above:** `hello`'s `version` (section 2.1),
the `pass` frame's members (2.1), `end`'s arguments (2.2), what the decode cap counts,
`translate` beside `decode` (2.2), "The relay is the worker's one loop" (section 0),
the relay's rows for the five asks (3.2), the breaks they add
(4), and section 8's "an agent is laid with none" (an agent serves only with every
route's loop laid).

## 3. Ordering and the state table

**The relay answers asks one at a time, in arrival order, and counts nothing
outstanding.** Since it answers each ask before it reads the next, it holds no ask
outstanding at any read, and cannot see how many the loop has sent ahead. The limit of
four outstanding asks (ruling 2 of 2026-11-11) and the rule that `end` and `refuse` go
with no other ask outstanding are the loop's, kept by the board client and tested there.
A later relay that batches may enforce them, without a new version.

**At most 64 asks in a pass**, the constant `LOOP_PASS_ASKS`, `end` counted. The relay
counts the asks of the open pass, and the 65th is a break.

### 3.1 The relay's states

| State | Meaning |
| --- | --- |
| `Unannounced` | the relay is being made and has not read the `hello` |
| `Idle` | between passes, no turn open |
| `Open(N, a, d)` | pass N is open, its turn's bracket open, it has asked `a` times and decoded `d` times, and nothing has halted it |
| `Halted(N, a, d, r)` | pass N is open and halted for the reason `r` of 2.2: no generation runs in it again, and its close is `r`'s |
| `Broken` | the seam broke, terminal for this copy of the loop: the coordinator loop kills and reaps it and, except under a held leave, starts a fresh copy, whose relay begins `Unannounced` (invariant 10) |

**The `hello` is read when the relay is made, before any pass.** Making the relay reads
the `hello` under its own bound of section 5, and gives either a relay that is `Idle` or
an error. The coordinator loop is never handed a relay that is `Unannounced`. **A failed
`hello` refuses the load**, as a loop folder that fails its check does: the worker kills
and reaps the loop at once and the load rolls back (`weaver-coordinator-Spec` section
2.5).

### 3.2 Events, by state

"Opens the turn" is `turn.started` with the pass's text as its request, authored before
the `pass` frame is sent. "Closes the turn" is `turn.closed`, authored before the entry
returns, with the close the row names. Where `Open` and `Halted` behave alike the row
names both.

| State | Event | Caused by | Next state | The relay does |
| --- | --- | --- | --- | --- |
| `Unannounced` | a `hello` with the version and the digest it was given | loop | `Idle` | the making succeeds |
| `Unannounced` | any other frame, end of file, a failed read, or no frame within the bound | loop | none | the making fails, naming the reason |
| `Idle` | the coordinator loop calls the entry, and a look at the socket without waiting finds nothing | coordinator loop | `Open(N+1, 0, 0)` | opens the turn, sends `pass` |
| `Idle` | the coordinator loop calls the entry, and the look finds a frame or end of file | loop | `Broken` | opens the turn, sends nothing, and closes it as a break |
| `Idle` | the coordinator loop looks before it calls the entry, and finds a frame or end of file | loop | `Broken` | opens no turn; the coordinator loop authors a turnless `loop_broken`, and a fresh copy takes the pass, or the message is refused where none starts (invariant 10) |
| `Open` or `Halted` | an `ask` of rows 1 to 3, 5, 6, 8 or 9 for pass N, a tag unused in it, `a` < 64 | loop | the same state, `a+1` | calls the row's `Ports` method, authors `loop.ask`, sends `return` |
| `Open(N, a, d)` | an `ask` of row 4 (`flush`), as above | loop | `Open(N, a+1, d)` | calls `flush(keep)`, authors `loop.ask`, sends `return` |
| `Halted(N, a, d, r)` | an `ask` of row 4, as above | loop | `Halted(N, a+1, d, r)` | asks the seat nothing, authors `loop.ask` with `null`, sends `return` `null` |
| `Open(N, a, d)` | an `ask` of row 10 (`query`), as above | loop | `Open(N, a+1, d)` | calls `query(name, params)`, its time counted toward the pass's bound (section 5), authors `loop.ask`, sends `return` |
| `Halted(N, a, d, r)` | an `ask` of row 10, as above | loop | `Halted(N, a+1, d, r)` | asks the member nothing, authors `loop.ask` with `null`, sends `return` `null` |
| `Open(N, a, d)` | an `ask` of row 13 (`change_state`), as above | loop | `Open(N, a+1, d)` | calls `change_state(name, values)`, its time counted toward the pass's bound (section 5), which authors the change's record where the member would run it; authors `loop.ask`, sends `return` |
| `Halted(N, a, d, r)` | an `ask` of row 13, as above | loop | `Halted(N, a+1, d, r)` | asks the member nothing and records no change, authors `loop.ask` with `null`, sends `return` `null` |
| `Open(N, a, d)` | an `ask` of row 19 (`consult`), as above, below the consult cap | loop | `Open(N, a+1, d)` | calls `consult(name, messages, sampling)`, which authors the consult's events; authors `loop.ask`, sends `return` |
| `Open(N, a, d)` | an `ask` of row 19, at the consult cap | loop | `Open(N, a+1, d)` | calls no port, authors `loop.ask`, sends `{"capped": n}` |
| `Open(N, a, d)` | an `ask` of row 19, and a stop or an unload is heard while it runs, or a channel of the coordinator loop's own is lost | loop, coordinator or an organ | `Halted(N, a+1, d, r)` | authors `loop.ask`, sends `{"halted": r}` |
| `Halted(N, a, d, r)` | an `ask` of row 19, as above | loop | `Halted(N, a+1, d, r)` | asks no SPU, authors `loop.ask`, sends `{"halted": r}` |
| `Open(N, a, d)`, `d` below the loop's cap | an `ask` of row 7 (`decode`), as above, and the seat completes it | loop | `Open(N, a+1, d+1)` | calls `decode`, authors `loop.ask`, sends the generation |
| `Open(N, a, d)`, `d` at the loop's cap | an `ask` of row 7, as above | loop | `Open(N, a+1, d)` | calls no port, authors `loop.ask`, sends `{"capped": n}` (2.2) |
| `Open(N, a, d)`, `d` below the loop's cap | an `ask` of row 7, as above, and the seat does not complete it | loop, coordinator loop or an organ | `Halted(N, a+1, d+1, r)` | authors `loop.ask`, sends the halt |
| `Halted(N, a, d, r)` | an `ask` of row 7, as above | loop | `Halted(N, a+1, d+1, r)` | runs no generation, authors `loop.ask`, sends the halt `r` |
| `Open(N, a, d)` | the operator's stop directive, or a forced unload, heard while the relay waits on the loop | coordinator loop | `Halted(N, a, d, r)`, `r` the directive or the unload | nothing to the loop; the next decode returns the halt, and after the operator's stop the loop has 250 ms left at most (section 5) |
| `Halted(N, a, d, r)` | the operator's stop directive, heard as above | coordinator loop | the same state | nothing to the loop, and `r` stands; the loop has 250 ms left at most. Where `r` is `"lost"` no stop is heard (section 5) |
| `Halted(N, a, d, "directive")` | a forced unload, heard as above | coordinator loop | `Halted(N, a, d, "unload")` | nothing to the loop; the unload outranks the stop, and the close is the unload's |
| `Open(N, a, d)` | an `end` for pass N with a reply of 2.2's form, `a` < 64 | loop | `Idle` | closes the turn `Clean` with the reply; the dialer receives the reply, or `ended` where it is `null`. Where it is `null` and a decode of the pass was capped (2.2), closes it `Stopped { reason: capped }` |
| `Halted(N, a, d, r)` | an `end` for pass N, as above | loop | `Idle` | closes the turn with `r`'s close; the reply is not delivered |
| `Open(N, a, d)` | a `refuse` for pass N | loop | `Idle` | closes the turn `Stopped { reason: loop }`, or `Stopped { reason: capped }` where a decode of the pass was capped (2.2); the dialer receives the stopped close |
| `Halted(N, a, d, r)` | a `refuse` for pass N | loop | `Idle` | closes the turn with `r`'s close |
| `Open` or `Halted` | any frame section 4 names a break | loop | `Broken` | authors the break's `fault`, closes the turn (below), answers `Err(LoopBroken)`, or as `r` does where the pass had halted (invariant 11) |
| `Open` or `Halted` | the pass's bound expires, in a read or in a send, or what a stop left of it does | loop | `Broken` | as a break |
| `Open` or `Halted` | the `loop.ask` of an answered ask, the `state.write` of a `write`, or the record of a `change_state`, cannot be authored | coordinator loop | `Broken` | sends the loop nothing more, closes the turn with the pass's halt (authoring nothing over a latched record), answers `Err(ChannelLost)`; no `fault`, the loop having broken nothing |
| `Open` or `Halted` | end of file, a failed read, or a failed or unfinished send | loop | `Broken` | as a break |
| `Broken` | the coordinator loop calls the entry | coordinator loop | `Broken` | opens no turn, sends nothing, answers `Err(LoopBroken)` naming no turn, at once |

**A broken pass's close.** The coordinator loop authors a `fault` event of the case
`loop_broken`, carrying the reason line of section 4, then closes the turn `Stopped {
reason: loop }`, or with `r`'s close where the pass had halted. So a refused turn and a
broken one share their close's reason and are told apart by the fault before it. A
record that has latched authors neither, as at every close (`weaver-coordinator-Spec`
section 4).

**The look before a pass.** A frame the loop sends while the relay is `Idle` stands on
the socket when the next pass opens, and the look finds it, whatever pass it names. A
frame the loop sends after the look and before it reads the `pass` cannot be told apart
from an ask of the new pass: where it names pass N+1 it is taken as one, and nothing in
the record tells it apart. The loop cannot know the new pass's text before it reads
`pass`.

**A held graceful leave halts nothing.** The turn in flight finishes what it can without
further input (`weaver-admin-Spec` section 3, S4): the pass stays `Open`, the loop may
decode and end it as it chooses, and only the leave's bound passing, a join or a force
halts it as `"unload"`. **A decode whose tool round the leave cuts answers its
generation so far**, the generation that asked the call, with `cut` `"unload"` in its
answer and in its `loop.ask`: a call out waits on outside input, so the leave
interrupts it and runs no further round, and the loop decides what the pass does next.

**A halted pass still writes and reads, and answers a query and a change `null`.** A
`write` reaches the record and the tee, and a `read` the state member, and neither
reaches the SPU, so a pass the directive or an unload halted answers them as an open
pass does, and a loop that was stopped may record why. A `query` and a `change_state`
ask the member nothing and return `null`, as a halted `flush` asks the seat nothing (the
table above), so a stop or a forced unload waits on neither, and a stopped pass changes
no row. Where the pass halted `"lost"` on a latched record, the write's `state.write`
cannot be authored, and the pass breaks by the row above.

### 3.3 Invariants

1. At most one pass is open, and passes are numbered 1, 2, 3 with no gap.
2. **Every pass opens one turn and closes it once.** `turn.started` lands before the
   `pass` frame is sent, `turn.closed` lands before the entry returns, and every event
   the pass authors falls between them.
3. Every `return` answers one `ask` of the open pass, once, in the order the asks
   arrived.
4. A pass holds at most 64 asks, and no tag twice. It runs at most its loop's
   `max_decodes` decodes (section 2.2).
5. A pass ends at exactly one of `end`, `refuse` and a break of section 4, which leaves
   the relay `Broken`. After `end` or `refuse` the relay reads nothing more of that pass,
   and any frame of it that follows is found by the next pass's look or read.
6. **At most one reply reaches the dialer per pass, at its close,** and none where the
   pass halted or broke.
7. **A halted pass runs no generation and asks the seat nothing that reaches an SPU.**
   Its close is its halt's, whatever the loop asks.
8. The relay calls no `Ports` method outside section 2.2, and calls each listed method
   with the arguments the ask carried, `decode` with the ask's `tag` beside them, which
   keys its generations' seeds (`weaver-spu-Spec` section 8.5).
9. Every event in the record is the coordinator loop's. Each answered ask authors
   exactly one `loop.ask` beside what its `Ports` call authors, a `write` its one
   `state.write` before it and a `change_state` at most one record of its change, and
   the close records `end` and `refuse`.
10. **The coordinator loop replaces a broken loop**, on the operator's approval of
    2026-12-28. It kills and reaps the copy that broke before the dialer is answered,
    and after the answer it starts a fresh copy by the enter's steps
    (`weaver-coordinator-Spec` section 2.5): the same launcher, the same path and the
    same digest expected. A message that finds no loop standing starts one before its
    pass. So a copy starts only for a message that came, at most one before its pass and
    one after it, and never by itself. Under a held leave none starts, since the
    wind-down runs without the loop. A copy that does not start is a turnless `fault` of
    the case `loop_not_started`, the agent stays loaded, and a message whose own start
    fails is answered `refused`. **A loop file changed since the enter is such a copy**:
    its digest refuses it, and the agent stands without a loop until the first text is
    back or it is loaded again.
11. **The entry's result keeps service except where the seam is lost.** A pass closed
    `Clean`, or stopped by the loop, its cap, the directive or the unload, answers the
    turn's outcome. A pass halted `"refused"`, `"faulted"` or `"unlicensed"` answers that error
    as the seat raised it, and each keeps service as a refused, faulted or unlicensed
    turn does. A break in a pass that had halted answers as its halt does, and a break
    in an open one answers `Err(LoopBroken)` naming the turn, which keeps service too. A
    pass halted `"lost"`, and one whose event the record did not take, answer
    `Err(ChannelLost)`.

## 4. Failure

**A loop that refuses keeps service.** `refuse` is the loop's own failure close: the
runner sends it where the wires failed before ending their pass (section 7). The turn
closes `Stopped { reason: loop }`, the dialer receives the stopped close naming it, the
relay is `Idle`, and the next turn opens the next pass, on the operator's answer of
2026-12-02 to the survey's first choice.

**A loop that breaks this contract, dies, or stays silent past the bound keeps service
too**, on the operator's approval of 2026-12-28. Its turn closes as section 3.2 says,
the dialer receives the stopped close naming the operator's stop where one halted the
pass and the failed loop where none did (`weaver-gate-world-contract` section 3), and
the coordinator loop replaces the loop (invariant 10). Its own memory is lost with it,
which no loop may keep between passes. What it wrote stays in state, and what its
decodes left stays in the context. **What still ends service** is a record that takes no
more and a channel lost where no organ hung up.

The breaks the relay observes, each named in one line on the worker's standard error as
the relay meets it, and the same line in the `loop_broken` fault's reason:

- A message that does not parse as JSON, or is not an object.
- A member named twice in one object.
- A frame with no `kind` that is not exactly the preamble, or a series that breaks 2.4.
- An unknown `kind`, or a `pass` or `return` from the loop.
- A member outside its kind's, a member missing, or a member of the wrong type, the
  arguments `fullness`, `flush`, `recall`, `decode`, `end` and `consult` carry either
  way included.
- An integer outside 0 to 2^64 - 1, or written with a sign, a fraction or an exponent, a
  temperature out of section 2's form, or a lone surrogate in a string.
- A `hello` with another version or another digest, a frame before the `hello`, or a
  second `hello`.
- A frame standing on the socket when a pass opens.
- A frame naming a pass other than the open one.
- A tag used twice in one pass, or a 65th ask in one pass.
- An ask outside the closed list of 2.2, a delta or a consult's `messages` outside its
  form, a consult's `name` that is not a string, a sampling object outside its form or
  range, an adapter that is neither `null` nor a string of 1 to 255 bytes, a scale
  outside section 2's form (below 0, or not finite once narrowed), a reply outside its
  form or naming no generation of the pass, a key or a written value outside its form,
  the value's spelling past 61,440 bytes included, or a query's `name` or `params`, or a
  change's `name` or `values`, outside the shape the relay judges (section 2.2).
- The pass's bound expiring in a read or a send, or what the operator's stop left of it.
- End of file, a failed read, or a send that fails or does not finish.

## 5. The bounds

**A pass gives the loop 10 seconds of its own time.** The relay's waits on the socket in
one pass, reads and sends together, the slices of a series included, are summed, and the
pass breaks when the sum passes 10 seconds. The coordinator loop's time inside a `Ports`
call, a decode's generations and tool rounds among them, is not the loop's and is not
counted, nor is a consult's generation, which is a model's time as a decode's is, except
a query's and a change's: the relay adds the time its `query` or `change_state` call
took, from the call to its return, whatever the call returned, a late or malformed
answer's wait included, so the queries and changes of one pass share its 10 seconds, and
a pass whose calls took the sum past them breaks at its next read or send, as a slow
loop does. The member's time bound holds each query far inside them (section 2.2), and a
change waits at most two seconds on each of its two asks. **A `recall`, a `shape` and a
`read` count in the same way where no answer came**, and only there, on the operator's
approval of 2027-01-01 (#1120): one that is answered costs the pass nothing, and a state
member that hangs costs it no more than its 10 seconds. A loop that stops reading in the
middle of a segmented `return`, or a slice that never comes, meets the bound like
silence does.

**The `hello` has its own 10 seconds**, from the moment the relay's making begins.

**A stop or an unload never waits on the loop to be heard.** While the relay waits on
the loop it also waits on the verb connection, as a decode's streaming wait does, so a
stop directive or a forced unload halts the pass when it arrives. After an unload the
loop has what remains of its 10 seconds to end the pass. **After the operator's stop it
has 250 ms of its own time at most**, `LOOP_STOP_BOUND_MS`, on the operator's approval
of 2026-12-28, whether the stop was heard in a wait or inside a decode, and whatever had
halted the pass before it: a healthy loop ends its pass or records why inside it, and
past it the pass breaks, so a stop ends a loop that does not answer. Either way the
close is the halt's. **A pass halted `"lost"` reads no stop**, the coordinator loop
having lost a channel of its own: it waits on the loop's end alone, for what remains of
the 10 seconds, and then the loss is answered. A stop heard before the loss keeps its
250 ms. **The one wait that hears neither** is for a fresh copy's `hello` (invariant
10), which holds the serving thread as the enter's does: a stop or an unload sent
meanwhile is heard at its end, 10 seconds at most. The pass's 10 seconds is the
Planner's ruling of 2026-11-25, to be measured against the slowest node a January loop
holds. The constants are `LOOP_PASS_BOUND_MS`, 10,000, `LOOP_STOP_BOUND_MS`, 250, and
`LOOP_PASS_ASKS`, 64, beside `LOWER_BOUND_MS` in `weaver-types` `wire.rs`.

## 6. Identity

Identity is a program's check over two records of one wire file, two arms driven by one
script: the record a wire file writes is a function of what crossed the socket in its
passes, and of nothing else the arms do not share.

**The arms' starting state.** Each arm starts from an agent made fresh by the same
steps, under the same name and the same declarations, with nothing in its state and the
same wire file laid, and runs the same script of loads, turns and unloads. Neither arm
is a second load of the other's agent, so the two shapes hold the same runs and each
load's lineage names its own arm's save points. Each arm mints its own run identifiers,
so "the same runs" means the same runs under the names step 3 gives them.

**What the script drives.** Each path of the wire file under test at least once. For
the context-keeping loop (section 8): a first turn with nothing seated, a later turn, pressure
with its flush and recall, a first turn on a later load with earlier runs (the
continuity line), and a first turn with a prompt seated.

**The comparison** is over parsed values, each event's canonical line parsed as JSON,
event by event. Two values are the same where they are of one JSON type and equal: a
boolean never equals a number, an integer never equals a float, and `0.0` is not `-0.0`,
while an object's members in another order are the same object. The two records are
identical when they hold the same events, in the same order, with the same values, after
exactly these three steps and no others, and under the digest rule that follows them:

1. Every envelope's `wall_ms` and `monotonic_ns` are set aside, and so are the values of
   each `model.measurement`'s `payload.timings.prefill_ns` and
   `payload.timings.decode_ns`, whose presence is still compared, and the values of each
   `match`'s `payload.started_ns`, `payload.script_ns` and `payload.translate_ns`, a
   Stopped `match`'s `payload.bound.value` where `payload.bound.name` is
   `turn_internal_ms`, each `held` `turn.path`'s `payload.deadline_ns` and
   `payload.deadline_wall_ms`, and each `loop.ask`'s `payload.translate_ns` and
   `payload.script_ns` (version 7, section 2.5) (`weaver-trace-Spec` section 3), whose
   presence is still compared. The clocks differ between any two runs, and the two
   timings are elapsed times as the clocks are, taken by the SPU (`weaver-spu`
   `decoder/session.rs`) and rendered into every measurement (`main.rs`); the six of
   `match` and `turn.path`, and the two of `loop.ask`, are clock readings and elapsed
   times the coordinator loop takes. These twelve and no others: a timing added to the
   record later fails the comparison until this step names it. **Every `admin.act` event
   is set aside whole**, envelope and payload: the records admin queued before each
   arm's load are acts around the run, never the run's conduct, and their times, uids
   and inputs differ between any two arms as the clocks do (`weaver-trace-Spec` section
   3). Every other event keeps its sequence, and every sequence a payload names (a found
   read's `written`, a recall's `returned`) is compared as written. **Both arms' runs
   must hold the same number of `admin.act` events after each `load`**, since each one
   takes a sequence ahead of the run's conduct. The instrument drives both arms through
   the same acts, and a pair whose counts differ fails the comparison naming the run and
   the two counts, rather than being renumbered.
2. Each arm's load events' `composer` is checked to hold the wires' form with the laid
   wire file's digest, then set aside.
3. In each arm, every identifier the arm minted is replaced by a name wherever it
   stands whole in the record, by one rule and not a list of members. **The arm mints**
   its runs and its save points: every value of an envelope's `run`, and of a
   `save_point` event's `save_point` and `name`. **Wherever it stands** is every string
   of every event, envelope and payload, as the whole string or inside a longer one: a
   lineage, a reset's `prior_run`, a recall's `returned`, a `shape` or `recall` answer a
   `loop.ask` records, a decode's delta in its arguments and in its `model.request`, a
   reply, and any member added later, with no step naming it. The names are given in
   the order the identifiers first appear, events in record order and each event's
   members in canonical order, `M1M` for the first met, `M2M` for the next new one,
   the same identifier always by the same name, and a longer identifier is replaced
   before any it contains. **`M` is a marker no literal text can match**: the script
   chooses one character that stands nowhere in either arm's record before renaming,
   uses it in both arms, and opens and closes every name with it. Where every character
   stands somewhere in the two records, so none is free, the test fails as unmeasured,
   saying that no marker was free, and compares nothing. A renamed string then
   reads back one way only, as its literal text and its names in order, so no text an
   arm wrote becomes a name and no two different texts compare equal after renaming,
   even where a name meets literal text. The renamed arms are then compared, so wherever they are
   equal the map between the two arms' identifiers is one to one. The envelope's
   `session` is the declaration's, the same in both arms, and is compared as it stands.

**An identifier inside a digest cannot be renamed.** A digest is compared as it stands:
`value_sha256` and `value_bytes`, `arguments_sha256` and `arguments_bytes`
(`weaver-trace-Spec` section 3), each entry of the identity recall's `seated`, the laid
wire file's and the declaration's digests. A save point's `save_point` is a digest too,
but the arm minted it, and step 3 renames it. **A digest whose two arms' values differ
fails the test as unmeasured, naming the event**, never as a difference, since the
script cannot tell an identifier inside it from a difference in what it covers. A
`shape` or `recall` answer past the line bound is always such a digest, since it holds
the arm's run identifiers, so the script keeps those answers within the bound. Where a
model event differs as well, the generation clause below reports it first. **A written
value is never a digest while its `loop.ask` line leaves the envelope the room section
2.2 states**, about 985,000 bytes: its bound keeps it whole on the `state.write`, in the
`loop.ask` of the write and in that of every read that returns it, so step 3 reaches an
identifier inside it as it reaches any string, and no step is added for it. An envelope
past that room digests it, and the digest rule above holds for it as for any value.

The declaration's digest is not set aside. The election of the loop does not live in the
declaration, so both arms load the same declarations and each digest is equal.

**The record's identity does not cover the saved image.** A save point's `save_point` is
the digest of its file, and its `name` carries a stamp that holds the clock
(`weaver-state` `save_point.rs`), so the renaming of step 3 is right and hides the
image's bytes.

**Generation must repeat for the arms to agree.** The record holds the model's output
and `model.field`'s probabilities as `f32`, equal only where generation repeats bit for
bit. Where the two arms differ in a model event, the test reports that generation did
not repeat, and does not report the wire file as unlike itself. **A generation whose
request held an identifier step 3 renamed** had a different input in each arm, since the
model read the identifier as it stood: where it differs, the test fails as unmeasured,
naming the event, and reports neither.

**Two timing paths are outside the comparison, read by four marks.**

- The `RecorderCommitPressure` fault reads the recorder's queue depth at the turn's end,
  which depends on the writer's timing. The script keeps each session short of the
  high-water mark (`weaver-trace` `writer.rs`, 768 queued records). The worker's log
  reads the same mark a second way: its queue line names the peak the trace queue
  reached and the mark, and a peak at or past the mark is the third mark of an unclean
  arm.
- The state seam's answer bound of 2 seconds (`state.rs`:27). A late `recall`, `shape`,
  `read` or `query` answers `null` and changes the delta or the pass. A query that meets
  its time bound in one arm and not the other answers `interrupted` in one arm alone
  (section 2.2), so the script keeps its queries well inside that bound, and a query
  answered `interrupted` in either arm is the fourth mark of an unclean arm.

Every arm must hold none of the four: no pressure fault, no queue peak at its mark in
the worker's log, no answer the state seam timed out, and no query answered
`interrupted`. A timed-out answer is a `fault` `state_unanswered` in its turn. An arm that holds one is run again, at most three times, and
then the test fails.

A difference outside the three steps and the digest rule is a failure of the test,
never a field to add after the fact. Adding a step or a field is a change of this contract.

## 7. What each party supplies and guarantees

- **The coordinator loop** answers every listed ask by the listed `Ports` call, authors
  what that call authors and the ask's `loop.ask`, opens and closes each pass's turn,
  delivers at most one reply at the close, keeps the bounds, and refuses every break it
  observes. It holds no opinion of the loop's content and decides nothing of when a turn
  ends.
- **The loop** holds nothing between passes, and asks for what it needs. A node is a
  pure function of what crossed the socket in its pass: no clock, no randomness, no
  file, no network, no state kept between passes (the rulings of 2026-11-11, section
  6.3, items 4 and 5). A set of strings has no fixed order between two loads, since each
  process seeds its string hashing, so a node that iterates over one is not the same
  function of its pass in the next load. The board client keeps at most four asks
  outstanding, sends `end` and `refuse` with no other ask outstanding, sends at most one
  `end` per pass, and names in a reply only a decode of its pass that returned a
  generation. **It numbers its tags in the order it sends asks**, from 0 in each pass,
  so a decode's tag, which keys its generations' seeds (`weaver-spu-Spec` section 8.5),
  is its place among the pass's sends. That place follows the wire file's program and
  the order the returns it waits on arrive in, and returns carry no ordering promise
  across tags. A board that names a decode's tag from the call rather than from the
  count is not in this version. It checks each frame it would send by the rules of
  sections 2 and 3, and sends none that breaks them.
- **The board's `turn` helper** keeps a loop of one decode short: `board.turn(delta,
  sampling=None, adapter=None, scale=None)` asks `decode`, then ends the pass with the
  reply `{"decode": n}` where
  it returned a generation, or with no reply where it returned a halt or the cap, and
  returns nothing, the pass being ended. A wire file written against version 1's `turn` keeps
  its shape through it.
- **The board's `decode()`, `turn()`, `flush()` and `fullness()` send `scale`**, `None`
  by default, sent as `null`, the declared scale (the adapter scale amendment, SCL-1).
  The board checks a number by section 2's form before it sends, and never sends a
  non-finite scale as `null`.
- **The board's `consult`**, `board.consult(name, messages, sampling=None)`, asks
  `consult` and returns its value parsed, one of section 2.2's four. It checks the name,
  the messages and the sampling by the rules of section 2.2 before it sends, an empty
  list of messages included.
- **The board's `write`**, `board.write(key, value)`, asks `write` and returns its
  `true` or `false`. It checks the key, the value's form and the spelling's bound by
  the rules of section 2.2 before it sends, measuring the spelling it sends, which is
  the spelling the relay measures.
- **The board's `read`**, `board.read(key)`, asks `read` and returns its value: `None`
  where the member did not answer, and otherwise the found flag and the value parsed.
- **The board's `query`**, `board.query(name, params)`, asks `query` and returns its
  value: `None` where the member did not answer, and otherwise the refusal's reason, or
  the columns, the rows, `more` and any `frame` parsed. It checks the name's and the
  parameters' shape by the rules of section 2.2 before it sends, the shape the relay
  judges, and leaves the schema's judgment to the member.
- **The board's `change_state`**, `board.change_state(name, values)`, asks
  `change_state` and returns its value: `None` where it is not known what came of it,
  and otherwise `{"landed": True}` or the refusal. It checks the shape of section 2.2
  before it sends and leaves the schema's judgment to the member.
- **The runner** reads the wire file once, hashes those bytes, compiles from them and
  not from the path, checks the grammar below, sends the `hello`, and calls
  `on_turn(board, text)` once per pass. Where `on_turn` fails before its pass ends (it
  raises anything, it exits, it returns with its pass open, or the board refuses a frame
  of its), the runner reads the returns of any asks outstanding and refuses that pass.
  Where `on_turn` raises after its `end` or `refuse` is sent, the pass stands as it
  ended, and nothing more is sent. The runner and the relay stand ready for the next
  pass, which the coordinator loop opens with the next turn, a refused pass keeping
  service. The coordinator loop's breach is told by what the board met (a frame the
  coordinator loop sent that breaks the contract, its end closed inside a segment
  series, or the end gone inside a pass), and never by what `on_turn` raised. Then the
  runner exits 1, whatever the wires did after. At the coordinator loop's end of file
  between passes it exits 0. A leave gives it 2 seconds for that, and then kills it
  (`weaver-coordinator-Spec` section 2.5).
- **A limit of the interpreter's** (`RecursionError`, `MemoryError`) met while the board
  parses a return loses no frame. The board keeps the frame's bytes before it parses
  them. A limit met in a wire file's wait is raised to the wires as it is, and the
  runner's refusal reads the kept bytes again at its own depth, where a limit is the
  frame's own and a breach.

**What the runner says.** Every line the runner writes on its standard error is one JSON
object in ASCII, `{"loop": <word>, "pass": <n>, "reason": <text>}`, `pass` present where
a pass is open. A reason past 1024 characters is cut there and ends
` ... (cut at 1024 of <n> characters)`: a refused or raised line's reason is the wire
file's own exception text, and the worker holds and logs every line. The words:

- `start`: the runner ends before its `hello`, exit 1 (exit 2 for a wrong count of
  arguments). The reasons:
  - an interpreter older than Python 3.12, named with its version
  - the file unreadable, or not UTF-8
  - the grammar below, naming the line
  - a file `compile` refuses after the parse took it (a `break` outside a loop), naming
    the line
  - descriptor 3 not the loop's end of a socket pair (closed, or not a socket)
  - the hello that cannot be sent, the coordinator loop's end gone
  - a file nested past the interpreter's limits: "the wire file nests past the
    interpreter's limits".
- `refused`: a pass the runner refused, with what `on_turn` raised.
- `raised`: `on_turn` raised after its pass ended.
- `unrefused`: a pass the runner could not refuse, exit 1.
- `broken`: the coordinator loop broke the contract, exit 1.
- `end`: the coordinator loop's end of file, exit 0, carrying `passes`, `ended` and
  `refused`: the passes served, those ended by `end`, and those ended by `refuse`, the
  wires' own refusals among them.

A line that cannot be written is let go: the pass is refused whether or not its line
was written. The launcher's refusal takes the same form with the word `launch`
(`weaver-coordinator-Spec` section 2.5).

**The wire file's grammar, as what is allowed.** One Python 3 module, UTF-8 whatever a
coding line names, a leading byte-order mark dropped. At the top level it holds only:

- a docstring.
- the imports `import weaver_board`, `import json` and `import re`, each whole, with no
  alias and no other module.
- constants, a name assigned once to a literal: a scalar, or a tuple whose elements are
  scalars or such tuples, nested to any depth (the operator's answer of 2026-12-02 to the
  survey's eighth choice). A scalar is a string, an integer, a float, `True`, `False` or
  `None`. An integer or a float may carry one leading minus. Nothing else carries a
  sign: no plus, no second minus, no minus over `True` or `False`. A rule table is
  written as a tuple of tuples, and every kind a constant may be is immutable, so
  nothing a pass reads can be changed by another (section 6.3 item 5 of 2026-11-11).
- function definitions, with no decorator.

It defines `on_turn(board, text)`. No name it assigns, defines or takes as an argument
begins with two underscores. Inside a function there is no `global`, no `nonlocal`, no
import, no class, no name among `open`, `exec`, `eval`, `compile`, `__import__`,
`input`, `globals`, `locals`, `vars`, `getattr`, `setattr`, `delattr`, `hash` and `id`,
no type parameter, no name beginning with two underscores, no attribute name beginning
with an underscore, no assignment to an attribute or deletion of one, no assignment or
deletion by subscript into an attribute, and no default argument that is not a literal
of the kinds a constant may be. Anything else is refused before the file runs, naming
the line.

**The check helps the author. It is not the boundary.** A syntax check cannot hold a
determined program. The three modules a wire file may import reach the rest of the
standard library by attribute (`json.codecs.builtins.open`, for one), so the grammar
keeps no wire file from a file, from a socket, or from state kept between passes.
Keeping the rulings of 2026-11-11 is the author's work. The launcher's walls (the
account, no-new-privs, the limits, the filter with no new socket, Landlock read-only)
are what hold the loop.

## 8. No default loop, the relay's fixture and the loop library

**No default loop is laid** until a release decides one (the operator's ruling of
2026-12-08, `weaver-coordinator-Spec` section 1). No loop ships with the stack, and an
agent is laid with none. From version 7 an agent lays several loops by name, and a
serving run stands only where every loop its routes name is laid (section 2.5). The
operator builds its first loop in Weaver Web, which lays it through admin's
`install-loop` (`weaver-admin-Spec` section 4). A serving run with
no loop laid is refused.

**The one-line loop** is a fixture of the relay's test and never the product's:
`crates/weaver-coordinator/tests/fixtures/one-line-wires.py`, which no install lays and no
carry set carries. Each pass calls `board.turn` with the turn's request alone, one
`user` message whose text is the request unchanged, so it asks one decode with the
load's sampling and adapter, at the declared scale, and ends with that decode as its
reply, or with no reply
where the decode halted. It asks nothing else and never flushes. Its prompt is the one
state holds, and with nothing seated it runs with none.
`crates/weaver-coordinator/tests/recorded_loops.rs` runs it behind the relay against a
scripted seat and compares every ask in order, its arguments and the delta's bytes with
the fixture `tests/fixtures/one-line-loop-expected.json`, recorded from it in act 7's
C3. It proves the seat and the asks with the smallest loop. Changing the fixture changes
what the relay is held to.

**The loop library** holds example loops beside the runner, under
`loop-runner/library/`. No install lays them, and an operator gives one to an agent as
its wire file through admin's `install-loop` (`weaver-admin-Spec` section 4). Its first
is the
**context-keeping loop**, `library/context-keeping.py`: the loop that was compiled into
the worker until the Python loop's act removed it, with the pressure flush, the
recall's re-entry, the continuity line
and `SYSTEM_PROMPT`. The same test runs it against the fixture
`tests/fixtures/context-keeping-expected.json`, that loop's one record, its
turn-context election's cases and its ask removed and its turn read as a decode and an
end. One of its cases, a `null` fullness on a later turn, is no longer what the loop does,
and the test names it. The points below are what that fixture's inputs reach, and every
fixed sentence.

**The library's second loop is `ste-default.py`**, the default loop of
`state-management-spec-15` VB-LOOP: the nine stages of that Spec, composed from version
7's asks (section 2.5). Version 7's code act writes it, and no install lays it. It is a
worked example an operator may lay, change or ignore.

**The library's third loop is the bare loop, `bare.py`**, the workflow document
`Loops/bare-loop.md`: a baseline with nothing added. Each pass asks `seated`, then
`flush` with `keep` 0, then one decode through `board.turn`, with the load's sampling
and adapter at the declared scale. Its delta is the request as one `user` message, led
by a `system` message of empty text where nothing is seated, which matches a stock
server's prompt for the Granite family and is not claimed for another (`bare-loop.md`
2.04). A flush answered `null`,
one whose `resident_after` passes its `resident_before`, one that leaves an unseeded
context with a `resident_after` other than 0, and one that leaves a seated context with
0, each refuses the pass. No install lays it. `crates/weaver-coordinator/tests/recorded_loops.rs` holds it
to its cases, written in the test.

**The library's fourth loop is the /remember loop, `remember.py`**, the workflow
document `Loops/remember-loop.md`, on the operator's approval of 2026-12-28. It keeps the
conversation in the context across turns. A line that is a search command, `/remember X`
or `Examine your memory for X`, asks the named query `search_said` for the exchanges of
every session that hold the words of X, and sends what it answers to the one decode of
the pass, before the line. Where nothing is found, or the search did not run, the pass
ends with the loop's own text and no decode. Past three quarters of the context it
flushes to the identity prefix and puts back the last turns of the run from `recall`. The
query is declared by `Loops/remember-schema.toml`, which an operator lays. No install
lays the loop. `crates/weaver-coordinator/tests/recorded_loops.rs` holds it to its cases,
written in the test.

**The library speaks version 8.** The board, `loop-runner/weaver_board.py`, which every
loop of the library imports, holds the version the runner's `hello` names, sends `scale`
on `decode`, `flush` and `fullness`, asks `query` through `board.query` and changes a
row through `board.change_state` (section 7). The frame fixture it shares with the
relay, `crates/weaver-coordinator/tests/fixtures/loop-frames.json`, names version 8, carries
`"scale": null` on each of those three asks and the `query` and `change_state` frames,
valid and broken, and a `weaver-loop/7` `hello` is refused as any other version is
(section 3.1).

**The library also holds the docs lookup loop, `docs-lookup.py`, and its control,
`docs-lookup-control.py`**, the workflow document
`Loops/docs-lookup-loop.md`. Each pass asks the bare loop's decode, then the named query
`last_tool_result`. Where it shows that the turn's newest program failed, the pass asks
`find_docs` for the names in the error, flushes, and asks one more decode, of the request
with the reply's code, the end of the error and the documentation found. A pass whose
first decode halted or was cut, or whose second flush is not confirmed, asks nothing
more, and an error that names nothing asks for no documentation. The control is
the same file but its docstring and one constant, and leaves the documentation out of
that decode's message. Both need the two queries, which the example
`Loops/docs-lookup-schema.toml` declares. No install lays them.
`loop-runner/test_docs_lookup.py` holds them to their cases and to each other.

**The fixed text, byte for byte.** Each block is one string, with no newline at its end
unless one is written as `\n`.

```text
SYSTEM_PROMPT
You are a careful assistant. Answer from what you know, say plainly when you do not know, and keep answers as short as the question allows.

the re-entry's opening sentence
The working context was reset to stay within its limit. Recent conversation, restored from the session's record:

the sentence for an unreachable record, its first character a newline
\n(The record could not be reached: continue from the request alone.)

the continuity sentence, {prior} and {turns} as decimal integers
Continuity: this session held {prior} earlier {runs_word} with {turns} completed {turns_word} before this one. The conversation content of those runs is not in your context.

the words and joins
run | runs | turn | turns | user | assistant | ": " | " ..." | "\n" | "\n\n"
```

**The asks:**

- `seated` is asked first.
- `keep` is 0 in both flushes, and the recall asks `last_turns` 4, `RECALL_TURNS`.
- `first_turn` is asked. `fullness` is asked only on a later turn. Where
  it is `null`, or its `resident` is its `prefix`, the recall is asked with no flush.
  Under pressure the flush is asked and its answer
  ignored, then the recall. `shape` is asked only on a first turn with nothing seated.
- **Each pass ends through `board.turn(delta)`**: one decode with the load's sampling
  and adapter, at the declared scale, and the reply is that decode, or none where it halted.

**Pressure** is `capacity > 0` and `resident * 5 >= capacity * 4`, each product
saturating at 2^64 - 1 as Rust's `saturating_mul` does. Python's integers do not
saturate, so the wires clamp both products (resident 2^62 against capacity 2^63 is
pressure in Rust and not in plain Python).

**The delta**, in this order, each message one text block:

1. The opening, role `system`, only where the turn is first and nothing is seated.
   Its text is `SYSTEM_PROMPT`, or `SYSTEM_PROMPT`, `"\n\n"` and the
   continuity line where there is one.
2. The re-entry, role `system`, only where the recall was asked.
3. The request, role `user`, its text the turn's text unchanged.

**The re-entry:** `SYSTEM_PROMPT` and `"\n\n"` only where nothing is seated, then the
opening sentence. A `null` recall appends the unreachable sentence and nothing after
it. Otherwise each quoted line follows as `"\n"`, the speaker, `": "` and the kept text.

**The quoting:**

- Only `message.user` and `message.assistant` are quoted, as `user` and `assistant`.
  Every other kind is skipped.
- A recalled event with no pair keyed `content` is skipped. Where several are, the first
  is read.
- One budget of 600 bytes, `QUOTE_BOUND`, is shared across the whole recall.
- `content` is parsed as JSON as `serde_json::from_str::<Value>` parses it at the locked
  version, 1.0.151, with the feature `float_roundtrip`. A text it refuses yields no
  line. Python's `json` module takes more, and each of these is an input of the test:
  `NaN`, `Infinity` and `-Infinity`, a lone surrogate escape, a number past the range
  of a double (serde refuses it), and nesting 128 levels deep (serde counts down from
  128 and refuses at 0, so 127 levels parse and 128 do not).
- **The one known difference.** serde_json's `raw_value` reads an object whose first
  member is named `$serde_json::private::RawValue` as that member's string parsed as a
  fresh document, its nesting counted afresh. The wires stay plain and read such an
  object as an object. No text a user types makes a member's name, so no pass reaches
  it, and a test pins each side.
- A value that is not a list yields no line. An element that is not an object, or has no
  string `text`, is skipped.
- The budget is checked before each block, and a block met at a budget of 0 is skipped.
- Words split on the Unicode `White_Space` property, Rust's `split_whitespace`. Python's
  `str.split()` also splits on U+001C to U+001F, which Rust keeps inside a word.
- A word's cost is its length in UTF-8 bytes, not in characters.
- The budget counts the words and not the single spaces that join them.
- A word longer than what is left sets the budget to 0, appends `" ..."` with its own
  leading space, and ends the block. A block whose first word is too long is the line `"
  ..."`.
- A word exactly as long as what is left is kept, and the next word, if any, then
  appends `" ..."`.
- A block of whitespace alone, or an empty `text`, yields an empty line, so the
  speaker's label stands alone.

**The continuity line:** a `null` shape is no line. The earlier runs are all but the
last, and there is no line where the shape holds fewer than two runs. Each earlier run
contributes its first `turn.closed` count, or 0. The two counts take `run` or `runs` and
`turn` or `turns` by whether each is exactly 1. The sum is taken modulo 2^64, as the
release build of the loop the fixture was recorded from wrapped it, and the test's
inputs hold no sum past 2^64 - 1.

**The crossing.** Each string crosses the relay as the same Unicode text. A recalled
pair's value reaches the wires as the member's string, so the bytes the wires parse are
the bytes serde wrote.

## 9. Vocabulary

- **Pass:** one call of the entry, one turn, from `pass` to `end`, `refuse` or a break.
- **Wire:** one `ask` and its `return`, under one tag. The coordinator loop sees wires
  and nothing else.
- **Decode:** one ask of row 7: the model's answer to a delta, its tool rounds inside
  it, returned to the loop and delivered to no one until the loop names it in a reply.
- **Reply:** what the dialer receives at the pass's close, named by `end`.
- **Write:** one ask of `write`: a keyed value put into state through the record, its
  `state.write` crossing the tee whole.
- **Read:** one ask of `read`: the newest value written under a key, asked of the state
  member.
- **Query:** one ask of `query`: a named query of the agent's laid schema, run by the
  state member over the declared tables, read only, its answer bounded and recorded
  whole.
- **Consult:** one ask of row 19: a further model's answer, returned to the loop and
  recorded as no message.
- **Cap:** the most decodes one pass of a loop may run, its `max_decodes`, and apart
  from it the most consults.
- **Halt:** a decode the seat did not complete, after which the pass runs no
  generation and its close is the halt's.
- **Node:** a Python function in the wire file that makes asks. `on_turn(board, text)`
  is the root node, called once per pass.
- **Board:** the loop's handle on its end of the pair, through which every wire runs.
- **Relay:** the coordinator loop's function that answers the entry by the loop.

## 10. What this document changes elsewhere

Version 8 lands with these, in the same act:

- `weaver-coordinator-Spec` sections 3 and 6: the consult port, and the further models
  asked.
- `weaver-coordinator-spu-contract` section 2: who flushes a further model's context to
  nothing.
- `weaver-trace-Spec` section 3: `consult.request` and `consult.output`.
- `weaver-types-Spec` sections 2 and 4: the two kinds a rule may name, and the
  consult's refusal record.

Version 2 lands with these, in the same act:

- `weaver-gate-world-contract` section 2 (the seeding line retired) and section 3 (the
  `ended` close, the loop's stopped close).
- `weaver-coordinator-Spec` section 6.1: the bracket per pass, the decode port, the halt,
  and the seeding through the `Seeding` run with no generation.
- `weaver-trace-Spec` section 3 and `weaver-trace-PRD` section 3.1: `loop.ask`,
  `flush`'s `keep`, `turn.started`'s request, the clean close's reply, `StopReason`'s
  `loop`, the `loop_broken` fault, and `flush` and `recall` inside a pass carrying its
  turn.
- `weaver-agent-PRD` sections 5.5 and 9: the loop is the laid wire file, with no
  compiled loop, and its install is no longer parked. Section 6.1: no work prompt
  enters through admin, and the system prompt enters through admin's `install-state`.
- `weaver-types-Spec` section 4: `FaultCase::LoopBroken`.
- `weaver-spu-Spec` section 6 and the adapter amendment (ADP-7): the declared set and
  the switch per generation, and `model.request` naming the adapter each generation ran
  under. These land with the SPU's own acts, after this one, and until they do only
  `null` decodes.
- `weaver-coordinator-spu-decode-contract`: flush and elision valid between generations,
  a pass's decodes included.
- `weaver-coordinator-PRD`, `weaver-state-PRD`, `weaver-internal-PRD`,
  `weaver-admin-coordinator-contract` and `Loops/basic-inference-loop.md`: the compiled loop
  retired, and the loop ending the pass.
- `Loops/diagnostic-replay-loop.md` section 1: the loop an agent serves under.
- The turn-context election retires and context management is the loop's (the
  operator's ruling of 2026-12-02): `weaver-types-Spec` sections 2 and 4,
  `weaver-coordinator-Spec` section 6.1, `weaver-trace-Spec` section 3,
  `weaver-admin-coordinator-contract`, `Loops/diagnostic-replay-loop.md` and the runbook's
  `--turn-context`. Version 2 has no `turn_context` ask. The ask and its port went with version 2's relay. Loop 0's cut, the parse
  and the enter's member still read the election, and go with a later code act.

Version 3 lands with these, in the same act:

- `weaver-trace-PRD` sections 3.1 and 11, and `weaver-trace-Spec` sections 3, 10 and
  11: the `state.write` kind, its payload, `STATE_WRITE_VALUE_BOUND`, and its floor on
  the tee.
- `weaver-coordinator-trace-contract` section 3: the two kinds the loop's asks author.
- `weaver-coordinator-state-contract` section 2: the `state.write` distillate sent whatever
  the election.
- `weaver-coordinator-state-contract` sections 2 and 3, `weaver-state-PRD` section 4 and
  `weaver-state-Spec` sections 4 and 5: the `read` ask, its answer and the member's
  query.
- `weaver-coordinator-Spec` section 6: the write port and the read port.
- In its code act, after this one: the runner's and the relay's version constants, the
  board's `write` and `read`, the relay's two rows, the two ports, the kind, the floor in
  `distill` and the member's ask.

Version 4 lands with these, carried from `weaver-spu-adapter-scale-Spec-amendment`
(SCL-1 to SCL-4):

- `weaver-coordinator-spu-decode-contract` sections 2, 3 and 5, and `weaver-types-Spec`
  sections 2 and 4.4: `scale` on the decode seam's directives and answers, the two
  directives the replay alone sends, the four refusals and `SamplingMember::Scale`, and
  the declared scale at least 0.
- `weaver-coordinator-Spec` section 6: the decode, flush and fullness ports' `scale`, the
  fullness pair per context, the elide port's scale, and the wind-down's flush of every
  context.
- `weaver-trace-Spec` section 3: the `model.context` kind, the generation's scale on
  `model.request` and `model.measurement`, and `scale` on `flush` and `elision`.
- `weaver-spu-Spec`, the LoRA loading amendment and the adapter binding amendment: one
  context per scale.
- In its code act: the runner's, the board's and the relay's version constants, the
  relay's presence and form checks for `scale` on rows 3, 4 and 7, the board's
  `decode()`, `turn()`, `flush()` and `fullness()`, and the frame fixture.

The named query landed with these, and its code act took version 5:

- `weaver-coordinator-state-contract` sections 2 and 3: the `query` ask, its answer forms,
  its bound and its reach over the declared tables.
- `weaver-coordinator-Spec` section 6: the query port, the relay's judgment of its shape,
  its `null` in a halted pass and its time in the pass's bound.
- `weaver-state-PRD` section 4 and `weaver-state-Spec` sections 3, 4 and 5: the
  proof's parameter spelling and `json` origins, the member's answer,
  `QUERY_ANSWER_BOUND`, `QUERY_TIME_BOUND` and their instruments.
- `weaver-trace-Spec` sections 3 and 10: the query's `loop.ask` and its instrument.
- `weaver-types-Spec` section 2.1, `weaver-admin-Spec` section 4 and
  `weaver-admin-operator-contract` section 8.16: the ask that runs a named query, cited
  where each said it was a later act's, and in the first, a parameter spelled `:name`
  alone.
- In its code act: the runner's, the board's and the relay's version constants,
  `QUERY_PARAMS_BOUND` at the relay and the board, the frame fixture, the board's
  `query`, the relay's row, the port and the member's ask.

Version 6 landed with these, in one act with its code (the change of a row):

- `weaver-coordinator-state-contract` section 2: the `prepare` ask, the change's state
  table, and the two new kinds on the tee.
- `weaver-coordinator-Spec` section 6: the change port.
- `weaver-state-Spec` sections 3 and 4: the proven writes run, the `prepare` ask, the
  three landings, the numbers not given again, and what a rebuild drops.
- `weaver-trace-PRD` section 3.1 and `weaver-trace-Spec` sections 3, 5, 10 and 11:
  `state.change` and `state.remove`, a loop's `state.append`, and `written` on the ask.
- `weaver-types-Spec` section 2.1: the two kinds in the floor's vocabulary, which no
  rule names, and the ask that runs a prepared write.
- `state-management-spec-15` VB-ORIGIN and VB-APPEND, and `state-management-spec-16`
  TF-RULE and TF-WRITE.

Version 7 lands with these, in the same act (the loops by source, section 2.5):

- `state-management-spec-15` sections 1, 4, 5, 6, 7, 8, 10 and 11: VB-LOOP and
  VB-ROUTE, the nine stages as the default loop, and the `routes` table.
- `weaver-trace-Spec` section 3: `turn.started`'s `source` and `loop`, `loop.ask`'s
  `translate_ns` and `script_ns`, `turn.path`'s `untranslated` and `held` for the asks,
  `rephrase` retired, `StopReason`'s `held`, and `state.clear` naming nine tables.
- `weaver-coordinator-gate-contract` section 2 and `weaver-gate-world-contract` sections 1
  to 3: the access rule derived from the routes, `dialer_groups`, and the reply as the
  loop ends it.
- `weaver-admin-operator-contract` section 8.18: `install_tables` installs the nine
  tables.
- In its code act, after this one: `install-loop`'s name and `max_decodes`
  (`weaver-admin-Spec` section 4, `weaver-admin-operator-contract`), the worker's runner
  per laid loop (`weaver-coordinator-Spec` sections 1 and 6), the version constants, the
  relay's rows and breaks, the board's asks, the frame fixture, the library's
  `ste-default.py` (section 8), and `GateInstruction`'s access rule retired from the
  declaration (`weaver-types-Spec`, `weaver-gate-Spec` section 3).

Each code act that makes a sentence of version 2, 3, 4, 5 or 6 true lists, in its pull
request's body, the standing sentences it changes (the Planner's ruling of 2026-11-25,
point 11).
