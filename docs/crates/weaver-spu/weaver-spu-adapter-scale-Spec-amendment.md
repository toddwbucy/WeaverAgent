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
| SCL-1 | `weaver-harness-loop-contract` 2.2, `weaver-types-Spec` 4.4 | The decode ask's `scale` |
| SCL-2 | `weaver-harness-spu-decode-contract` 2 and 5, `weaver-types-Spec` 4.4, SPU Spec 8 and 9 | The scale on the harness's generation and re-feed exchanges |
| SCL-3 | SPU Spec 4.2 to 4.5, LORA-3, LORA-4 | One cache per scale |
| SCL-4 | SPU Spec 6, `weaver-trace-Spec` 3, ADP-3 | The scale each generation ran at, in its record |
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
generation's scale". ADP-0's "selects nothing per request" stays true of the adapter and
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

- `null` decodes at the declared scale. A wire file that names no scale runs as it
  does today.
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
- On `ReFeed`, `scale` is the number the generation's record names (SCL-4), never
  `null`, so a re-feed runs at the scale the generation ran at under any declaration.
- The SPU refuses, typed, before any append:
  - a number with no adapter resident: a new refusal, `ScaleWithoutAdapter`, in SPU Spec
    section 9 and the decode contract's section 5.
  - a number that is not finite, under the existing out-of-range refusal.
  - a scale that needs a cache beyond the session's bound (SCL-3): a new refusal,
    `ScaleCacheBound`.
- `TokenAsk` echoes `scale` beside `sampling` and `max_tokens` in a refusal's record.
- `MeasureDelta` gains nothing. It counts tokens, and the count does not depend on the
  scale.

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
- **A generation at a scale with a context** appends at that context's resident end.
  Each context has its own resident tokens. The two sides of an STE translation each
  keep their own history, as the operator asked.
- **The bound.** A session holds at most two contexts: the declared scale's and one more
  (proposed, SCL-8). A third distinct scale refuses `ScaleCacheBound`. No context is
  dropped to make room.
- **Flush, elision and fullness** act on one context. The loop's `flush` and
  `fullness` asks gain `scale`, `null` naming the declared scale's context (proposed,
  SCL-8). `Flush` and `Elide` on the wire carry it the same way.
- **A generation's `resident` and `capacity`** are its context's.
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
| SCL-1 | A turn line naming `scale` refuses | `weaver-types` wire tests | `TurnRequest` stops denying unknown members |
| SCL-2 | `scale` round-trips on both directives, is required present, and `TokenAsk` echoes it | `weaver-types` wire tests | the member is defaulted or dropped |
| SCL-2 | A number with no adapter refuses `ScaleWithoutAdapter` before any append | `weaver-spu` session tests | the check is removed |
| SCL-3 | Generations at the declared scale, at 0.5 and at the declared scale again create two contexts, attach each once at its scale, and the third continues the first context's resident count | `weaver-spu` gguf tests, with a recording context | a scale is set again on a live context, or a context is shared |
| SCL-3 | `null` attaches the declared scale. No test asserts the scale that reaches the attach today, so this one is new | `weaver-spu` lora tests | the declared scale is replaced |
| SCL-3 | A third scale refuses `ScaleCacheBound` and creates no context | `weaver-spu` gguf tests | the bound is removed |
| SCL-3 | On the Granite binding, greedy output at 0.5 after a generation at the declared scale is bitwise the output of a fresh session at 0.5, per-token entropy and surprisal f32 bits included | `weaver-spu` `#[ignore]` device test | the KV of one scale reaches the other |
| SCL-4 | `model.request` and `model.measurement` carry the generation's scale, and the Open measurement the declared one | `weaver-spu` render tests, `weaver-harness` engine tests | the request omits it, or the measurement keeps the load's |
| SCL-4 | A re-feed at the recorded scale reproduces the generation bitwise | `weaver-spu` `#[ignore]` device test | `ReFeed` sends `null` or the declared scale |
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
- **Zero and negative scales.** The declaration takes any finite number. At scale 0
  the engine skips the adapter, so the generation is the base's under the adapter's
  name. Whether a per-call scale must be above zero.
- **Flush, elision and fullness by scale** (SCL-3) are proposed. The other way is that
  they act on every context at once.
- **What a new context holds.** The identity prefix alone is proposed. The other way is
  to re-feed the first context's whole history at the new scale.
- **The loop's choice and the turn's text.** The gate cannot name a scale. A wire file
  could still compute a scale from the text it is passed. Whether the loop contract
  forbids that is a loop design question.
- **A save point.** KV caches are not state, and a restore is a reload, so no context
  survives one. A save point records nothing of this amendment.
- **WeaverAnalysis.** A replay that reads `model.request`'s adapter waits on the same
  interface question ADP-0 names.
