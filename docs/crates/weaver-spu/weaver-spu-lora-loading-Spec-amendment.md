# weaver-spu Spec: LoRA fixture loading amendment

**Status:** MERGED.

**Landing PR:** #475

**Version:** 0.2
**Date filed:** 2026-11-04
**Document ID:** `weaver-spu-lora-loading-Spec-amendment`
**Parent:** `weaver-spu-PRD`
**Editorial:** Per the Working Rules.

## 0. Authority and scope

**LORA-0.** This amendment implements [#473][epic] item 2's fixture mechanic.
The operator requested an SPU amendment before code on 2026-11-04.
The [organ audit][audit], merged in #474, identifies this gap in section 6,
group E. [#435][conversion] retains adapter conversion and target coverage.

Amend SPU Spec sections 1.2, 3, 4.1, 4.2, 5, 6, 9 and 10 as mapped below.
The grounds are SPU PRD sections 4.1, 4.2, 7, 13.3, 13.6 and 14.
These clauses authorize the SPU's fixture load and application mechanic after
merge. They do not claim that the mechanic exists at the source baseline.

| Clause | Destination | Addition |
| --- | --- | --- |
| LORA-1 | Spec 1.2 and 3 | One optional adapter input to SPU fixture admission |
| LORA-2 | Spec 3 and 9 | Pinned acquisition, identity checks and refusal accounting |
| LORA-3 | Spec 3, 4.1 and 5 | Backend ownership and complete adapter loading |
| LORA-4 | Spec 4.2 and 9 | Context attachment before the first forward |
| LORA-5 | Spec 3 and 4.1 | Release and failure cleanup |
| LORA-6 | Spec 6 | Fixture evidence, separate from production measurement |
| LORA-7 | Spec 1.2 and 10 | Mechanical tests and the real 30B application proofs |
| LORA-8 | Spec 10 | Qualification cells and the limit of a fixture pass |

The baseline is main at `aa863f5bb3cfcee2f0c444bd075283bf94ccec79`.
The dependency pin is `toddwbucy/llama-cpp-rs` at
`ecce255bcb14dd6d88f184cc8776c23a85afafeb`, as recorded by Cargo.lock.
PR #450 is unmerged evidence and supplies no implementation to this amendment.

The fixture holds one fixed adapter for one residency. The normal production
caller continues to request no adapter. No production declaration key, wire
member, role socket or adapter choice per request is added here. Those belong
to item 3, with the corresponding record and replay changes. Item 4 waits.
This boundary avoids a temporary public single-adapter binding before the
declared-set design is specified.

Two application proofs follow, in order, on the operator's word of 2026-11-08.
The first is Granite 4.2 30B, a dense transformer. The second is Nemotron 3
Nano 30B-A3B, a hybrid of Mamba-2, attention and expert layers. Each proof uses
a WeaverTrain adapter trained on its base. The operator selects that adapter.
The 4B fixture is set aside. It is not part of either proof.
This document supplies no download authority, fixture artifact or drift limit.

## 1. The fixture admission input

**LORA-1.** Add an optional adapter request to the SPU-owned admission mechanic.
Keep the existing base admission and the fixture admission on one code path.
The normal caller supplies absence. The SPU fixture driver supplies presence.
Other crates neither link this mechanic nor receive a new configuration field.

The base instruction retains its model binding, assigned devices, readout
election and effective parameters. The optional adapter request supplements
that instruction with exactly the four members below. It does not copy or
override those base values.

| Member | Meaning and validation |
| --- | --- |
| Artifact reference | One GGUF LoRA file. It must be named explicitly. No directory search, remote locator or conversion runs during admission. |
| Adapter SHA-256 | Digest of that file's complete bytes, expressed as 64 lowercase hexadecimal characters. It is not the source PEFT tree digest. |
| Expected base weights hash | The base's existing SPU Spec 3 BLAKE3 identity, expressed as 64 lowercase hexadecimal characters. It names the exact runtime artifact. |
| Scale | An explicit finite f32 multiplier passed to the backend: the declared scale, which the context the load opens is attached at. No omitted value receives a default. A generation may name another scale, which attaches in a context of its own (the adapter scale amendment, SCL-3). Zero is representable but cannot prove application. |

These are fixture input semantics, not a production serialization schema.
Absent adapter means base-only decode and no adapter acquisition or attachment.
A present incomplete request fails before admission. Invalid digest syntax or
non-finite scale also fails before admission. Do not replace presence with
absence after an error.

The expected base hash pins the runtime GGUF, including its tensor types.
It does not prove the adapter's training ancestry. The fixture's provenance
must link the training base, source adapter and converted runtime artifacts.
The operator chooses that fixture, and #435 records its conversion.

Each proof's runtime base is a bf16 GGUF converted from the pinned revision
of its training base. For the proofs, a quantized base is a different model.
It does not stand for the proof base, on the operator's word of 2026-11-08.
The converted adapter keeps the precision its source tensors were saved in.

That word scoped the proofs and nothing after them, on the operator's word of
2026-12-08: "that ruling was about our initial testing to make sure everything
works." Precision is the operator's choice from there on. It is declared with
the model, in the binding's `file-type` and `sha256` (`weaver-types-Spec`
section 2), on the operator's ruling of 2026-12-09. The suite's requirement is
reproducible output under the precision the declaration names, and no Spec
carries a rule about which precision an operator may choose. What an engine
can serve is its capability, as the native engine computes in BF16
(`weaver-spu-Spec` section 3.1.5). A quantized base still has another weights hash, so
a record names which one ran. The first agent stays at 16 bits for now, on the
operator's word of 2026-12-09: "for now we keep everything FP16 and once we
have that working we will look at creating a Q8 version of the same agent."

## 2. Acquisition and pre-load judgment

**LORA-2.** Extend the standing five-step admission sequence to the adapter.
The SPU opens and judges it as the same identity that reads the base model.
The adapter has the SPU PRD 7 ownership and access requirements: owned outside
the agent uid, readable by that uid and not writable by it.
The fixture driver cannot bypass these checks by loading through another uid.

Resolve and pin the adapter before loading. Retain the checked file owner
through every backend read. Hash and load through that same pinned file.
Do not hash one pathname target and later load a replacement at that name.
The existing base pinning and canonical BLAKE3 manifest rule stay intact.
The adapter SHA-256 does not replace or extend the base hash algorithm.

Read the GGUF metadata and tensor directory before device allocation.
Require an ordinary LoRA adapter for the resolved base architecture.
Reject malformed tensor pairs, unknown target names and incompatible shapes
that the header and tensor directories can already establish.
Reject adapter features the fixture mechanic does not implement.
In particular, token-triggered aLoRA and tensors silently skipped by the
backend are not qualified by an ordinary LoRA fixture.

Judge the assigned devices for the base, adapter allocations and working
headroom. Keep the existing device assignment and no-fallback rules.
Include adapter tensor storage in the preflight need. Retain the existing
staged headroom parameter, recording the supplied allowance and its basis.
An unmeasured adapter overhead remains a qualification gap, not a zero cost.
Use the current driver readings for room, not a stale reservation ledger.
Hash both pinned artifacts before device allocation, in the existing final
free admission stage. Compare the adapter digest and expected base identity.
Do not begin device loading when either identity differs.

The admission account identifies the failed artifact and stage. It includes
the process uid and gid under the existing SPU Spec 3 error-account rule.
No parser in admin or the coordinator loop acquires a second artifact-reading duty.

| Failure | SPU admission result |
| --- | --- |
| Missing adapter path | ArtifactUnresolvable, with the adapter path and lookup stage |
| Denied access, bad custody, unreadable or malformed bytes | ArtifactUnreadable, with the failing acquisition stage |
| Adapter digest differs from the requested artifact | ArtifactUnreadable, with an explicit digest-mismatch account |
| Expected base identity differs, or the backend cannot serve the declared pair | DeviceCannotAdmit, with the compatibility reason rather than a claim of insufficient memory |
| Base plus adapter and headroom cannot fit | DeviceCannotAdmit, with device capacity, free space and the complete need |
| Weight or adapter allocation fails after device work begins | DeviceCannotAdmit only after cleanup, with the backend's account |

These are the existing internal admission result mappings. No new lifecycle
wire case is added. The production caller is the declaration (adapter binding
amendment ADP-2), whose adapter table admission builds the request from, on this
path. The fixture records the detailed stage so that
the broad result is never presented as a more specific cause.

## 3. Backend load and ownership

**LORA-3.** The GGUF backend loads the base, then the requested adapter against
that resident base. Use the pinned backend's LoRA load operation.
The resident model owns the adapter handle and its verified identity.
It retains the declared scale with that identity. Each context attaches the adapter
at its own scale (the adapter scale amendment, SCL-3). A context can borrow this residency
but cannot outlive it or refer to an adapter from another model.
Preserve the converted adapter's rank and alpha semantics in the backend.
The fixture scale is a separate multiplier, not a replacement for alpha.

The pinned Rust wrapper exposes `LlamaModel::lora_adapter_init` and
`LlamaContext::lora_adapter_set`. Their existence is source evidence of an API,
not evidence that this fixture or every target tensor works.
The C backend checks architecture, target presence and tensor shape during
load. It also has paths that skip normalization tensors or select CPU buffers.
Therefore a successful handle alone does not satisfy this amendment.

The fixture elects the pinned backend's log callback as its placement observer.
In an isolated fixture process, install llama_log_set through llama-cpp-sys-2
before admission. Capture DEBUG and WARN records as well as the other levels.
Keep the capture alive for the isolated process's entire lifetime, including
model teardown and every in-flight callback. Do not replace it during the run.
The callback copies the supplied text and level. It calls no backend function
and cannot unwind across the C boundary. Run no unrelated load in that process.
The serving SPU installs the same capture at process start, keeping records only
inside a placement window and forwarding every line to its standard error
(adapter binding amendment ADP-2).

Preserve the raw callback records in the fixture report. Parse the pinned
llama_adapter_lora_init_impl records that map each target to its buffer type.
Require one placement observation for every requested target pair. Match each
target's buffer to the device that the backend's assignment record (LORA-7)
gives that target's layer. That device must be a member of the assigned set.
On a load over more than one device, each target's buffer also matches the device that
PAIR-3 of the device pair amendment gives that target's layer. Missing,
ambiguous or unmapped observations fail qualification, rather than implying
device placement from the absence of a warning.

The pinned warning includes "cannot use buft" and "fallback to CPU".
That warning fails the fixture even when the adapter load returns success.
The per-target DEBUG record also exposes the selected buffer. A changed backend
pin requires this observer to be requalified against its emitted records.
No production logging or measurement shape changes with this observer.

Account for every adapter tensor and the buffer placement it receives.
Every required pair must be loaded for a target the selected graph uses.
An ignored target, empty adapter or undeclared placement fallback fails the
fixture. Backend support for one matrix path proves no other target class.
The Mamba in_proj to ssm_in path remains a #435 measurement until exercised.
The pinned mamba-base.cpp routes ssm_in and ssm_out through build_lora_mm.
That source fact supports the trial. It does not establish the converted
fixture's tensor names, output change or accepted numerical agreement.

Confirm fixture admission only after the base and all adapter weights are
resident under the selected backend. Admission does not yet claim that a
decode context has the adapter attached. LORA-4 owns that separate fact.
With absence, preserve the existing base-only load and result.

Each proof base must resolve through the same family registry as normal
decode. Do not build a fixture-only family selector or hard-code a second
template. #481 registers the `granite` architecture under SPU Spec 5, with
its measured artifact facts. Any other proof base without a registry entry
needs those facts in its own implementation act, under SPU Spec 5.
This amendment asserts no new family support.

## 4. Context attachment and fixed residency

**LORA-4.** Attach the resident adapter with the declared scale when the GGUF
context is created. Attachment must succeed before any identity-prefix token
is decoded. Each context serves the generations at its scale and their
readouts. A base-only prefix followed by adapted generation
does not satisfy the rule. The session holds one context for each scale it uses,
the load's at the declared scale and at most one more, each attached once at its
scale before its first token (the adapter scale amendment, SCL-3). A context at
scale 0 attaches no adapter.

Preserve the adapter through generation, cancellation, flush and elision.
If an existing cache operation recreates its backend context, reattach at that
context's own scale before the first replayed token. It must not rebuild the
kept prefix with the base alone. The adapter and scale remain fixed until
release, for each context, not for the residency.

An attachment failure on the context the load opens is a decode-engine
failure. It produces no successful Open result and no fallback generation.
Follow the existing decode failure and owned-residency cleanup path. Do not add
a retry, second Open, adapter replacement or independent timeout. A later
context's failure is the typed refusal `ScaleCacheFailed` (SCL-3): that context
is closed, and the session stands.

| SPU position | Event | Required result |
| --- | --- | --- |
| Empty | Admit with no adapter | Existing base-only admission |
| Empty | Fixture admit with an adapter | Validate and load the pair, or refuse after complete cleanup |
| Resident, unopened | Open | Create context, attach adapter, then decode prefix |
| Resident, unopened | Attachment failure | No opened session, no prefix forward, existing failure cleanup |
| Open, at rest | Generate or re-feed permitted by the existing session | Use the same adapter, at the generation's scale |
| Open | Existing cancel, flush or elision | Preserve the adapter and the existing operation's ordering |
| Resident | Release | Destroy contexts and adapter resources before release completes |
| Any | Request to change adapter inside the residency | No such fixture operation or wire exchange exists. A request for another scale opens another context (SCL-3) and changes no context's attachment |

The pinned llama.cpp attachment is per context, not per sequence.
The Rust lora_adapter_set wrapper supplies exactly one adapter and replaces
the whole attached set. Its lora_adapter_remove wrapper ignores the supplied
handle and clears the entire set. Neither wrapper selects one member of a
larger set. This pass needs no remove call during a residency.
Item 3 must specify its use of the multi-adapter C API or a changed wrapper
before relying on a set. It cannot inherit this wrapper as a set manager.
This pass adds no batching across adapters and no scheduling policy.
The existing one-session and one-active-generation rules remain in force.
They are per residency, on the operator's ruling of 2026-12-09, "Serial rules
are per residency."

## 5. Release and failures

**LORA-5.** A loaded adapter belongs to the same residency as its base.
This pass elects model-owned cleanup. Stop serving and destroy every attached
context, the context of every scale the session used (the adapter scale amendment,
SCL-3). Discard the inert Rust adapter handle, then drop LlamaModel.
Its Drop calls llama_free_model. The C model destructor deletes its registered
adapters and releases their allocations with the base's other resources.
Complete release only after that destructor returns.
Do not add an independent llama_adapter_lora_free call in this pass.

A partial adapter load must leave no successful resident object or held
allocation on the refused residency's account. An error after context creation
must destroy that context before its model. A base-only retry inside the same
attempt would hide the failure and is forbidden.

LlamaLoraAdapter has neither a lifetime parameter nor a Drop implementation.
Dropping that Rust handle alone frees nothing. The SPU's ownership must make
the model outlive the handle and every attached context.
A successful C call is insufficient evidence for that Rust ownership claim.

The fixture records memory after backend initialization, after base load,
after adapter load and after full residency destruction. Pair an adapted
cycle with a base-only control using the same device and backend settings.
The final comparison is to the empty-residency baseline, since this release
frees the base too. Record driver caches and unrelated device activity
separately. Do not call an unexplained retained allocation a cleanup pass.
Fault-injection tests also require balanced owned-resource releases and
context-before-model destruction. Global device memory alone proves neither.

## 6. Fixture evidence and the production boundary

**LORA-6.** Write the fixture report outside the repository's tracked tree.
Give each attempt an identity and record these facts for both successful and
failed attempts. Mark unavailable observations absent, not zero.

| Evidence | Required content |
| --- | --- |
| Source and build | WeaverAgent commit, llama-cpp-rs pin, backend features, host, effective device assignment, the observed layer division and the visible CUDA device set |
| Artifact provenance | Training-base identity, runtime-base BLAKE3 identity, source adapter identity, conversion command and version, converted adapter SHA-256 |
| Adapter operation | Scale, stored alpha, target names, ranks, loaded tensor pairs, raw placement callback records, parsed per-target buffers, and attachment outcome |
| Exact input | Rendered input bytes, template and tokenizer identities, input token IDs and effective generation settings |
| Output and resources | Output token IDs and text, stop reason, elapsed load and decode times, and measured allocation or peak-memory evidence |
| Numerical trace | Per arm and per entry, for each retained step: the token ID, and the entropy and the drawn token's surprisal as IEEE 754 binary32 bit patterns (eight hex digits). Both are computed as Spec section 6 states: from the step's logits over the full vocabulary, before temperature and every sampling transform, in f32, in the log-sum-exp-stable form. The drawn stop carries no step. The termination is recorded with the steps. A repeat within one deployment compares bit for bit. A reference from another deployment (the Python stack) compares by token identity only |
| Refusal and cleanup | Failed stage, typed result, backend detail and release observations, including partial-load and attach failures |
| Comparison | Base-only and adapted outputs, the Python reference, conversion and backend differences, and the operator's drift ruling if one exists |

The report must distinguish loaded, attached, output changed and accepted
Python/SPU agreement. None implies the next. With drift still open, report
the measurements and label agreement unruled. Do not invent a tolerance or
report a parity pass because the strings happen to look similar.

No production model.measurement or Open evidence shape changes in this pass.
The Open measurement's closed shape carries no adapter member in this pass. Replay
identity and its comparisons also assume the existing base identity. Item 3 must amend
these consumers together before a production adapter binding is admitted.
This separation leaves the trace-floor question open while retaining the
fixture evidence needed to judge the mechanic.

## 7. Instruments and the 30B proofs

**LORA-7.** The implementation supplies the following instruments inside the
SPU's existing test surface. A fake backend can prove ordering and refusal,
but cannot stand for the real adapter application proof.

| Claim | Instrument | Deliberate change that must fail |
| --- | --- | --- |
| Absence is base-only | Compare the existing path with absent adapter input and count adapter operations | Acquire or attach any adapter under absence |
| Identity and custody | Wrong digest, wrong base, denied uid, writable or agent-owned artifact, and pathname-replacement fixtures | Skip a check or reopen an unchecked pathname |
| Cheap checks precede loading | A recording driver with input that fails before allocation | Allocate before the identity and compatibility judgments |
| Complete loading and placement | Pair, shape, target and skipped-feature fixtures plus the callback observer. Force CPU fallback while load succeeds and require fixture failure. Also exercise missing placement records | Accept the recorded CPU fallback, infer a missing placement or ignore a requested tensor |
| Attachment precedes prefix | Backend call order plus an injected attachment failure, for the load's context and for a context another scale makes | Decode any prefix token before attachment or continue after failure |
| Residency remains fixed | Exercise generation, cancel, flush and elision, including any context recreation, on each context | Lose or change the adapter or a context's scale while rebuilding kept tokens |
| One context per scale | The adapter scale amendment's SCL-6 rows: generations at two scales make two contexts, each attached once at its scale, scale 0 attaches nothing, a third scale refuses, and release closes every context before the adapter and the model | Set a scale again on a live context, share a context between scales, or let a context outlive the adapter |
| Cleanup | Inject failures during adapter allocation and context attachment, then inspect owned-resource release | Leak a resource, double-free or complete release early |
| Real 30B application | Fixed base, fixture, input and settings, comparing base-only and adapted output, once for each proof base | Omit adapter attachment or disable a target contribution used by the proof |
| Production boundary | Parser and normal admission tests, plus a caller census | Admit an adapter through an unamended declaration or production call |

The real proof uses an operator-selected fixture trained on the same base.
It must change at least one output token on a pinned input under the declared
settings. The base-only control must be repeatable under those settings.
A logit difference alone is useful evidence but does not satisfy #473's
output-change requirement.

The perturbation that removes attachment must make the application assertion
fail. Do not merely assert that a handle exists or that a load log was emitted.
Name the target classes exercised by the fixture. The Granite proof exercises
dense attention and MLP projections only. Do not claim Mamba or expert
coverage from it, and do not extend it to the Nemotron family. The proofs
run under the backend's layer split. No result extends to row or tensor
split.

At bf16, neither 30B base fits on one 48 GB device. Each proof runs on its
assigned device pair under the GGUF backend's layer split. From the LORA-3
callback capture, the fixture records the pinned backend's assignment record
for every repeating layer and for the output layer, which the backend counts
as layer n_layer. It also records the per-layer KV cache records. These are
assignments, not per-tensor placements. Each adapter tensor's buffer comes
from the LORA-3 per-target records. The pinned backend keeps the input layer,
token_embd, in host memory under every assignment and emits no assignment
record for it. The fixture records that fact. It does not report the input
layer as resident on the pair.

PAIR-3 of the device pair amendment fixes how a pair divides the layers. The fixture
records the division as observed. The base-only control and the adapted run must show
the same division. A run whose division differs from its control's fails the comparison.

Run the Python comparison with matched input tokens and recorded settings.
Record unavoidable differences, including conversion and backend arithmetic.
The operator decides whether the measured drift is acceptable.
A successful load or changed output does not settle that decision.

The accelerator fixture is an explicit test, separate from the ordinary
hardware-free suite. A missing artifact, backend or device is not a pass.
When the operator requests the fixture run, missing prerequisites must fail
the run with their names. No test downloads or trains its own fixture.

## 8. Open cells and release limits

**LORA-8.** These cells remain open. They do not authorize substitutes.

| Cell | Evidence or ruling that closes it |
| --- | --- |
| Proof adapter source | Operator selects the WeaverTrain adapter for each proof base, then pins its provenance and digests |
| Accepted Python/SPU drift | Operator names the comparison and tolerance after reading the pinned base-only and adapted measurements |
| Mamba and expert target support | The Nemotron proof's #435 conversion and application evidence for each relevant target class, including in_proj to ssm_in where present |
| 30B resource need | Actual base, adapter, context and per-device measurements on the assigned pair, including adapter allocation and transient peak use, host memory for the input layer, and the per-device share the backend's division places, which the admission's even-share judgment does not model |
| Missing proof family facts | Each proof base's metadata, tokenizer, template, renderer and stop behavior verified for its registry entry, with the scale metadata its architecture carries, present and nonzero |
| Declared device placement | The separate placement amendment's merged policy for a device pair, followed by its implementation |
| Production adapter serving | Item 3's merged binding, request selection, role contracts, evidence and replay amendments, followed by their implementation |

The trace-floor ruling remains with the operator under item 1.
It is not a prerequisite for the external fixture report and is not answered
by producing one. No result here qualifies the full R0 composition or its kit.

## 9. Source and consumer index

These locations were read at the baseline in section 0. They locate the work
and are not claims that the new mechanic has already been implemented.

| Source | Relevant fact |
| --- | --- |
| SPU PRD 4.1, 4.2 and 7 | Admission order, release ownership and artifact custody |
| SPU Spec 3 and residency.rs | Existing hash, room judgment, admission results and resident ownership |
| decoder/gguf.rs | ResidentModel loads the base, and GgufEngine::open creates its context |
| placement.rs::OpenedSession::open | Session creation precedes prefix decode and Open evidence |
| SPU Spec 5 | Family resolution and capability declarations |
| SPU Spec 6 and main.rs::render_measurement | Production model measurement ownership |
| SPU Spec 9 | Lifecycle result mappings and decode failure behavior |
| Pinned model.rs::lora_adapter_init and context.rs::lora_adapter_set | Separate load and one-adapter set replacement operations |
| Pinned context.rs::lora_adapter_remove | Clears the entire set, not only its handle argument |
| Pinned LlamaModel::drop and llama-model.cpp::~llama_model | Model drop releases registered adapters, the mechanism elected by LORA-5 |
| Pinned llama-adapter.cpp and llama.h | Metadata and tensor checks, skipped tensor path, buffer placement and model-owned adapter lifetime |
| Pinned llama-impl.h, llama-impl.cpp and llama_log_set | DEBUG and WARN delivery to the fixture's placement observer |
| Pinned models/mamba-base.cpp::build_mamba2_layer | LoRA graph paths for ssm_in and ssm_out, separate from conversion proof |
| Pinned models/granite.cpp and convert_hf_to_gguf.py::GraniteModel | The attention scale is read from GGUF metadata, written from the source config's attention multiplier. An absent or zero key falls back silently to 1/sqrt(head dimension) (granite.cpp:125) |

Production identity consumers held for item 3 are listed below. The source
paths are under crates/. Their inclusion records the boundary that prevents
the fixture from being presented as production adapter support.

| Path and site | Later amendment responsibility |
| --- | --- |
| weaver-types/src/config.rs::DecoderInstruction and SpuInstruction | Declared set and role selection representation |
| weaver-spu/src/artifact.rs::weights_hash and residency.rs | Preserve base identity while identifying each adapter |
| weaver-spu/src/placement.rs::open_evidence | Adapter identity in successful Open evidence |
| weaver-spu/src/main.rs::render_measurement | Actual adapter identity for each request, including base-only |
| weaver-coordinator/src/open_evidence.rs | Closed Open measurement validation |
| weaver-coordinator/src/replay.rs::measurement_members and compare | Replay source identity and comparison of the actual adapter |
| weaver-diagnostic/src/event.rs::ReplayIdentity | Diagnostic identity carrier |
| weaver-state/src/preload_door.rs | Projection of model measurement identity for replay |

The merged [SPU placement amendment][placement] defines SPU-OPEN's closed
measurement. It must change with those item 3 consumers, not by silently
adding an extra member from this fixture.

[epic]: https://github.com/toddwbucy/WeaverAgent/issues/473
[conversion]: https://github.com/toddwbucy/WeaverAgent/issues/435
[audit]: https://github.com/toddwbucy/WeaverAgent/blob/ff9ee580688327e0417eb40494fad0d4fb40caaf/docs/project/primitives-organ-audit-2026-11-04.md
[placement]: ../state-management/weaver-spu-Spec-amendment.md
