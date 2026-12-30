# weaver-spu Spec: placement measurement and STE100 duty amendment

**Status:** MERGED.

**Landing PR:** #439

**Version:** 0.9 **Date filed:** 2026-10-21 **Parent:** weaver-spu-PRD

## 0. Scope and owning clauses

Amend SPU Spec sections 4.2, 4.3, 5, 6, 9 and 10, with the matching token types in types
Spec 4.4 and decode contract sections 2 through 5 and 8. These are Spec 06's near sides.
Section 6 retires the `weaver-spu-ste100` checker bin, and the SPU keeps its two
binaries, weaver-spu and the label bin weaver-spu-classify. The label scorer remains
unchanged. These clauses apply at the [foundation cutover][cutover]. Until then, the
previous serving contract applies. [PLACE-1 through PLACE-6, R10]

At baseline 2eb5c5a2, main.rs::render_delta uses family::render_each, then the
AppendAndGenerate arm adds the generation opener and tokenizes. Session already owns
resident, prefix_len, capacity, Flush and Elide. TokenAnswer::Opened is a unit. This
amendment extends that path. It adds no coordinator loop tokenizer, new session owner,
saved KV representation or replacement decode operation. [PLACE-5, PLACE-6, DEFER-1,
weaver-spu-PRD 13.4]

## 1. Rendering and open facts, destinations sections 4.2, 4.3 and 5

This replacement applies at the [foundation cutover][cutover]. Until then, the previous
serving contract remains applicable.

**SPU-RENDER.** Factor the existing append rendering into
family/mod.rs::render_generation(family,delta,tool_schemas,generation_opener). It
returns one render, or the existing MalformedDelta refusal: the rendered text, and the
spans of it that are outside text (SPU Spec section 5). delta remains
canonical Vec<Message>. If tool_schemas is nonempty, append one canonical user Message
with one Text block containing those strings joined in order by a single LF. Run the
complete sequence through family::render_each once, preserving its fold and role rules,
then append the existing generation opener. With no schemas the bytes are the current
render_delta plus opener. Tokenize the complete render through the resident tokenizer,
its outside text as plain text under SPU Spec section 5's rule: tool result text, and
any other text from outside the model, is never read as a marker, in any family (the
operator's approval of 2026-12-24). Neither are the names and the values' text of a call
rebuilt from its message (the planning seat's answer of 2026-12-24), which count as
outside text here. That is one call over the complete string wherever no outside text
spells a marker. Where some does, the string is broken inside that spelling and nowhere
else. Do not sum independently tokenized fragments otherwise. Reason: measurement and
append need identical rendering, including schema and boundary tokens, without moving a
family's markers into the coordinator loop, and a tool's output must not write a turn's
framing. [PLACE-1, PLACE-3, PLACE-5, FLOW-3]

The schema Message is an internal rendering adapter. It is not a new gate input or a
conversation event. The coordinator loop records the exact schemas as granted metadata
before their use, and model.request retains the actual rendered input. The SPU owns no
STE100 check over this metadata. Identity rendering remains render_identity with no schema
Message and no generation opener. No new Family trait method or family-independent
marker syntax is needed. [FLOW-3, PROMPT-1, PLACE-1, CLASS-4]

**SPU-OPEN.** Render the supplied identity once with render_identity and tokenize that
complete string once, every marker in it read as a marker (SPU Spec section 5). After
session.open succeeds, answer Opened with the exact
Open.session echo, prefix_tokens from
Session::prefix_len, capacity from Session::capacity, generation_limit from the resolved
max_tokens_per_turn and terminal_tokens equal to one. Use checked u64 conversion. The
current renderer supplies one promoted terminator token under SPU Spec 4.3. A different
convention is outside this wire's admitted behavior. The coordinator loop checks its
measured head/tail budget and foundation serving's positive effective generation requirement
against these facts before enter can succeed. Report a resolved zero unchanged. It is
valid Opened evidence and fails that coordinator loop fit check. This adds no SPU-side
zero-limit refusal or change to diagnostic generation. A failed fit closes this residency by
existing failed-enter teardown, not a second Open. Reason: a resolved
OperatorTunable generation limit is an SPU fact even when no declaration key carries it.
[PLACE-1, PLACE-3, PLACE-5, PERSIST-6]

Opened also carries the following required, closed request and measurement objects as
raw JSON boxes. These field orders are their emitted order. Unknown, missing or
duplicate members are invalid at every object level. Counts, token IDs and offsets are
JSON numbers with checked unsigned conversion. Strings retain their exact decoded
contents. [PLACE-1, PLACE-5, FLOW-3, SEAM-2]

```text
request = {rendered: String, template: String}
measurement = {
    model: String,
    weights_hash: String,
    adapter: null | {artifact: String, sha256: String, scale: f32},
    engine: null | {...},
    device: null | {...},
    prefix_token_ids: Vec<u32>,
    blocks: [{label: "identity-prefix", start: 0, end: u64}]
}
```

request.rendered is the complete identity render used for this Open, including the
family preamble, with no schema Message or generation opener. request.template uses
the existing renderer template identity. measurement.model and weights_hash use the
admitted residency's existing section 6 meanings. adapter is the resident adapter's
identity beside them, null for a base-only load, per the weaver-spu adapter binding
amendment ADP-3: artifact is the path for the reader and is never compared, and scale is
written as the f32 itself. A measurement without the member is invalid, as is one whose
member is neither null nor that closed object. engine and device are the residency's
engine and device blocks. SPU Spec section 3.1 closes their members and their order. They
are the same bytes that every generation measurement of this session carries, per SPU
Spec section 6. A measurement without either member is invalid. Each is an object, or
null where the SPU's backend renders no block yet (SPU Spec section 3.1.5). Every object
inside them is closed, as every object here is. prefix_token_ids is the actual ordered
vector supplied to this successful session.open, not a second tokenization. Its checked
length equals prefix_tokens. blocks contains exactly one block, whose label is
identity-prefix and whose UTF-8 byte interval is [0, request.rendered.len()). It covers
the complete render, not token indices or the stored prompt's byte interval. No new
positive-count assumption replaces the family's existing Open validity rules.
[PROMPT-1, PLACE-1, PLACE-5, FLOW-3]

The Open measurement has no timings, output tokens, entropy, surprisal, perplexity,
generation seed, stop reason or residual reading. Open does not sample. No zero stands
for an absent reading. Template identity appears only in the request box, as it does in
the existing generation model.request. The coordinator loop carries these two Open boxes
in the boot placement defined by Spec 06. They are not turnless model.request or
model.measurement events. The generation events keep the payloads SPU Spec section 6
defines.
No prompt is read or filed again. [PROMPT-1, FLOW-3, STORE-8, COST-2]

Only a successful Open returns these boxes. Existing ordering, column and family
refusals grant no Opened evidence. Backend, encoding, channel or checked-conversion
failure follows the existing component-failure path. If the complete evidence cannot fit
DECODE_MESSAGE_BOUND (8 MiB for the complete decode JSON message), fail the exchange
without truncation or a second Open. Release temporary rendering and evidence after the
answer, while retaining only the resident session's existing state. No new cancel
exchange or success acknowledgment is added. [SEAM-2, PLACE-5, FLOW-4]

## 2. Measurement protocol, destinations sections 4.2, 6 and 9

This addition applies at the [foundation cutover][cutover]. Until then, the previous
serving contract remains applicable.

**SPU-MEASURE.** MeasureDelta is a read-only ask on the standing decode channel. It uses
SPU-RENDER and the same resident tokenizer as append. Read resident, prefix_len and
capacity from the open session. Clamp the requested keep to
max(prefix_len,min(keep,resident)), exactly as Flush does. Answer DeltaMeasured with
those facts and the complete input token count. A proposal that exceeds capacity still
receives its measured count, since this ask does not append. Release temporary rendered
bytes and token IDs after answering. No measurement result or proposal is retained for a
later request. [PLACE-3, PLACE-5, PLACE-6]

The pass states only the size of this exact canonical proposal under the current family,
tokenizer and residency, and the clamped keep. It does not authorize a cut, certify a
selection, or prove the deployment's memory budget. Evidence is the whole request and
returned counts. A malformed family rendering refuses MalformedDelta without mutation.
Tokenization or channel failure follows the existing decode component-failure path,
never a zero count. [PLACE-3, PLACE-5, FALS-4, FLOW-4]

| SPU position | Request or observation | Action and next position |
| --- | --- | --- |
| BeforeOpen | MeasureDelta | Refuse NotOpen, unchanged |
| AtRest | MeasureDelta | Render and count with immutable session access, Measuring |
| Measuring | Count complete | Send one DeltaMeasured, AtRest |
| Measuring | Family refuses representation | Send MalformedDelta, AtRest |
| Measuring | Broken channel observed | Existing protocol failure, no successful answer |
| AtRest | AppendAndGenerate with schemas | Use the same render function, then existing append/stream/Generated path |
| Any active generation or re-feed | MeasureDelta | Refuse OutOfOrder through the existing non-cancel ordering path |
| Any | Component failure | Existing fault/teardown, no successful measure or fabricated count |

The SPU can see at-rest decode position. The coordinator loop owns the stronger
between-turn rule because only it knows the externally opened turn. It may measure an append
between tool rounds, with keep equal to resident. A smaller keep proposal, Flush or Elide
requires the coordinator loop's between-turn grant. The measurement adds no turn-close
directive or second
clock. [MARK-4, PLACE-5, October 18 R7]

The count runs synchronously in the SPU's serial decode dispatcher. It reads no next
directive while measuring. The coordinator loop must not send one until the complete
answer returns. This is a sender obligation, not a claim that the SPU can infer when an
unread socket message was written. [PLACE-5, SEAM-2]

**SPU-UNCHANGED.** Measurement invokes no backend forward, decode, sample, flush,
elision, readout collection or RNG operation. It does not change the resident vector,
sampler, stop set, turn_generations or diagnostic readout state. Existing
AppendAndGenerate still checks physical capacity before mutation and makes its single
terminator resident on clean and cancelled paths. Its existing capacity stop remains.
Flush/Elide behavior and ReFeed's recorded-token path are unchanged. Reason: asking
whether content fits cannot itself alter the argument being measured. [PLACE-4, PLACE-5,
PLACE-6, MARK-4]

## 3. Coordinator loop and codec agreement, destination sections 2 and 9

This addition applies at the [foundation cutover][cutover]. Until then, the previous
serving contract remains applicable.

**SPU-WIRE.** Use the exact types in TYPES-DECODE. DecodeSocket's current segmented
whole-message transport, not a new socket or organ envelope, carries the request and
reply. Opened retains TokenAnswer's adjacent tagging and requires its session, four
counts and both SPU-OPEN boxes. Neither the old unit nor the four-count-only answer is
accepted after cutover.
AppendAndGenerate requires tool_schemas, even when empty. There is no alias for the old
shape after cutover. The paired coordinator loop and SPU amendments must deploy
together. Diagnostic senders validate the same Opened shape and session echo. They consume
the answer without authoring a new diagnostic event or a serving placement. They use an
empty schema list when their recorded rendering supplies none. ReFeed stays unchanged.
[SEAM-2, PLACE-3, SCOPE-1]

The coordinator loop associates one outstanding MeasureDelta with one complete
DeltaMeasured or refusal. Fault emissions retain their existing non-answer role. It holds
the exact proposal until use or refusal. Between a successful measure and append, it permits
only the planned Flush or suffix Elide, or administrative cancellation. It compares
Flushed's or Elided's actual counts with the proposal, and invalidates the measurement after
any other mutation. No counter inferred from message bytes may replace the returned resident
or prefix facts. [PLACE-5, PLACE-6, FLOW-4]

**SPU-RELOAD-BOUNDARY.** Spec 06's composite ends Staged in the coordinator loop engine.
The SPU owns rendering, tokenization and cache mutation. Its ReFeed remains the diagnostic
recorded-path drive in Spec 4.6 and charter 13.14. The next ordinary AppendAndGenerate
seats the pinned tail and new delta, then samples. MeasureDelta counts that complete
delta before dispatch. Generated.resident includes input, output and the terminator,
while measurement.output_tokens excludes the terminator. Preserve those existing facts
for STAGED-APPEND's confirmation. No prefill-only serving exchange is added. Test
serving ReFeed refusal and full count agreement for complete and stopped answers.
[SEAM-2, PLACE-5, SCOPE-1, R20-15, R20-16]

## 4. Enforcement, destination section 10

This addition applies at the [foundation cutover][cutover]. Until then, the previous
serving contract remains applicable.

| Claim | Instrument and evidence | Protective change that must fail |
| --- | --- | --- |
| SPU-RENDER | Family fixture for empty/nonempty schemas, tool content, folding and generation opener, and for a marker spelled in each kind of outside text and in a rebuilt call's names and values | Use separate render paths, omit schemas, tokenize fragments independently, or read a marker in outside text as a marker |
| SPU-OPEN | Real session for every admitted family, actual render/token vector and prefix count, fixed/tunable limits, refusal and bounded-answer cases | Tokenize twice, omit preamble, add schema/opener, change identity-prefix byte range, invent a reading, truncate evidence or answer Opened on refusal |
| SPU-MEASURE | Every protocol row with exact datagram/segment boundaries | Queue an out-of-order request, accept partial answer or truncate a count |
| SPU-UNCHANGED | Session/backend/RNG counter snapshot around a measurement | Perform any decode, clear a reduction, advance RNG or alter resident tokens |
| Measure/append agreement | Same proposal measured then appended, compare input count and rendered request bytes | Use another family fold or schema order on append |
| Prefix and cut | Existing Flush/Elide fixtures plus coordinator loop turn-grant test | Permit a cut below prefix or grant one inside an external turn |
| SPU-WIRE | Cross-crate enum/serde corpus and one-reader socket fixture, including old unit and four-count Opened | Accept missing/duplicate/unknown evidence, wrong session, missing schemas, wrong reply or concurrent second ask |

These are implementation acceptance instruments, not results from this document pass.
They run for every admitted rendering family on the supported engine lane.
Measure/append equality compares the actual delta path. It never equates resident
history with a new render of all conversation messages. [PLACE-5, PLACE-6]

## 5. Measured values and external consumers

The head/tail budget, temporary render memory, measure latency and complete cut-wait
bound remain measured under the declared tuple. No new numeric timeout or capacity is
set here. WeaverAnalysis and diagnostic clients must consume the new token shapes before
this paired cutover, while their separate trace/state authority remains unchanged. C06's
mark/plan and selected-unit integrations are the coordinator loop/store consumers, not
additional duties of the SPU. [PLACE-3, COST-2, COST-4, SCOPE-1]

## 6. STE100 duty, retired

**SPU-STE100.** The `weaver-spu-ste100` checker bin is retired, with the
`state-management.ste100` election that elected its duty (`state-management-spec-15`
section 11). The lookup over the laid vocabulary stands where its classifier stood
(section 5 there), and a lookup is not a model's judgment. Spec section 1 keeps two
binaries, weaver-spu and weaver-spu-classify, and the crate has no ste100 module and no
tests/manifest.rs::ste100_binary_set instrument. The STE LoRA adapter that Spec 15's
`translate` ask uses is a decoder binding's adapter (the adapter binding amendment,
ADP-1), not this duty, and stands. [CLASS-2, SEAM-2]

[cutover]:
state-management-foundation-Spec.md#1-applicability-and-the-serving-cutover
