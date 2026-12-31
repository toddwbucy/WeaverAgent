# weaver-spu Spec: adapter scale per model call amendment

**Status:** MERGED.

**Landing PR:** #801, carried into the documents it amends and its code by #804, and extended by #806 (SCL-3 to SCL-5 for batching)

**Version:** 0.3
**Date filed:** 2026-12-15
**Document ID:** `weaver-spu-adapter-scale-Spec-amendment`
**Parent:** `weaver-spu-PRD`
**Editorial:** Per the Working Rules.

## 0. Authority and scope

**SCL-0.** The operator approved this on 2026-12-15: "having it set per request,
yeah, we're going to need that. In fact, if we don't have that, the engine is not
ready to test." And: "let's try keeping a separate cache for each side of the STE
translation." And: "we should be doing single batch runs right now." The planning
seat settled the cells the first draft left open on 2026-12-15, and section 8 records
each where it is written.

This amendment lets the loop choose the adapter's scale for each model call. The
declared scale stays the default. A cache computed at one scale is never used at
another. Every context records the scale it was attached at, and every generation the
scale it ran at. Each forward pass carries one request.

It amends the clauses and sections mapped below. The grounds are SPU PRD sections 4.1,
7 and 14, the LoRA loading amendment LORA-1 to LORA-5 and the adapter binding
amendment ADP-0 to ADP-3.

| Clause | Destination | Change |
| --- | --- | --- |
| SCL-1 | `weaver-coordinator-loop-contract` 2.2 (rows 3, 4 and 7) and its version, `weaver-types-Spec` 2 and 4.4, ADP-5's script check, the board client | The `scale` of the loop's `decode`, `flush` and `fullness` asks |
| SCL-2 | `weaver-coordinator-spu-decode-contract` 2 and 5, `weaver-types-Spec` 4.4, SPU Spec 8 and 9 | The scale on every exchange that reaches a context, and two directives the replay alone sends |
| SCL-3 | SPU Spec 3, 4.2 to 4.5, 7 and 7.5, LORA-3, LORA-4, ADP-2's capture window, `weaver-coordinator-Spec` 6 (the context ports) | One scale under every generation, met by one context per scale |
| SCL-4 | SPU Spec 6, `weaver-trace-Spec` 3 (a new `model.context` kind, `model.request`, `model.measurement`, `flush`, `elision`), ADP-3 and its consumer table (the coordinator loop replay, `weaver-diagnostic`'s `ReplayIdentity`) | The record of what ran, what a replay compares, and two members reserved for batching |
| SCL-5 | SPU Spec 3.1.1 and 4.1, the device pair amendment PAIR-3 | One request per forward pass, and the measurements that can lift it |
| SCL-6 | SPU Spec 10, LORA-7 | The tests |
| SCL-7 | SPU Spec 3.1 | What #798's engine pin changes |
| SCL-8 | SPU Spec 12 | The cells the first draft left open, settled |

The baseline is main at `d9cb3b354d22b0b887265a4918a374d138604daa`. The engine pin is
`toddwbucy/llama-cpp-rs` at `bebe55d`, with llama.cpp `e21cdc11` vendored. Draft #798,
at `47e8a69b`, moves it to the fork at `4389729`, with llama.cpp v1.1.1 (`1579b025`)
vendored (SCL-7).

**Clauses this amendment replaces.**

- LORA-1's "no default" and LORA-3's "It retains the scale with that identity" stand
  for the declared scale.
- LORA-4's "The adapter and scale remain fixed until release" holds for each context
  (SCL-3), not for the residency.
- LORA-4's "The same context then serves generation and diagnostic readouts selected by
  the fixture" becomes: each context serves the generations at its scale and their
  readouts.
- LORA-4's table row "Open, at rest | Generate or re-feed | Use the same adapter and
  scale" becomes "Use the same adapter, at the generation's scale".
- LORA-4's table row "Any | Request to change adapter inside the residency | No such
  fixture operation or wire exchange exists" stays for the adapter. A request for
  another scale opens another context (SCL-3) and changes no context's attachment.
- LORA-4's "If an existing cache operation recreates its backend context, reattach
  before the first replayed token" reattaches at that context's own scale.
- LORA-4's "An attachment failure is a decode-engine failure" holds for the context the
  load opens. A later context's failure is SCL-3's typed refusal, and the session
  stands.
- `weaver-types-Spec` section 2's "`scale` is a finite number" and ADP-5's check of
  `--adapter-scale` become: a finite number at least 0, so the declared scale obeys the
  rule a per-call scale does (SCL-1), and `null` never decodes at a scale the loop may
  not name. A declared negative scale is `BadValue` naming
  `model-binding.adapter.scale`.
- ADP-0's "selects nothing per request" stays true of the adapter and stops being true
  of its scale.
- ADP-2's row "`scale` | Passed to the backend as declared (LORA-4)" becomes "Passed to
  the backend as declared for the context the load opens, and as the generation names
  for the other (SCL-3)".
- ADP-3's replay row compares the declared scale through the load's `model.context`
  event and each generation's scale with its re-feed (SCL-4).

**What this amendment does not do.** It declares no adapter set and selects no adapter
per request: the decode ask's `adapter` stays as `weaver-coordinator-loop-contract` section
2.2 states it, and ADP-7's cell stays open. It adds no batching across requests and no
second sequence in a context. It does not foreclose them either: SCL-3 states its rule
for every generation, SCL-4 reserves the record's members a batch needs, and SCL-5 names
the measurements that an amendment lifting it must cite. It changes nothing a dialer
sends at the gate. It changes no renderer and no family entry. WeaverAnalysis's
derivation of the new records is out of it, sequenced later by the planning seat.

## 1. The loop chooses the scale

**SCL-1.** The decode ask gains a fourth argument, `scale`, present either way:
`decode(tag, delta, sampling, adapter, scale)`.

- `null` decodes at the declared scale.
- A number decodes at that scale, for every generation the decode runs, its tool rounds
  included. The relay narrows it to f32.
- `0` decodes with the base model (SCL-3). `-0` is `0`.
- A number below 0 is a break. A number that is not finite once narrowed, `1e39` for
  one, is a break, as it is in the declaration (`weaver-types-Spec` section 2).
- `scale` absent is a break. The relay checks its presence by hand, as it does for
  `sampling` and `adapter`.
- A number where the load declares no adapter, `0` included, or where the native
  decoder serves the load, is the SPU's refusal (SCL-2). It reaches the loop as a halt
  with `halted` `"refused"`.
- The `loop.ask` event records the argument as the loop sent it: `null` or the number.

**`flush` and `fullness` gain `scale` the same way** (rows 4 and 3), present either
way, `null` naming the declared scale's context, a number naming the context at that
scale, with the same breaks. A number where the load declares no adapter is the SPU's
refusal for `flush`, and `fullness` answers `null` for it, as it answers before any
generation.

**The loop seam's version moves.** The relay and the board client speak
`weaver-loop/3` at d9cb3b35, and the loop contract's draft names `weaver-loop/4` for
the query ask. This amendment takes the next number after the one the code speaks when
its code act lands: `weaver-loop/5` if the query ask's code has landed, `weaver-loop/4`
with it otherwise. The earlier version's `hello` is refused, as any other version is. A
wire file written for the earlier version sends `decode`, `flush` and `fullness` without
`scale` and breaks, so it adds `"scale": null` to each of the three and declares the new
version. It then runs as it did before. The board client (`loop-runner/weaver_board.py`)
sends `scale` from `decode()`, `turn()`, `flush()` and `fullness()`, `None` by default.

**The gate does not choose it.** `TurnRequest` stays `text` and `role` under
`deny_unknown_fields`, and the coordinator loop refuses any `role`
(`weaver-coordinator-Spec` section 6.1). A turn line that names a scale refuses as any
unknown member does. Only the loop sends a decode ask, and the loop is a wire file the
operator lays. What the loop reads to choose a scale is its own: the loop contract says
nothing of it, since context management is the loop's.

## 2. The wire between the coordinator loop and the SPU

**SCL-2.** `TokenDirective::AppendAndGenerate`, `ReFeed`, `MeasureDelta`, `Flush` and
`Elide` gain `scale`, present always: `null` or a finite f32 at least 0.

- `null` means the declared scale where an adapter is resident, and base-only where
  none is, on every directive. The coordinator loop carries the model binding unread, so
  the SPU resolves `null`.
- On `AppendAndGenerate`, `scale` is the decode ask's argument unchanged.
- On `ReFeed`, `scale` is the number the generation's record names (SCL-4), or `null`
  where the record's `adapter` is `null`, a base-only load's generation. Once the
  replay rows land with the election (SCL-4's interim), a `model.request` with no
  `adapter` member predates this amendment, and the replay refuses it by name before
  any re-feed, as ADP-3 refuses a measurement without the member. Until then the
  replay refuses nothing for it.
- `MeasureDelta` at a scale with no context answers as that context would stand once
  made, the identity prefix resident and the session's capacity, and makes no context.
  At a scale the bound would refuse, it refuses `ScaleCacheBound`, as the generation
  would.
- `Flush` or `Elide` at a scale with no context refuses `NoScaleContext` and cuts
  nothing.
- `TokenAsk` echoes `scale` on each directive that carries it.

**Two directives the replay alone sends.** `OpenScale` carries a `scale` other than the
declared one and opens that scale's context as a generation would (SCL-3), answering its
opening. `CloseScale` carries one and closes that scale's context, answering the scale
closed. The replay sends `OpenScale` where the record holds a `model.context` event of
a scale other than the declared one, and `CloseScale` where it holds a cut refused
`ScaleCacheFailed`, which closed a context (SCL-3). A cut the record shows refused `ScaleCacheFailed` is not sent again:
`CloseScale` stands in its place. So the replay opens and closes contexts at the points
the run did, whatever its own engine would do there, and the bound counts as the run's
did. A cut the record shows answered that the replay's own engine refuses
`ScaleCacheFailed` disagrees with the record, and closes the pass abandoned at
identity, as counts that disagree do. In the replay, a `ReFeed` at a scale with no context
refuses `NoScaleContext`, since only `OpenScale` opens one there. `OpenScale` at a scale
that has a context, and either directive at the declared scale, refuses out of order.
`CloseScale` at a scale with no context refuses `NoScaleContext`. Neither is the
residency's `LifecycleDirective::Release`, which ends the residency.

**The refusals, typed, before any append:**

- a number with no adapter resident, `0` included: a new refusal,
  `ScaleWithoutAdapter`.
- a number below 0, or one that is not finite on the SPU's read: `SamplingOutOfRange`,
  whose `SamplingMember` gains a `Scale` arm (`weaver-types-Spec` section 4.4), so the
  record names the value refused. JSON spells no infinity and no NaN, and `serde_json`
  writes a non-finite f32 as `null`, which here means the declared scale. So every
  writer, the relay, the coordinator loop and the replay, refuses a non-finite scale
  before it serializes one, and never sends it as `null`. The SPU's refusal meets only a
  number that narrows to infinity on its read, as `1e39` does.
- a scale that needs a context beyond the bound (SCL-3): a new refusal,
  `ScaleCacheBound`.
- a context the engine cannot make (SCL-3): a new refusal, `ScaleCacheFailed`, naming
  the stage.
- a `Flush` or `Elide`, a `ReFeed` in the replay, or a `CloseScale`, at a scale with no
  context: a new refusal, `NoScaleContext`.

The four new refusals, `ScaleWithoutAdapter`, `ScaleCacheBound`, `ScaleCacheFailed` and
`NoScaleContext`, join SPU Spec section 9 and the decode contract's section 5.
`OpenScale` and `CloseScale` out of order answer the existing out-of-order refusal.

**Every answer names the scale it ran at.** The SPU answers the resolved number, or
`null` for a base-only load, on each generation's answer and on `Flushed`, `Elided` and
`DeltaMeasured`. A refusal carries a scale only where its case is the scale's own,
`ScaleCacheBound`, `ScaleCacheFailed` and `NoScaleContext`, and the record names any
refused ask's scale from the ask the coordinator loop sent. The coordinator loop authors
the `flush` and `elision` events from the answer's number, not from the loop's argument.
It learns the declared scale from the Open answer's `adapter` member, which it already
validates, and resolves a loop's `null` to that number wherever it keys by scale
(SCL-3).

**Scales compare as f32 values.** Two numbers that narrow to the same f32 name the same
scale. `0.0` and `-0.0` compare equal and name one context, and every record writes the
scale `0` as `0`, never `-0`. This is ADP-3's comparison.

## 3. One context per scale

**SCL-3.** **The invariant.** Every generation is computed at one scale, the one it
names, and this holds however the engine schedules the generation. Each token it
decodes, appends, re-feeds, reads or measures is computed with the adapter attached at
that scale, or with none at 0. Each attends only to its own sequence's resident tokens,
and their keys and values were computed at that same scale. So a KV cache holds tokens
computed at one scale, and no cache is extended, re-fed, read or measured at another.

**Why it needs a mechanism.** The pinned llama.cpp attaches an adapter per context, not
per sequence, and its set call does not touch the KV cache (SCL-7). So a scale set again
on a live context would decode the next tokens at the new scale over keys and values
computed at the old one, and no error would say so. A forward pass computes every token
it holds at its context's one attachment, so a pass that held two scales' tokens would
compute one of them at the wrong scale.

**How it is met today.** Two rules meet it together:

- One context per scale, the mechanism below. A context's attachment is set once, so
  its cache holds one scale.
- One request per forward pass, on sequence 0 of one context (SCL-5). So a pass holds
  one generation's tokens, at its context's scale.

A later amendment may replace either rule and keeps the invariant. A batch that lifts
SCL-5 holds generations of one scale only, on one context, each on its own sequence,
since the engine offers no per-sequence attachment at either pin (SCL-7).

**The mechanism.** The GGUF engine holds one context for each scale the session uses.
Each context is made, attached once at its scale before its first token, and never set
again. LORA-4's attachment rule and its "fixed until release" then hold for each
context. All the session's contexts share the resident model and the resident adapter,
whose weights load once (LORA-3).

- **The load's context.** Open makes the first context, at the declared scale, and
  decodes the identity prefix into it, as today. It is one side of a translation.
- **Another scale.** A generation at a scale with no context makes one, attaches the
  adapter at that scale, decodes the identity prefix alone into it, and then appends
  the generation's delta. The identity prefix is never decoded at another scale and
  copied in. A base-only prefix followed by adapted generation does not satisfy the
  rule (LORA-4).
- **Scale 0 is the base model.** A context at scale 0 attaches no adapter, so a loaded
  adapter need not be used. Every record of that context and its generations carries
  the adapter's identity with `scale` `0`, which this rule reads as nothing attached.
  llama.cpp also drops an adapter at scale 0 or -0 at both pins (SCL-7), and the SPU
  does not rely on that: it makes no attach call at 0. The loop contract reserves the
  adapter name `"base"` for the base model, refused until ADP-7. When ADP-7 lands,
  `"base"` decodes as scale 0 does, in the same context, with the same record
  spelling, so the base model is one context and one spelling however it is asked
  for.
- **A generation at a scale with a context** appends at that context's resident end.
  Each context has its own resident tokens, so each side of an STE translation keeps
  its own history, as the operator asked.
- **The bound** is two contexts per session, fixed in code: the load's and one more. A
  third distinct scale refuses `ScaleCacheBound`. No context is dropped to make room.
  Two undeclared scales at once need a declaration whose scale is one of them.
- **Room.** On an adapted load, admission charges two contexts: two KV caches and their
  compute and output buffers (LORA-2, PAIR-4), so a load that cannot hold both refuses
  at load. Where admission charges by the file's fraction, with no layout or with a
  recurrent or hybrid layout, it charges no KV cache for either context and adds the
  second context's headroom alone. PAIR-4 owes the recurrent and hybrid charges, and
  they are not built yet.
- **Readouts per context.** Each context is made with the session's residual-readout
  and probability-field elections (SPU Spec sections 7 and 7.5), its eval callback
  installed as on the first, and its own tap state, so a generation at any scale
  carries the readouts its election names and its graph is computed as the first
  context's is.
- **Placement, as the code does it.** At d9cb3b35 the serving SPU judges no cache
  placement. `judge_division` runs only in tests and the LoRA fixture, and ADP-2's
  capture window closes right after the first `new_context` (`gguf.rs`), with nothing
  in serving reading its records. The Open measurement has no placement member. This
  amendment keeps that: a new context's placement is not judged. The window reopens
  for each new context's making, and its records are written into that context's
  `model.context` event (SCL-4), recorded and never compared.

**Each context's opening is recorded when it opens.** The SPU reports each new
context's opening on the first answer after it stands, whatever the generation that
made it does next. The coordinator loop writes it as a `model.context` event (SCL-4)
before that answer's own events, a generation's or a refusal's, so the coordinator loop
learns of the context either way, and keys its fullness pair and its flushes by it.

**What fails, and how.**

- Making a context: `new_context` failing is `ScaleCacheFailed` at stage `create`.
- Attaching: `llama_set_adapters_lora` returns 0 at both pins (SCL-7), so attaching
  cannot fail. The wrapper's error arm maps to `ScaleCacheFailed` at stage `attach`, so a
  later pin that can fail is typed.
- The identity prefix's decode into a new context failing is `ScaleCacheFailed` at
  stage `prefix`.
- On any of these the half-made context is closed. The other contexts, their resident
  tokens and the session stay as they were, and the session does not close.
- A failure on the load's context, at Open or later, and a failure of a generation's
  own decode after its context stood, are decode-engine failures, as today.

**Re-fills.** A flush on a family whose state cannot roll back, and every elision on
every family, clear the context and re-fill the kept tokens on the same context
(`flush` and `elide` in `decoder/session.rs`, through `reestablish` and `decode_at`).
The attachment and its scale stay, and no context is made again. Today a re-fill that
fails closes the session.

- On the load's context, that stays.
- On another context, the cut refuses `ScaleCacheFailed` at stage `refill`, naming the
  scale, and closes that context. Its history is gone, while the load's context and the
  session stand. The coordinator loop drops that scale's fullness pair, and records the
  refusal with its scale, so the record holds the close. The loop's next `flush` or
  `fullness` there meets no context (`NoScaleContext`, `null`), and its next generation
  there makes a new context with its own `model.context`.
- Where a later cache operation recreates a context, as LORA-4 allows, the new context
  is attached at the scale the old one had, and the old one is closed first, so the
  bound is never exceeded. A recreation is the same scale's context carried on, not a
  new one: it writes no `model.context`, and the replay drives the cut that caused it
  as it drives any cut. No operation at either pin recreates a context.

**Cuts and fullness, by scale.** Flush, elision, measurement and fullness act on one
context.

- The loop's `flush` and `fullness` name it by `scale` (SCL-1). `Flush`, `Elide` and
  `MeasureDelta` on the wire carry it the same way.
- The loop contract has no elision ask, so the coordinator loop's own elision call (its
  `elide` port, `weaver-coordinator-Spec` section 6) takes the scale beside its span,
  `None` naming the load's context.
- The cut before a turn is the loop's (`weaver-coordinator-loop-contract` section 2.2: the
  coordinator loop performs no cut of its own). A loop that wants a turn to start clean
  sends `flush` with `keep` 0 once for each scale it used.
- The coordinator loop's one flush of its own, before the wind-down
  (`flush_if_independent` in `engine.rs`, whose one caller is `wind_down`), sends
  `Flush` with `keep` 0 to each context the session holds, the load's first. A
  `ScaleCacheFailed` on another context drops that context's pair and does not stop the
  wind-down. A refusal on the load's context stops it, as any refused flush does today.
- The wind-down's own generation runs at the declared scale (`decode_inner` with no
  scale, `engine.rs`).
- A generation's `resident` and `capacity` are its context's. The coordinator loop keeps
  the fullness pair per context, each as that context's last answer carried it, and
  `None` for a context before its first generation (`weaver-coordinator-Spec` section
  6's context ports). The pairs are keyed by the resolved scale, so a loop's `null` and
  the declared number written out name one pair, as they name one context.

**Release** of the residency closes every context before the adapter and the model
(LORA-5).

**One generation in flight per residency** stays (decode contract section 3). Two
contexts do not let two generations run at once.

**A save point holds none of this.** KV caches are not state, and a restore is a
reload, so no context survives one, and a save point records nothing of this
amendment.

**The alternative considered.** One context, cleared and re-filled from the prefix at
each change of scale. It also keeps a cache from use at another scale, but it keeps one
history, not one per side, and it pays a full re-fill on every change. The operator
asked for a separate cache for each side.

## 4. The record

**SCL-4.** The record says what ran: which contexts stood, at what scale, and which
scale each generation and each cut used.

**`model.context`, a new kind** in `weaver-trace-Spec` section 3. One event for each
context the session makes, the load's included, carrying:

- `scale`, the scale the context was attached at, written as the f32 itself, `0` for
  the base model, `null` for a base-only load.
- `adapter`, the adapter identity, `artifact` and `sha256`, or `null` for a base-only
  load.
- For a context other than the load's only: `prefix`, the identity prefix's token
  identifiers, and `placement`, the capture window's records for the context (SCL-3).

For a context a generation makes, the coordinator loop writes it before that
generation's events or its refusal's (SCL-3). The load's context opens before any
recorder stands, so the coordinator loop keeps the Open answer it validated and writes
that context's `model.context` once the open stands, after the run's opening event:
after `load` and admin's acts, `load` staying the run's first event and starting its
clock and the acts following it directly (`weaver-coordinator-Spec` section 6.1). A
diagnostic run writes no `model.context` yet, for any context, since the diagnostic
record's vocabulary holds none until `weaver-diagnostic-Spec` section 3.2 names it,
which is owed. The load's event carries the scale and the adapter's identity alone, not
the prefix or the placement. So it records the declared scale without carrying the Open
measurement's evidence into the record, which stays the tuple survey's Flag C, the
operator's ruling (ADP-5).

**`model.request`** carries `adapter` in its splice: `null` for a base-only load, or
`artifact`, `sha256` and `scale`, where `scale` is the scale that generation ran at.
At d9cb3b35 the request's splice carries no adapter (`serve_decode` in the SPU's
`main.rs`). `weaver-spu-Spec` section 6 places the adapter in the generation's
measurement, not the request. `weaver-trace-Spec` section 3 and
`weaver-coordinator-loop-contract` section 2.2 cite section 6 for the request, which was
wrong, and this pull request corrects both citations. The request's member is this
clause's.

**`model.measurement`** keeps its `adapter` member, and its `scale` is the generation's,
not the load's. The Open answer's `adapter` member keeps the declared scale.

**The `flush` and `elision` events** carry `scale`, the number of the context they cut,
from the SPU's answer (SCL-2). A cut refused `ScaleCacheFailed` records the refusal with
its scale. A `flush` or `elision` event without `scale` predates this amendment, and the
replay refuses it by name.

**Two members are reserved for batching, `sequence` and `batch`**, in
`model.request`'s splice. Neither is rendered today: the request's members are
`adapter`, `rendered`, `template`, `sampling` and `stop` (`render_request`'s two
callers in the SPU's `main.rs`). No other member takes either name.

- `sequence` names the sequence the generation decoded on, in its context.
- `batch` names the generation's batch membership: the other generations whose tokens
  shared its forward passes, and how those passes were formed.
- Their absence means what SCL-5 holds: sequence 0, alone in every forward pass. A
  record without them records an unbatched generation, and a later reader reads it so.
- The act that lifts SCL-5 settles their shapes. WeaverTrain's measurement shows what
  `batch` must carry for a replay as its batch: at the same number of streams, prefills
  made alone and prefills packed together gave different rows (SCL-5, M3A and M3B), so
  the membership alone does not fix the bits, and the form of the passes is part of it.

**What a replay compares.**

- Before the walk, the record's load `model.context`, its adapter `sha256` and its
  `scale`, against the loaded binding's.
- At each `model.context` of another scale, the replay sends `OpenScale` and compares
  the opening answered with the record's: `scale`, the adapter `sha256` and `prefix`.
  `placement` is never compared, since a replay on another device set places
  otherwise, and `artifact` is never compared, as ADP-3 has it.
- At each generation, the scale its re-feed ran at against the scale its record names,
  as f32. A mismatch is `IdentityBroken`.
- A generation's scale is never compared with the binding's, and a generation at a
  scale other than the declared one is not a mismatch.
- ADP-3's replay row and `weaver-diagnostic`'s `ReplayIdentity` change with this clause.

**The interim.** The replay reads a recall, and a recall carries none of these members
until the analysis-state election carries them, which is sequenced later. So the replay
rows of this clause land with the election. Until then the replay sends `ReFeed` and its
cuts with `scale` `null`, the declared scale, sends neither `OpenScale` nor
`CloseScale`, and judges no scale. It does not refuse an adapted record.

- Where a recorded session used a second scale, the replay puts that scale's
  generations and cuts on the load's context.
- A cut whose counts then differ from the record's closes the pass abandoned at
  identity (`IdentityRefused`, through `refuse_identity` in `replay.rs`).
- A re-feed there may break identity, or may pass.
- So every interim outcome on an adapted record, `Certified` included, is unjudged on
  scale. That is stated here so that no interim outcome is read as a judgment of the
  scale.

`loop.ask` records what the loop asked. `model.context`, `model.request`,
`model.measurement` and the cuts record what ran.

## 5. One request per forward pass

**SCL-5.** Every forward pass carries the tokens of one request, on sequence 0 of one
context. No batch holds two requests, two contexts or two scales.

- **The single device.** `decode_at` builds a batch for one sequence today. This states
  it as a rule.
- **The GGUF device pair.** PAIR-3 splits one context's layers across the pair. The
  pair runs the same `decode_at`, so the same rule holds.
- **The native pair** carries no adapter and runs a batch of one. The rule holds, and a
  scale refuses there (SCL-2).
- The context's sequence count, the engine's `n_seq_max`, is 1, the engine's default at
  both pins. The engine sets it explicitly, so that a later default does not change it.
  SPU Spec section 3.1.1 states it is set and not recorded, and the amendment that
  lifts SCL-5 adds it to the engine block's `set`.

Its tests are guards (SCL-6). Nothing at either pin batches today, so they hold the
rule against a later change rather than catch a present one.

**What lifts it.** SCL-5 is the operator's rule for now, not a measured limit, and
nothing here lifts it. A later amendment may lift it, on the operator's ruling, when
these two measurements show the two results below at the engine pin that will serve:

1. **WeaverTrain's S1**, measured on 2026-12-15 on one RTX A6000 at llama.cpp
   `e21cdc11`, the current pin (WeaverTrain #59,
   [`docs/batch-replay-report.md`](https://github.com/toddwbucy/WeaverTrain/blob/f1b2bffbe8d54334ca3c6956a2171f2893bd8ac0/docs/batch-replay-report.md)).
   It used Granite 4.2 30B Q8_0, an f16 cache, flash attention and greedy decoding, with
   no adapter and with one adapter at scale 1.
2. **The same plans repeated at llama.cpp v1.1.1**, from a build against #798's tree,
   once #798 merges. This is owed.

The two results:

- **Run to run is bitwise.** The same prompt in the same shape gives the same f32
  logits, in one process and across processes. S1: 19 of 19 repeats equal in each of
  M1A, M1B and M1-STE.
- **A batch repeats as a batch.** Every repeat of a co-batched step is identical to the
  others. S1: every step of M3 and M4, 2 to 16 streams, with and without the adapter.

S1 measured three more facts. A lifting amendment accounts for each, and none is a
condition:

- **A batched stream is not the stream alone.** From two streams, co-batched rows are
  not bitwise equal to the same stream decoded alone, with or without the adapter (M3,
  M4). The micro-batch shape alone moves the rows: micro-batches of 1, 8, 64 and 256
  tokens each differ from 512 from the first row (M2). So the replay claim below is a
  batch's, not a stream's.
- **A unified cache lets a held sequence move the rows.** With 1,000 tokens held in
  another sequence, 72 of 1,842 rows stayed equal in a unified cache and 1,842 of 1,842
  in a split one (M2). `set.kv_unified` is `false` (SPU Spec section 3.1.1).
- **The gain.** Same-scale co-batching decodes 1.94 times as fast at two streams and
  3.71 times at four, 1.92 and 3.61 with the adapter (M3A, M4A).

**The replay claim for a batched generation: proposed, not adopted.** It is the
operator's to adopt. While this marking stands it binds nothing, and no code or test
answers to it. An adoption removes the marking in the same edit that states the claim
as a rule.

> A batched generation replays as its batch on the same device class, build and
> precision.

- **As its batch:** the same generations, on the same sequences, in forward passes
  formed as the record's `batch` names them (SCL-4), reproduce each generation's tokens
  and readouts bitwise.
- **The same build and precision:** the engine block's `build.libraries` digests, the
  model's `read_back.file_type` and the cache's `set.type_k` and `set.type_v`, with the
  block's other `set` values equal, since the micro-batch shape alone moves the rows.
- **The same device class:** S1 measured one card. That a second card of the same class
  reproduces the first card's batch is not measured.
- A batched generation is not claimed to replay alone. An unbatched generation's replay
  is unchanged.

## 6. The tests that prove each point

**SCL-6.** Each point has a test that fails when the point is removed. Each test is
perturbation-verified before the code act claims it. The SCL-5 rows are guards and say
which change they would catch.

| Point | Test | Where | It fails when |
| --- | --- | --- | --- |
| SCL-1 | A decode ask with `scale` 0.5 reaches `AppendAndGenerate` with 0.5, and `null` reaches it as `null`, through the fake SPU | `weaver-coordinator` engine tests | the relay drops or rewrites the scale |
| SCL-1 | `scale` absent, the string `"0.5"`, `-0.5` and `1e39` are each a break, and `loop.ask` records the argument | `weaver-coordinator` loop relay tests | the presence check, the sign check or the narrowing is removed |
| SCL-1 | A declaration whose adapter `scale` is `-0.5` refuses `BadValue` naming `model-binding.adapter.scale`, and `--adapter-scale -0.5` refuses | `weaver-types` config tests, `deploy/test_plans.py` | the declaration takes a negative scale |
| SCL-1 | A decode at 0.5 that runs two tool rounds sends 0.5 on all three generations | `weaver-coordinator` engine tests | a tool round's generation falls back to the declared scale |
| SCL-1 | A turn line naming `scale` refuses | `weaver-types` wire tests | `TurnRequest` stops denying unknown members |
| SCL-1 | The earlier version's `hello` refuses. A `decode`, `flush` or `fullness` without `scale` is a break. The board client's `decode()`, `turn()`, `flush()` and `fullness()` send it | `weaver-coordinator` loop relay tests, the board client's tests | the version or a presence check is not moved, or a helper omits it |
| SCL-2 | `scale` round-trips on every directive and answer that carries it, is required present, `TokenAsk` echoes it, and `SamplingMember::Scale` names a refused scale | `weaver-types` wire tests | the member is defaulted or dropped |
| SCL-2 | The coordinator loop refuses a non-finite scale before it writes a directive, and never writes it as `null` | `weaver-coordinator` engine tests | a NaN reaches the wire as `null` and runs at the declared scale |
| SCL-2 | A number with no adapter, 0 included, refuses `ScaleWithoutAdapter` on every directive, and a number below 0 refuses `SamplingOutOfRange` naming `Scale` | `weaver-spu` session tests | a check is removed |
| SCL-2 | `MeasureDelta` at 0.5 answers the 0.5 context's counts, before that context exists answers the prefix alone and makes no context, and past the bound refuses `ScaleCacheBound` | `weaver-spu` session tests | the measure reads the load's context, makes one, or promises room the bound refuses |
| SCL-2 | `Flush` and `Elide` at a scale with no context refuse `NoScaleContext`. `OpenScale` and `CloseScale` open and close a context, and refuse out of order at the declared scale | `weaver-spu` session tests | a check is removed |
| SCL-2 | A `flush` with the loop's `null` on a load declaring 1.0 records `scale` 1.0 from the SPU's answer, an elision at 0.5 records 0.5, and a base-only load's cuts record `null` | `weaver-coordinator` engine tests | an event is authored from the loop's argument |
| SCL-3 | Generations at the declared scale, at 0.5 and at the declared scale again make two contexts, attach each once at its scale, and the third continues the first context's resident count | `weaver-spu` gguf tests, with a recording context | a scale is set again on a live context, or a context is shared |
| SCL-3 | `null` attaches the declared scale. No test asserts the scale that reaches the attach today, so this one is new | `weaver-spu` lora tests | the declared scale is replaced |
| SCL-3 | A generation at 0 makes a context with no attach call, and one at -0 then reaches the same context | `weaver-spu` gguf tests, with a recording context | scale 0 attaches, or -0 makes a second context |
| SCL-3 | A third scale refuses `ScaleCacheBound` and makes no context | `weaver-spu` gguf tests | the bound is removed |
| SCL-3 | Admission of an adapted load charges two caches and their compute buffers, and refuses a load that holds one | `weaver-spu` placement tests | admission charges one context |
| SCL-3 | A context whose making fails at `create`, `attach` or `prefix` refuses `ScaleCacheFailed` naming the stage, and the load's context then generates on from its resident count | `weaver-spu` gguf tests, with a recording context failing at each stage | the failure is an engine fault, or it clears the session |
| SCL-3 | A generation that makes a context and is then refused for overflow carries the opening on its refusal, and the coordinator loop writes `model.context` before the refusal | `weaver-spu` session tests, `weaver-coordinator` engine tests | the opening goes unrecorded |
| SCL-3 | With the column elected, a generation at 0.5 on a new context carries the column's readouts | `weaver-spu` gguf tests, with a recording context | the second context is made without the callback |
| SCL-3 | A new context's capture-window records are written into its `model.context`, and nothing judges them | `weaver-spu` render tests | the window stays closed after the first context |
| SCL-3 | A re-fill of the 0.5 context keeps its attachment at 0.5, and one that fails refuses `ScaleCacheFailed` at `refill`, closes that context, leaves the load's context and the session standing, and the coordinator loop drops its pair | `weaver-spu` session tests, `weaver-coordinator` engine tests, with a recording context | the context is re-attached at the declared scale, the failure closes the session, or the pair outlives its context |
| SCL-3 | The wind-down's flush cuts the 0.5 context as well as the load's, a `ScaleCacheFailed` on the 0.5 context lets the wind-down run, and the wind-down generates at the declared scale | `weaver-coordinator` engine tests | the coordinator loop flushes the load's context alone, or a second context's refusal stops the wind-down |
| SCL-3 | The coordinator loop answers `fullness` per scale, `None` before a context's first generation, and decodes at `null` and at the declared number written out share one pair | `weaver-coordinator` engine tests | one pair stands for every context, or the pairs key the loop's argument |
| SCL-3 | Release with two contexts closes both before the adapter and the model | `weaver-spu` lora tests, with a recording context | a second context outlives the adapter |
| SCL-3 | On the Granite binding, greedy output at 0.5 after a generation at the declared scale is bitwise the output of a fresh session at 0.5, per-token entropy and surprisal f32 bits included | `weaver-spu` `#[ignore]` device test | the KV of one scale reaches the other |
| SCL-4 | Every context of a serving run writes one `model.context`: the load's after `load` and admin's acts, with its scale and adapter alone, and every other with its prefix and placement too. A recreation writes none, and a diagnostic run writes none until the diagnostic record names the kind | `weaver-coordinator` engine tests | a context goes unrecorded, the load's precedes the run's opening event or carries the Open's evidence, or a recreation writes one |
| SCL-4 | `model.request` and `model.measurement` carry the generation's scale, and scale 0 is written `0` | `weaver-spu` render tests, `weaver-coordinator` engine tests | the request omits it, the measurement keeps the load's, or `-0` is written |
| SCL-4 | A record declaring 1.0 replays under a binding declaring 1.0, refuses under one declaring 0.5 at the check before the walk, breaks identity where a re-feed runs at another scale, re-feeds a base-only record with `null`, and refuses a request without `adapter` by name | `weaver-coordinator` replay tests | the load's scale goes uncompared, a generation's scale is compared with the binding's, or the member check is removed |
| SCL-4 | A recorded `model.context` at 0.5 replays as `OpenScale` and compares scale, sha256 and prefix but not placement. A recorded refill failure at 0.5 replays as `CloseScale` in place of the cut, and a later context at 0.25 then opens within the bound. A cut the record shows answered that the replay's engine refuses closes the pass at identity | `weaver-coordinator` replay tests, `weaver-spu` session tests | the replay compares placement, re-sends the failed cut, or keeps a closed context and refuses `ScaleCacheBound` |
| SCL-4 | A recorded flush of the 0.5 context replays on the 0.5 context, and a `flush` event without `scale` refuses by name | `weaver-coordinator` replay tests | the replay's flush names no scale |
| SCL-4 | The interim replay of a record with a second scale sends `scale` `null` on every re-feed and cut, sends no `OpenScale` or `CloseScale`, and refuses nothing for the adapter | `weaver-coordinator` replay tests | the interim refuses adapted records, or sends a scale the recall cannot hold |
| SCL-4 | A re-feed at the recorded scale reproduces the generation bitwise | `weaver-spu` `#[ignore]` device test | `ReFeed` sends the declared scale |
| SCL-5 | Guard: every batch `decode_at` builds carries sequence 0 alone, and the context's sequence count is set to 1 explicitly | `weaver-spu` gguf tests | a second sequence or request enters a batch, or the explicit setting is removed |
| SCL-5 | Guard: the two-card run of the same binding passes the SCL-3 device test | `weaver-spu` `#[ignore]` device test, two cards | the pair path's results diverge from one card's |

## 7. The engine pin

**SCL-7.** Read at the pin and at #798's head, both C bodies included:

- At the pin (`bebe55d`, llama.cpp `e21cdc11`), `lora_adapter_set` passes one adapter
  and one scale to `llama_set_adapters_lora` and replaces the whole set. The C side
  (`llama-context.cpp` `set_adapters_lora`) returns early when the set and scales are
  unchanged, drops an adapter whose scale compares equal to 0, which -0 does, sets
  `sched_need_reserve`, and does not touch the KV cache. `llama_set_adapters_lora`
  returns 0 always. The scale is read when the graph is built.
- At #798's head (`47e8a69b`, the fork at `4389729`, llama.cpp v1.1.1 `1579b025`),
  the fork's `lora_adapter_set` takes the context as `&mut self`, and still passes one
  adapter and one scale and replaces the whole set. The C body (`llama-context.cpp`
  lines 1763 to 1779 and 4885 to 4897) matches the pin's: the same early return, the
  same drop at 0 and -0, no touch of the KV cache, and 0 returned always. v1.1.1's
  `llama.h` adds no per-sequence adapter call.
- #798 measures an adapter switch at 3.8 to 7.0 ms against 18.7 to 26.8 ms at the pin.
  SCL-3 sets each context's scale once, so the switch cost does not enter it.
- So this amendment needs no wrapper change at either pin. #798 also moves the seed's
  draw and the greedy outputs, so the device tests' pinned outputs are taken at the pin
  that lands first.

## 8. The cells the first draft left open, settled

**SCL-8.** The planning seat settled each on 2026-12-15:

| Cell | Ruling | Written in |
| --- | --- | --- |
| The bound | Two contexts per session, fixed in code, none dropped | SCL-3 |
| Room | Admission charges both caches and their compute and output buffers on an adapted load. A second context costs those buffers as well as a KV cache | SCL-3 |
| The declared scale | Opens at load and is one side. Two undeclared scales at once need a different declaration | SCL-3 |
| Zero and negative scales | 0, either sign, is allowed and means the base model, a context with no adapter attached: loaded does not mean used. A negative scale is refused, per call and, by this amendment's reading, in the declaration | SCL-0, SCL-1, SCL-2, SCL-3 |
| Cuts and fullness | By scale | SCL-1, SCL-3 |
| A new context | Holds the identity prefix alone | SCL-3 |
| The loop's choice and the turn's text | The loop contract says nothing of it. Context management is the loop's | SCL-1 |
| A save point | Records nothing of this, as a fact | SCL-3 |
| The interim replay | Does not refuse adapted records. Every interim outcome on an adapted record, `Certified` included, is unjudged on scale | SCL-4 |
| WeaverAnalysis | Out of this amendment, sequenced later | SCL-0 |
