# weaver-spu Spec: adapter scale per model call amendment

**Status:** DRAFT, for review. It authorizes no code until it merges.

**Version:** 0.1
**Date filed:** 2026-12-15
**Document ID:** `weaver-spu-adapter-scale-Spec-amendment`
**Parent:** `weaver-spu-PRD`
**Editorial:** Per the Working Rules.

## 0. Authority and scope

**SCL-0.** The operator approved this on 2026-12-15: "having it set per request,
yeah, we're going to need that. In fact, if we don't have that, the engine is not
ready to test." And: "let's try keeping a separate cache for each side of the STE
translation." And: "we should be doing single batch runs right now."

This amendment lets the loop choose the adapter's scale for each model call. The
declared scale stays the default. A cache computed at one scale is never used at
another. Every generation's record carries the scale it ran at. Each forward pass
carries one request.

It amends the clauses and sections mapped below. The grounds are SPU PRD sections 4.1,
7 and 14, the LoRA loading amendment LORA-1 to LORA-5 and the adapter binding
amendment ADP-0 to ADP-3.

| Clause | Destination | Change |
| --- | --- | --- |
| SCL-1 | `weaver-harness-loop-contract` 2.2 (rows 3, 4 and 7) and its version, `weaver-types-Spec` 4.4 | The `scale` of the loop's `decode`, `flush` and `fullness` asks |
| SCL-2 | `weaver-harness-spu-decode-contract` 2 and 5, `weaver-types-Spec` 4.4, SPU Spec 8 and 9 | The scale on the harness's generation and re-feed exchanges |
| SCL-3 | SPU Spec 3, 4.2 to 4.5, 7 and 7.5, LORA-3, LORA-4, ADP-2's capture window, PAIR-3, PAIR-4, `weaver-harness-Spec` 6 (the context ports) | One cache per scale |
| SCL-4 | SPU Spec 6, `weaver-trace-Spec` 3 (`model.request`, `model.measurement`, `flush`, `elision`), ADP-3 and its consumer table (the harness replay, `weaver-diagnostic`'s `ReplayIdentity`, the `weaver-analysis-state` contract) | The scale each generation ran at, in its record, and what a replay compares |
| SCL-5 | SPU Spec 4.1, the device pair amendment PAIR-3 | One request per forward pass |
| SCL-6 | SPU Spec 10, LORA-7 | The tests |
| SCL-7 | SPU Spec 3.1 | What #798's engine pin changes |
| SCL-8 | SPU Spec 12 | Open cells |

The baseline is main at `d9cb3b354d22b0b887265a4918a374d138604daa`. The engine pin is
`toddwbucy/llama-cpp-rs` at `bebe55d`, with llama.cpp `e21cdc11` vendored. Draft #798
moves it to v1.1.1 (SCL-7).

**Clauses this amendment replaces.** LORA-1's "no default" stands for the declared
scale. LORA-3's "It retains the scale with that identity" stands for the declared
scale. LORA-4's "The adapter and scale remain fixed until release" holds for each
context (SCL-3), not for the residency. LORA-4's table row "Open, at rest | Generate or
re-feed | Use the same adapter and scale" becomes "Use the same adapter, at the
generation's scale". LORA-4's "If an existing cache operation recreates its backend context, reattach before
the first replayed token" reattaches at that context's own scale, never the declared
one. LORA-4's "An attachment failure is a decode-engine failure" holds for the context
Open creates. A later context's failure is SCL-3's typed refusal, and the session stands.
ADP-3's replay row compares the declared scale through the Open measurement alone, and
each generation's scale with its re-feed (SCL-4). ADP-0's "selects nothing per request" stays true of the adapter and
stops being true of its scale. ADP-2's row "`scale` | Passed to the backend as declared
(LORA-4)" becomes "Passed to the backend as declared for the session's first cache, and
as the generation names for every other (SCL-3)".

**What this amendment does not do.** It declares no adapter set and selects no adapter
per request: the decode ask's `adapter` stays as `weaver-harness-loop-contract` section
2.2 states it, and ADP-7's cell stays open. It adds no batching across requests and no
second sequence in a context. It changes nothing a dialer sends at the gate. It changes
no renderer and no family entry.

## 1. The loop chooses the scale

**SCL-1.** The decode ask gains a fourth argument, `scale`, present either way:
`decode(tag, delta, sampling, adapter, scale)`.

- `null` decodes at the declared scale.
- A number decodes at that scale, for every generation the decode runs, its tool rounds
  included. The relay narrows it to f32. A number that is not finite once narrowed is a
  break, as `nan`, `inf` and `1e39` are in the declaration (`weaver-types-Spec` section
  2).
- `scale` absent is a break. The relay checks its presence by hand, as it does for
  `sampling` and `adapter`.
- A number where the load declares no adapter, or the native decoder serves the load,
  is the SPU's refusal (SCL-2). It reaches the loop as a halt with `halted`
  `"refused"`.
- The `loop.ask` event records the argument as the loop sent it: `null` or the number.

**`flush` and `fullness` gain `scale` the same way** (rows 4 and 3), present either way,
`null` naming the declared scale's context, a number naming the context at that scale.
`scale` absent is a break, and a number that is not finite is a break. A number where
the load declares no adapter is the SPU's refusal for `flush`, and `fullness` answers
`null` for it, as it answers before any generation.

**The loop seam's version moves.** The relay and the board client speak
`weaver-loop/3` at d9cb3b35, and the loop contract's draft names `weaver-loop/4` for
the query ask. This amendment takes the next number after the one the code speaks when
its code act lands: `weaver-loop/5` if the query ask's code has landed, `weaver-loop/4`
with it otherwise. The earlier version's `hello` is refused, as any other version is. A
wire file written for the earlier version sends `decode`, `flush` and `fullness` without
`scale` and breaks, so it adds `"scale": null` to each of the three and declares the new
version. It then runs as it did before. The board client (`loop-runner/weaver_board.py`)
sends `scale` with each of the three, `None` by default.

**The gate does not choose it.** `TurnRequest` stays `text` and `role` under
`deny_unknown_fields`, and the harness refuses any `role` (`weaver-harness-Spec`
section 6.1). A turn line that names a scale refuses as any unknown member does. Only
the loop sends a decode ask, and the loop is a wire file the operator lays.

## 2. The wire between the harness and the SPU

**SCL-2.** `TokenDirective::AppendAndGenerate` and `TokenDirective::ReFeed` gain
`scale`, present always: `null` or a finite f32.

- On `AppendAndGenerate`, `scale` is the decode ask's argument unchanged. `null` means
  the declared scale. The harness carries the model binding unread, so the SPU resolves
  `null`, and the harness does not.
- On `ReFeed`, `scale` is the number the generation's record names (SCL-4), so a
  re-feed runs at the scale the generation ran at under any declaration. Where the
  record's `adapter` is `null`, a base-only load's generation, `scale` is `null`.
  `null` means on `ReFeed` what it means on `AppendAndGenerate`: the declared scale
  where an adapter is resident, base-only where none is. A base-only load has none, so
  its `null` re-feeds base-only, and the rule does not change when the replay learns to
  read the scale (SCL-4). A base-only generation on an adapted load waits on ADP-7's
  `"base"`, which records it by its own spelling. A `model.request` with no `adapter` member predates this
  amendment, and the replay refuses it by name before any re-feed, as ADP-3 refuses a
  measurement without the member.
- The SPU refuses, typed, before any append:
  - a number with no adapter resident: a new refusal, `ScaleWithoutAdapter`, in SPU Spec
    section 9 and the decode contract's section 5.
  - a number that is not finite, under the existing out-of-range refusal. JSON spells
    no infinity and no NaN, and `serde_json` writes a non-finite f32 as `null`, which
    here means the declared scale. So every writer, the relay, the harness and the
    replay, refuses a non-finite scale before it serializes one, and never sends it as
    `null`. The SPU's refusal meets only a number that narrows to infinity on its read,
    as `1e39` does.
  - a scale that needs a cache beyond the session's bound (SCL-3): a new refusal,
    `ScaleCacheBound`.
  - a context the engine cannot create, attach or fill with the identity prefix
    (SCL-3): a new refusal, `ScaleCacheFailed`, naming the stage that failed.
- `TokenAsk` echoes `scale` beside `sampling` and `max_tokens` in a refusal's record.
- `MeasureDelta`, `Flush` and `Elide` gain `scale` too, present always, `null` naming
  the declared scale's context (SCL-3). `TokenAsk` echoes it on each.
  - A number with no adapter resident refuses `ScaleWithoutAdapter`, as on the two
    generating directives.
  - `MeasureDelta` at a scale with no context answers as that context would stand once
    made: the identity prefix resident, the session's capacity. It makes no context. At
    a scale the bound would refuse, it refuses `ScaleCacheBound`, as the generation
    would.
  - `Flush` or `Elide` at a scale with no context refuses, typed, `NoScaleContext`, and
    cuts nothing.

**A new directive, `Release`,** carries a `scale` other than the declared one and
releases that scale's context, answering the scale released. Only the replay sends it,
where the record holds a cut refused `ScaleCacheFailed`, which released a context
(SCL-3). The replay so drives the recorded release at the point the run met it, whether
or not its own re-fill would fail, and the bound counts as the run's did. `Release` at a
scale with no context refuses `NoScaleContext`, and at the declared scale it refuses
out of order.

**Every answer names the scale it ran at.** The SPU resolves `null` and answers the
resolved number, or `null` for a base-only load, on each generation's answer and on
`Flushed`, `Elided` and `DeltaMeasured`. The harness authors the `flush` and `elision`
events from the answer's number, not from the loop's argument, since it carries the
binding unread. It learns the declared scale from the Open measurement's `adapter`
member, which it already validates, and resolves a loop's `null` to that number
wherever it keys by scale (SCL-3).

**A scale out of range** refuses under `SamplingOutOfRange`, whose `SamplingMember`
gains a `Scale` arm (`weaver-types-Spec` section 4.4), so the record names the value
refused.

**Scales compare as f32 values.** Two numbers that narrow to the same f32 name the same
scale. `0.0` and `-0.0` compare equal. This is ADP-3's comparison.

## 3. One cache per scale

**SCL-3.** A KV cache holds tokens computed at one scale. No cache is extended, re-fed,
read or measured at another scale. The pinned llama.cpp attaches an adapter per context,
and its set call does not touch the KV cache (SCL-7). So a scale set again on a live
context would decode the next tokens at the new scale over keys and values computed at
the old one, and no error would say so.

**The mechanism: a context per scale.** The GGUF engine holds one context for each
scale the session uses. Each context is created, attached once at its scale before its
first token, and never set again. LORA-4's attachment rule and its "fixed until release"
then hold for each context. All the session's contexts share the resident model and the
resident adapter. The adapter's weights load once (LORA-3).

- **Open** creates the first context, at the declared scale, and decodes the identity
  prefix into it, as today.
- **A generation at a scale with no context** creates one, attaches the adapter at that
  scale, decodes the identity prefix into it, and then appends the generation's delta.
  The identity prefix is never decoded at another scale and copied in. A base-only
  prefix followed by adapted generation does not satisfy the rule (LORA-4).
- **A failed creation** refuses `ScaleCacheFailed`, typed, before any append, naming
  the stage: the context's creation, the adapter's attachment, or the identity
  prefix's decode. The half-made context is released. The session's existing contexts,
  their resident tokens and the session stay as they were. It is not an engine fault,
  and the session does not close. An engine error that leaves the device unusable is
  still a decode-engine failure, as today.
- **The new context's opening is recorded.** The first answer from a new context
  carries its opening. Where that answer is a generation, the opening rides in its
  `model.measurement`. Where the generation is refused after the context stood, an
  overflow for one, the refusal names the scale and carries the opening, and the
  harness records both, so the harness learns of the context either way and keys its
  pair and its flushes by it. The opening is a member `context_opened`: the identity prefix's token identifiers, the adapter identity at
  the context's scale, and the context's cache placement, in the Open measurement's
  shapes. It rides inside the generation's measurement, so the replay's pairing of each
  `model.measurement` with its `model.request` is unchanged, and the replay compares it
  with the opening its own re-feed reports. So the trace holds every context that
  serves a generation and the cache it built. A creation that fails records its stage
  in the refusal's record (SCL-2), and the forward passes of a context released before
  it served are not otherwise recorded.
- **The readout and the placement, per context.** Each context is created with the
  session's residual-readout and probability-field elections (SPU Spec sections 7 and
  7.5), its eval callback installed as on the first, and its own tap state, so a
  generation at any scale carries the readouts its election names and its graph is
  computed as the first context's is. Each new context's cache placement is judged as
  the first's is (ADP-2's capture window, PAIR-3 and PAIR-4), reopened for the
  creation and closed after it, and recorded in `context_opened`. A placement the
  judgment refuses is `ScaleCacheFailed` at the creation stage.
- **A re-established context keeps its scale.** At d9cb3b35 a flush that
  re-establishes, for a family whose state cannot roll back, clears the context's
  cache and re-fills the kept tokens on the same context (`reestablish` in `gguf.rs`),
  so the attachment and its scale stay, and no context is recreated. That holds for
  every context. A re-fill that fails on the declared scale's context is the existing
  decode failure, as today. One that fails on another context refuses
  `ScaleCacheFailed` at the prefix stage and releases that context: that scale has no
  context, and its history is gone, while the declared context and the session stand.
  A `Flush` or `Elide` refused `ScaleCacheFailed` always means its context was
  released, and the refusal names the scale. The harness drops that scale's fullness
  pair on it and records the refusal with the scale, so the record holds the release.
  The loop's next `flush` or `fullness` at that scale meets no context
  (`NoScaleContext`, `null`), and its next generation there creates a fresh context with
  its own `context_opened`. **Where a cache operation recreates a context**, as LORA-4
  allows, the new context is attached at the scale the old one had, never at the
  declared scale, and the old one is destroyed first, so the bound is never exceeded.
- **A generation at a scale with a context** appends at that context's resident end.
  Each context has its own resident tokens. The two sides of an STE translation each
  keep their own history, as the operator asked.
- **The bound.** A session holds at most two contexts: the declared scale's and one more
  (proposed, SCL-8). A third distinct scale refuses `ScaleCacheBound`. No context is
  dropped to make room. Open always creates the declared scale's context, so the bound
  serves a translation whose one side runs at the declared scale. A translation whose
  two sides both run at other scales needs a different declared scale or a different
  bound (SCL-8).
- **Flush, elision, measurement and fullness** act on one context. The loop's `flush`
  and `fullness` asks gain `scale`, `null` naming the declared scale's context
  (proposed, SCL-8). `Flush`, `Elide` and `MeasureDelta` on the wire carry it the same
  way. The loop contract has no elision ask, so the harness's own elision call (its
  `elide` port, `weaver-harness-Spec` section 6) takes the scale beside its span, `None`
  naming the declared scale's context.
- **The cuts between turns are the loop's.** Under `independent`, the loop cuts before
  each turn (`weaver-harness-loop-contract` section 2.2: the harness performs no cut of
  its own), and it sends `flush` with `keep` 0 once for each scale it used, `null` for
  the declared one. A loop that cuts the declared context alone carries a second
  scale's history into the next turn.
- **The harness's own flush cuts every context.** The flush before the wind-down
  (`flush_if_independent` in `engine.rs`, whose one caller is `wind_down`) sends one
  `Flush` with `keep` 0 to each context the session holds, the declared scale's first,
  each named by the resolved scale an answer reported. A refusal `ScaleCacheFailed` on a
  context other than the declared one drops that context's pair and does not stop the
  wind-down. Only a refusal on the declared context stops it, as any refused flush does
  today.
- **A generation's `resident` and `capacity`** are its context's. The harness keeps
  the fullness pair per context, each as that context's last generation carried it, and
  `None` for a context before its first generation (`weaver-harness-Spec` section 6's
  context ports). The pairs are keyed by the resolved scale, so a loop's `null` and the
  declared number written out name one pair, as they name one context. A `flush` answer
  updates its own context's pair only.
- **Release** destroys every context before the adapter and the model (LORA-5).

**One generation in flight per residency** stays (decode contract section 3). Two
contexts do not let two generations run at once.

**The alternative considered.** One context, cleared and re-filled from the prefix at
each change of scale. It also keeps a cache from use at another scale, but it keeps one
history, not one per side, and it pays a full re-fill on every change. The operator
asked for a separate cache for each side, so it is not proposed. It is the fallback if
the memory of a second context is refused.

## 4. The record

**SCL-4.** Every generation's `model.request` splice carries `adapter`: `null` for a
base-only load, or `artifact`, `sha256` and `scale`, where `scale` is the scale that
generation ran at, written as the f32 itself. This is the member `weaver-trace-Spec`
section 3 already names and `weaver-spu-Spec` section 6 already places beside the
sampling values. At d9cb3b35 the request's splice carries no adapter (`serve_decode`
in the SPU's `main.rs`), so this closes a drift as well.

- The generation's `model.measurement` keeps its `adapter` member, and its `scale` is
  the generation's, not the load's.
- The Open measurement's `adapter` member keeps the declared scale.
- A replay reads the scale from `model.request` and sends it on `ReFeed` (SCL-2).
- **The `flush` and `elision` events** carry `scale`, the number of the context they
  cut, written as the f32 itself, so a replay drives each cut on the context the
  record names. A `flush` or `elision` event without it predates this amendment, and
  the replay refuses it by name.
- **What a replay compares.** The identity check before the walk compares the record's
  Open measurement's adapter, `sha256` and the declared `scale`, with the loaded
  binding's, as ADP-3 does, since the Open context, its prefix and the bound's count
  stand on the declared scale. Each
  generation's comparison reads the scale its re-feed ran at against the scale its
  record names, as f32, and a mismatch is `IdentityBroken`. A generation at a scale
  other than the declared one is not a mismatch, and a generation's scale is never
  compared with the binding's. ADP-3's replay row,
  `weaver-diagnostic`'s `ReplayIdentity` and the `weaver-analysis-state` contract's
  election row change with this clause, in one act. The election waits on the
  interface question ADP-0 names.
- **The interim, as ADP-3 states its own.** The replay reads a recall, and the
  recall's `model.request` carries no `adapter` until the election carries it. So the
  replay rows of this clause, the scale read from `model.request`, the refusal of a
  request or a cut without the member, and the check of `context_opened`, land in the
  same act as the election, and there is no interim in which every adapted replay
  refuses. Until that act, the replay sends `ReFeed` and its cuts with `scale` `null`,
  the declared scale, sends no `Release`, and judges no scale. Once a recorded session
  used a second scale, the replay puts that scale's generations and cuts on the
  declared context. The first recorded cut there answers counts other than the
  record's, and the replay reports `Diverged` (`reproduce_edit` in `replay.rs`), or a
  re-feed there breaks identity. That outcome is a false break on a correctly
  custodied record. The replay cannot tell it from a true one, so on an adapted record
  a `Diverged` or an identity break in the interim reads as unjudged, not as a broken
  record. That interim is stated here so it is not read as either.
- `loop.ask` records what the loop asked. The two `model.*` events record what ran.

## 5. One request per forward pass

**SCL-5.** Every forward pass carries the tokens of one request, on sequence 0 of one
context. No batch holds two requests, two contexts or two scales.

- **The single device.** `decode_at` builds a batch for one sequence today. This
  states it as a rule.
- **The GGUF device pair.** PAIR-3 splits one context's layers across the pair. The
  pair runs the same `decode_at`, so the same rule holds.
- **The native pair** carries no adapter and runs a batch of one. The rule holds, and a
  scale refuses there (SCL-2).
- The engine sets the context's sequence count to one, rather than leave the engine's
  default to stand.

## 6. The tests that prove each point

**SCL-6.** Each point has a test that fails when the point is removed. Each test is
perturbation-verified before the code act claims it.

| Point | Test | Where | It fails when |
| --- | --- | --- | --- |
| SCL-1 | A decode ask with `scale` 0.5 reaches `AppendAndGenerate` with 0.5, and `null` reaches it as `null`, through the fake SPU | `weaver-harness` engine tests | the relay drops or rewrites the scale |
| SCL-1 | `scale` absent, a string, `nan` and `1e39` are each a break, and `loop.ask` records the argument | `weaver-harness` loop relay tests | the presence check or the narrowing is removed |
| SCL-2 | The harness refuses a non-finite scale before it writes a directive, and never writes it as `null` | `weaver-harness` engine tests | a NaN reaches the wire as `null` and runs at the declared scale |
| SCL-1 | A turn line naming `scale` refuses | `weaver-types` wire tests | `TurnRequest` stops denying unknown members |
| SCL-1 | The earlier version's `hello` refuses, and a `decode`, `flush` or `fullness` without `scale` is a break | `weaver-harness` loop relay tests, the board client's tests | the version or a presence check is not moved |
| SCL-2 | `scale` round-trips on every directive and answer that carries it, is required present, `TokenAsk` echoes it, and `SamplingMember::Scale` names a refused scale | `weaver-types` wire tests | the member is defaulted or dropped |
| SCL-2 | A `flush` with the loop's `null` on a load declaring 1.0 records `scale` 1.0 from the SPU's answer, and a base-only load's records `null` | `weaver-harness` engine tests | the event is authored from the loop's argument |
| SCL-2 | A number with no adapter refuses `ScaleWithoutAdapter` before any append | `weaver-spu` session tests | the check is removed |
| SCL-2 | `MeasureDelta` at 0.5 answers the 0.5 context's `resident` and `capacity`, before that context exists answers the prefix alone and makes no context, and past the bound refuses `ScaleCacheBound` | `weaver-spu` session tests | the measure reads the declared context, makes one, or promises room the bound refuses |
| SCL-2 | `Flush` and `Elide` at a scale with no context refuse `NoScaleContext`, a number with no adapter refuses `ScaleWithoutAdapter` on every directive, and a `null` `ReFeed` runs at the declared scale with an adapter resident and base-only with none | `weaver-spu` session tests | a check is removed, or `null` means two things |
| SCL-3 | Generations at the declared scale, at 0.5 and at the declared scale again create two contexts, attach each once at its scale, and the third continues the first context's resident count | `weaver-spu` gguf tests, with a recording context | a scale is set again on a live context, or a context is shared |
| SCL-3 | `null` attaches the declared scale. No test asserts the scale that reaches the attach today, so this one is new | `weaver-spu` lora tests | the declared scale is replaced |
| SCL-3 | A third scale refuses `ScaleCacheBound` and creates no context | `weaver-spu` gguf tests | the bound is removed |
| SCL-3 | A context whose creation, attachment or prefix decode fails refuses `ScaleCacheFailed` naming the stage, and the declared context then generates on from its resident count | `weaver-spu` gguf tests, with a recording context failing at each stage | the failure is an engine fault, or it clears the session |
| SCL-3 | The wind-down's flush cuts the 0.5 context as well as the declared one, and a `ScaleCacheFailed` on the 0.5 context drops its pair and the wind-down runs | `weaver-harness` engine tests | the harness flushes the declared context alone, or a second context's refusal stops the wind-down |
| SCL-3 | A generation that opens a context and is then refused for overflow records the opening on its refusal, and the next generation there carries none | `weaver-spu` session tests, `weaver-harness` engine tests | the opening goes unrecorded |
| SCL-3 | A flush whose re-fill fails on the 0.5 context refuses `ScaleCacheFailed` naming 0.5, the harness drops that pair, and `fullness(0.5)` answers `null` | `weaver-harness` engine tests | the pair outlives its context |
| SCL-3 | The harness answers `fullness` per scale, `None` before a context's first generation, a flush updates only its context's pair, and decodes at `null` and at the declared number written out share one pair | `weaver-harness` engine tests | one pair stands for every context, or the pairs key the loop's argument |
| SCL-3 | The generation that creates a context carries `context_opened` in its measurement, prefix, adapter at its scale and placement, and the replay pairs it with its request unchanged | `weaver-spu` render tests, `weaver-harness` replay tests | the new context's opening goes unrecorded, or breaks the pairing |
| SCL-3 | With the column elected, a generation at 0.5 on a new context carries the column's readouts | `weaver-spu` gguf tests, with a recording context | the second context is created without the callback |
| SCL-3 | A second context's placement is judged and recorded, and a refused placement is `ScaleCacheFailed` at the creation stage | `weaver-spu` placement tests | the capture window stays closed after the first context |
| SCL-3 | A re-establish of the 0.5 context keeps its attachment at 0.5, and one whose re-fill fails refuses `ScaleCacheFailed`, leaves the declared context and the session standing, and the next generation at 0.5 opens a fresh context | `weaver-spu` gguf tests, a re-establish family, with a recording context | the context is re-attached at the declared scale, the failure closes the session, or a context is left half-made |
| SCL-3 | On the Granite binding, greedy output at 0.5 after a generation at the declared scale is bitwise the output of a fresh session at 0.5, per-token entropy and surprisal f32 bits included | `weaver-spu` `#[ignore]` device test | the KV of one scale reaches the other |
| SCL-4 | `model.request` and `model.measurement` carry the generation's scale, and the Open measurement the declared one | `weaver-spu` render tests, `weaver-harness` engine tests | the request omits it, or the measurement keeps the load's |
| SCL-4 | A re-feed at the recorded scale reproduces the generation bitwise | `weaver-spu` `#[ignore]` device test | `ReFeed` sends `null` or the declared scale |
| SCL-4 | A record declaring 1.0 with a generation at 0.5 replays under a binding declaring 1.0, refuses under one declaring 0.5 at the check before the walk, breaks identity where the re-feed runs at another scale, re-feeds a base-only record with `null`, and refuses a request without `adapter` by name | `weaver-harness` replay tests | the Open's declared scale goes uncompared, a generation's scale is compared with the binding's, or the member check is removed |
| SCL-4 | A recorded flush of the 0.5 context is replayed on the 0.5 context, and a `flush` event without `scale` refuses by name | `weaver-harness` replay tests | the replay's flush names no scale |
| SCL-4 | A record holding a 0.5 cut refused `ScaleCacheFailed`, then a generation opening a context at 0.25, replays with `Release` at 0.5 and opens 0.25 within the bound | `weaver-harness` replay tests, `weaver-spu` session tests | the replay keeps the released context and refuses `ScaleCacheBound` |
| SCL-5 | Every batch `decode_at` builds carries sequence 0 alone, and the context's sequence count is one | `weaver-spu` gguf tests | a second sequence or request enters a batch |
| SCL-5 | The two-card run of the same binding passes the SCL-3 device test | `weaver-spu` `#[ignore]` device test, two cards | the pair path batches differently |

## 7. The engine pin

**SCL-7.** What was read, at the pin and at #798's head:

- At the pin (`bebe55d`, llama.cpp `e21cdc11`), `lora_adapter_set` passes one adapter
  and one scale to `llama_set_adapters_lora` and replaces the whole set. The C side
  returns early when the set and scales are unchanged, skips an adapter at scale 0, and
  does not touch the KV cache. The scale is read when the graph is built.
- At #798's head, the fork's `lora_adapter_set` takes the context as `&mut self`. It
  still passes one adapter and one scale and replaces the whole set. v1.1.1's
  `llama.h` keeps the per-context `llama_set_adapters_lora` and adds no per-sequence
  adapter call. Its C body was not read, so that it still leaves the KV cache alone is
  inferred, not measured.
- #798 measures an adapter switch at 3.8 to 7.0 ms against 18.7 to 26.8 ms at the pin.
  SCL-3 sets each context's scale once, so the switch cost does not enter it.
- So this amendment needs no wrapper change at either pin. #798 also moves the seed's
  draw and the greedy outputs, so the device tests' pinned outputs are taken at the pin
  that lands first.

## 8. Open cells

**SCL-8.** These are open, for the operator unless named:

- **The bound.** Two contexts per session is proposed, for the two sides of a
  translation. Each context holds its own KV cache, so a second one costs the memory of
  one more cache at the session's context size. Whether the bound is two, whether it is
  declared, and whether a context may be dropped.
- **Room for the second context.** SCL-3 refuses `ScaleCacheFailed` when a context
  cannot be made. The other way is for admission to charge the bound's caches up front
  (LORA-2, PAIR-4), so a load that cannot hold two caches refuses at load.
- **The bound and the declared scale.** The declared scale's context counts toward the
  bound. Whether the bound counts only the scales a session uses, or Open waits for the
  first generation, so that both sides of a translation may run at undeclared scales.
- **Zero and negative scales.** The declaration takes any finite number. At scale 0
  the engine skips the adapter, so the generation is the base's under the adapter's
  name. Whether a per-call scale must be above zero.
- **Flush, elision, measurement and fullness by scale** (SCL-1 to SCL-3) are proposed.
  The other way is that they act on every context at once.
- **What a new context holds.** The identity prefix alone is proposed. The other way is
  to re-feed the first context's whole history at the new scale.
- **The loop's choice and the turn's text.** The gate cannot name a scale. A wire file
  could still compute a scale from the text it is passed. Whether the loop contract
  forbids that is a loop design question.
- **A save point.** KV caches are not state, and a restore is a reload, so no context
  survives one. A save point records nothing of this amendment.
- **The interim replay.** Whether the replay should refuse an adapted record outright
  until the election lands, rather than report a false `Diverged` (SCL-4).
- **WeaverAnalysis.** A replay that reads `model.request`'s adapter waits on the same
  interface question ADP-0 names. Until then a replay is unjudged on its scale
  (SCL-4's interim), since a recall carries neither request's nor measurement's
  `adapter` before the election does.
