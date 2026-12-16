# State management Spec 02 - STE100 protocol, classifier and input check

**Status:** MERGED.

**Landing PR:** #441

**Version:** 0.21 **Date filed:** 2026-10-21 **Document ID:** state-management-spec-02
**Parent:** state-management-primitives-PRD

## 0. What this document is

This Spec serves CLASS-1 through CLASS-10, GATE-1, READ-3, the protocol part of PROMPT-2
and PROMPT-3, and their FLOW-8, COST-4 and COST-5 obligations. Read it with the
[PRD][prd], [foundation][foundation] and [October 18 rulings][rulings]. It uses the
foundation's TEMPLATE-CHECK port. TYPES-CLASSIFIER, HARNESS-CLASSIFY and the separate
STE100 contract are retired with the classifier. The owning additions are in the types,
harness and internal amendments. The system prompt's text is a separate owed document.

The code baseline is 2eb5c5a2e47f89309631327ff121393d393be85c. On that baseline,
`weaver-spu/src/bin/classify.rs` serves ModernBERT label scores through one
SOCK_SEQPACKET descriptor. It cannot emit these bindings. R10 keeps that duty, its
LabelDirective/LabelAnswer/LabelRefusal types, its optional presence, and its existing
consumers. This Spec added a separate STE100 duty, now retired (below). It never
converted a score into a conformance verdict. The gate continues to relay content
unread.

Every replacement in this document applies at the foundation's qualified code cutover.
Until then its previous serving contract remains applicable under
[FOUNDATION-TRANSITION][transition]. This applies also to each amendment in section 8
when placed in its owning document. A document merge alone neither activates the new
classifier nor retires the working seeding path.

**The model-based binder is replaced for now** by the plain lookup of
`state-management-spec-15` (VB-LOOKUP), on the operator's word of 2026-12-14 that the
classifier adapter "can be out for now ... for now, we're going to rely on STE and some
static rules". The scheme of section 1 stands, and Spec 15 section 2 maps its verb
entries and `technical_names` into its vocabulary table field by field. A classification
adapter may return later, in its own Spec. **The `state-management.ste100` election,
its checker and the classifier this Spec specifies are retired in the documents**
(Spec 15 section 11): the owning amendments name no election, and a declaration that
names one refuses. The code that carries them retires in the code act of Spec 15's
step 3. Each clause below that rests on the classifier, its binding, its input check or
its repair is retired in place, keeping its ID with one sentence. The scheme and the
clauses that need no classifier stand.

## 1. Ownership and the scheme

**PROTOCOL-OWNER.** Retired with the `weaver-spu-ste100` checker bin: no SPU duty
classifies, and the lookup of `state-management-spec-15` section 5 (VB-LOOKUP) stands
in its place (that Spec's section 11). [CLASS-1, CLASS-2, CLASS-4]

**SCHEME.** Use one immutable UTF-8 JSON artifact, `ste100-scheme.json`, provisioned as
a judged regular file in admin's config root with the root/group/mode checks of admin
Spec 9. It contains the fields below, rejects unknown or duplicate keys at every depth,
and carries no self-hash. Its exact bytes, including final whitespace, hash to the
lowercase 64-hex SHA-256 in flow.scheme.artifact-sha256. scheme_id is `ste100:` followed
by that digest. The declaration's ordered verbs must equal the artifact's keys in order.
No runtime ask extends this dictionary. Reason: the store, the vocabulary table of
`state-management-spec-15` section 2 and the templates must agree on one language
instance. [CLASS-1, CLASS-2, STORE-2, STORE-8]

| Artifact field | Type and meaning |
| --- | --- |
| format | Literal ste100-scheme/1 |
| reference | {edition:String, document_sha256:Digest, rule_ids:Vec<String>, dictionary_sha256:Digest}, all nonempty and unique where listed |
| grammar | {format:String, bytes_base64:String, sha256:Digest}, the executable grammar of the pinned rules, which PARSER ran until it retired |
| verbs | Ordered Vec<{key:String, forms:Vec<String>, sense:String, authority:RuleReference}>, unique keys and unambiguous forms |
| technical_names | Vec<{text:String, authority:RuleReference}>, exact source spellings |
| conditions | {format:String, bytes_base64:String, sha256:Digest}, the grammar for conditions and step references |
| recall_keys | Nonempty unique subset of verbs.key, all with the same noun-history action |
| qualification | {report_sha256:Digest, corpus_sha256:Digest, checker_abi:String}, identifies the separately reviewed qualification record |

Digest means lowercase 64-hex SHA-256. RuleReference is {rule_id:String,
disposition:String}, with disposition approved_word or technical_use. The grammar and
condition blobs decode canonically and match their digests. The record identifies the
normative material that the scheme encodes. It is not a copy of the
standard hidden in a prose claim. The final dictionary, rule compiler and normative
corpus are owed as O02-1. No verb in the old draft's illustrative list is presumed
approved. A synthetic `fixture-read/1` artifact remains test-only. [CLASS-1, CLASS-2,
CLASS-7]

**THESAURUS.** Add an elective sibling artifact, `ste100-thesaurus.json`, under SCHEME's
artifact rules: UTF-8 JSON, unknown or duplicate keys refused at every depth, no
self-hash, and exact bytes that hash to the lowercase 64-hex SHA-256 in
state-management.flow.thesaurus.artifact-sha256. For each word the scheme does not
approve and the program's text uses, it holds the senses in which that word is written
in approved words, and one tag per entry, splice or offer. It names the scheme_id it was
built against, and load refuses a thesaurus whose scheme_id is not the bound scheme's.
It is built deterministically from its source, the thesaurus of record, and records that
source and its sha256 beside its own sha256. The source is `ste/thesaurus.toml` of
toddwbucy/WeaverTrain at ab63a918b569e5b8673dc2e78e66575ee9df1bd7, sha256
022df3d809593696766893bf95f915229628497b89ef571dbc997ac8585224da. Work on the thesaurus,
the verb list and the nouns stays in this repository until it is settled. A tag changes
only by a ruling, as a new version. No runtime ask extends this artifact. With no
state-management.flow.thesaurus, no thesaurus is held and the outbound sort makes no
lookup change. Reason: one verb artifact serves every judge, and a thesaurus change must
not relabel the scheme or any filing. This is the operator's ruling of 2026-11-01
(ruling B), with the rulings of 2026-11-02 on #437 (C1 and its correction). [CLASS-2,
STORE-2, OUT-1]

| Artifact field | Type and meaning |
| --- | --- |
| format | Literal ste100-thesaurus/1 |
| scheme_id | The scheme_id the artifact was built against, `ste100:` followed by the scheme digest |
| source | {repository:String, commit:String, path:String, sha256:Digest}, the thesaurus of record it was built from and the SHA-256 of that file's exact bytes |
| entries | Ordered Vec<{word:String, tag:String, senses:Vec<{sense:String, use:Vec<String>}>}>, unique words, each sense and use nonempty, tag splice or offer |

An entry tagged splice has exactly one sense with exactly one use. Any other entry is
offer. Which entries are splice, and how the loop acts on the tag, belong to the
thesaurus's rulings and the loop's workflow document. [CLASS-2, OUT-1]

**CUSTODY.** Admin reads the scheme once during inventory, verifies its digest and
closed dictionary against the bound declaration, and carries the exact bytes in
`EnterBinding::Serving.ste100_scheme`. The harness never opens agent.toml or this root
file. Admin and the harness retain the same artifact identity. Rebinding the same dump
cannot change its scheme, as ADMIN-REBIND requires. The configuration has no prompt
field. Reason: repeating a path lookup after inventory would allow a different scheme
to serve the checked declaration. [TAP-2, CLASS-2, PERSIST-3, PERSIST-7]

With the governing tables held in state (weaver-state STATE-GOVERNING), inventory reads
the scheme and, where elected, the thesaurus from the selected save point's files under
PERSIST-FORMAT, not from admin's config root. It verifies each digest against the bound
declaration as above and carries the exact bytes at enter, the thesaurus in its own
field. The root files ste100-scheme.json and ste100-thesaurus.json are the seed and
install sources only. Load neither reseeds nor overwrites state. This is the operator's
ruling of 2026-11-02 on #437 (C3 and Q8). [TAP-2, PERSIST-3, STORE-2]

The enter carrier retains the floor's MAX_ENVELOPE_BYTES bound, currently 64 KiB for the
complete lifecycle envelope. Admin's existing send_with_sink checks the fully serialized
envelope, including the escaped scheme text, before sendmsg. An over-bound envelope uses
ChannelFault::Truncated and follows the existing DescriptorsUnusable enter-send refusal
and rollback, with pre-load diagnostic enter_frame_too_large. No model input is
admitted. Qualification must fit the complete declared scheme and thesaurus in the
enter. An artifact that needs a larger enter requires a separately reviewed transport
amendment, never silent truncation or a worker path lookup. [CLASS-8, FLOW-3,
PERSIST-6, SEAM-2]

The scheme-load pass certifies byte identity and the fixed vocabulary under the
recorded qualification. It does not certify safety, truth, or unseen model accuracy.
Root custody makes the qualification reference an operator attestation. A hash alone
is not a conformance proof. [CLASS-4, CLASS-7, PROMPT-2]

**DECLARATION.** Retired with the `state-management.ste100` election, which a
declaration naming it refuses (`state-management-spec-15` section 11). Its
`decision-wait` is now a member of `[state-management]` itself, with the same value and
no default, on the planning seat's ruling of 2026-12-16, and its repair cap and the
gate wait retire with classifier repair. [CLASS-2, CLASS-8]

**MANIFEST-LOCATOR.** Retired with the checker's model artifact: no span-binder
manifest is located, acquired or admitted, since the lookup of
`state-management-spec-15` section 5 (VB-LOOKUP) runs no model. [CLASS-2, CLASS-7]

## 2. Parsing and the model's narrow job

**PARSER.** Retired with the checker: no grammar is applied to a Text block and no
block is reported as not STE100. The lookup of `state-management-spec-15` section 5
(VB-LOOKUP) finds the verb and noun pairs of the text a loop's `lookup` ask hands it.
[CLASS-1, CLASS-2]

**MODEL.** Retired with the checker: no span-labeling model runs, since finding the pair
is a lookup and not a model's judgment (`state-management-spec-15` section 5,
VB-LOOKUP). [CLASS-2, CLASS-6, CLASS-7]

**BINDING.** Retired with the checker, whose output it defined: the pairs the lookup
finds are recorded as `match` records (`state-management-spec-15` section 1,
VB-MATCH). The scheme's step-reference grammar stays in SCHEME's `conditions`.
[STORE-2, STORE-3, CLASS-2]

**CAPACITY.** Retired with the checker: no model capacity bounds a check. The lookup's
per-turn bounds are `state-management-spec-15` section 7's (VB-BUDGET). [CLASS-2,
CLASS-8]

## 3. The SPU seam and its states

**CHANNEL.** Retired with the `weaver-spu-ste100` checker bin, whose transport it was
(`state-management-spec-15` section 11). [CLASS-2, SEAM-2]

**PORT.** Retired with the checker: the harness holds no STE100 port, and the lookup's
asks and answers are the loop seam's (`state-management-spec-15` section 1, VB-LOOP).
[CLASS-4, CLASS-8]

**PORT-SERIALIZATION.** Retired with PORT: no classifier request is queued or submitted
(`state-management-spec-15` section 5, VB-LOOKUP). [CLASS-4, CLASS-8]

## 4. Harness templates and seed certification

**TEMPLATES.** The compiled harness inventory is the only template source. The scheme
contains grammar and lexical classes, never a second inventory. Each entry is
TemplateSpec {template_id:String, kind:String, parts:Vec<TemplatePart>}. TemplatePart is
externally tagged literal:String or slot:{name:String, class:SlotClass}. The slot
classes are technical_name and step_id. The former is one of the scheme's
technical_names and the latter is the scheme's step-reference token class.
LOOKUP-OFFER adds thesaurus_offer only for its offer template. Arbitrary noun spans and
arbitrary strings are not substitution classes. Long held content uses the store's
HeldMaterial contribution. Reason: accepting a source sentence does not prove that
concatenating it into a different sentence conforms. [CLASS-2, FLOW-8, SORT-4, PLAN-2]

No checker certifies templates, since the classifier is retired
(`state-management-spec-15` section 0). The harness sends no template to a checker and
serves without a TemplateCertificate. The load tuple records the inventory's digest, and
the inventory bytes are serialized in the load tuple so replay can recover them. This
holds the operator's ruling of 2026-11-02 on #437 (Q7) for every agent. [CLASS-2,
FLOW-3, FLOW-8]

Runtime TemplateExpansion is private and constructed only from a registered ID and
typed TechnicalName or StepId values. Each expansion is checked structurally, by
template ID, slot classes and the metadata of INSTRUCTION-METADATA, before it reaches
the argument. Invalid substitutions or unknown IDs refuse the operation before
authoring, with refusal evidence. The harness emits each expansion's own event before
its text reaches the argument. An expansion that fails its structural check records
state_template_rejected and fails that operation, never component halt. This check
does not prove arbitrary substitution, safety, step authorization or model accuracy.
Removing the typed-value constructor or the structural check must make its acceptance
test fail. [FLOW-8, CLASS-2, CLASS-8]

**INSTRUCTION-METADATA.** loop.instruction has one trace-owned shape,
LoopInstructionRecord {template_id:String,message:Message,
instruction:LoopInstructionMeta}. message is role user with exactly one complete Text
block from a checked expansion. instruction is externally tagged by the closed
variants below. TEMPLATES checks it structurally. References remain metadata. Only
LOOKUP-OFFER permits its checked sentence and held entry to appear as the typed
thesaurus_offer slot. SourceContext and StatementEffect remain null when that Text is
filed. The metadata is
retained on the trace, with any required plan/pair references held by their own typed
records. Reason: every loop instruction must have its own trace record and a declared
purpose before it affects a decision. [FLOW-8, CLASS-9, PLAN-4, STRAT-2]

| Variant | Exact metadata | Valid authoring condition |
| --- | --- | --- |
| offer | matched:ThesaurusMatch | Current outbound lookup match on an offer-tagged held entry, under LOOKUP-OFFER |
| retry | retry_of:CallId, attempt:DecimalU64 | Filed terminal from Spec 05 RETRY, same-session identity and positive attempt |
| plan_proposal | plan:PlanRef, authorization:SourceBlockId | Current authorized plan and exact operator source, no previous lock |
| step | plan:PlanRef, step_id:StepId, instruction:StatementRef, span:SpanRef | Filed activation and exact held instruction of the active step |
| review | setup:ReviewSetupRef, work:WorkRef | Matching held plan/setup identity and immutable work reference |
| compact | reservation:SpanRef, through:SourcePosition | Closed reservation and committed frontier, no trigger or summary decision implied |
| wind_down | Empty object | Existing lifecycle wind-down phase |

Only wind_down permits an absent turn. Other variants require the current open external
turn. No instruction opens a turn by itself. The restatement variant is retired with
classifier repair, on the planning seat's ruling of 2026-12-16: where the adapter cannot
put a text into STE it answers `untranslated` to the loop, which chooses what follows
(`state-management-spec-15` section 1, VB-LOOP). The variant chooses its template
family under TEMPLATES. Review and step use the referenced step ID for the typed slot.
Compaction chooses the fixed system or task reservation template, never arbitrary
source content as a slot. Metadata mismatches refuse the operation
before authoring and emit RefusalRecord::Instruction
{template_id:String,case:InstructionRefusal,detail:String}. InstructionRefusal is
invalid_template, invalid_context, stale_source or wrong_turn. This uses the existing
refusal kind, with seam instruction. The operation stops with that refusal. It does not
latch component failure or create a language-defect result. They never grant a model
pass. These are structural provenance checks. The caller chooses the instruction and
invocation time. No variant grants a strategy or starts a pass. [FLOW-8, CLASS-2,
PLAN-2, PLAN-4, STRAT-2]

A closed-enum codec fixture enumerates every variant, its required fields, null refusals
and turn rule. Runtime fixtures substitute a stale source, wrong step, foreign seed and
report-shaped model text. Removing the private constructor or reference/turn check must
fail the respective fixture. This is a representation and authority pass, not production
certification of the template words. [FLOW-8, CLASS-2, PLAN-5]

**LOOKUP-OFFER.** The outbound sort can request an offer from a lookup match against
the loaded thesaurus. It requires no rejected block. Use the named offer variant. Retry
keeps its tool-terminal condition. Reason: an offer rests on the lookup match alone.
This implements ruling B (#433) and the operator's ruling of 2026-11-02 on #437,
comment 6586494090. [OUT-1, FLOW-8]

The harness constructs a private LookupMatch from the current effective Text block and
the exact loaded governing artifacts. Its public description is TYPES-LOOKUP's
ThesaurusMatch. The source is a recorded model Text block in the current external turn.
previous_change identifies that block's current recorded Y version under
OUTBOUND-CHANGE. sentence_span contains word_span. Both are nonempty half-open UTF-8
byte spans in that version's decoded text. The lookup supplies the word match under the
workflow's position and word-form rules. It reads the matched entry from the thesaurus
whose digest and scheme identity were checked at enter. A noun entry never disables the
verb or -ing check for a word used as a verb (#433, comment 6581195193). The workflow
chooses when to look up, which valid match to offer, and whether to use a later
re-emission.

An offer requires tag offer. Its private OfferMaterial holds that match, the exact
sentence slice, and every sense and use of that entry in artifact order. No caller
supplies replacement prose or adds a sense. A serialized ThesaurusMatch or OfferMaterial
is evidence, never a grant. Recheck the source version, run, turn and loaded artifact
before authoring. A changed version is stale_source, a foreign turn is wrong_turn, and
an absent or wrong-tagged entry is invalid_context. Use the
existing instruction refusal and authoring rules. A refused offer grants no model pass.

Add one compiled template, template_id thesaurus-offer/1 and kind offer. Its parts are
the literal below, one LF, and the sole slot named material of class thesaurus_offer.
Render the slot as TYPES-CANONICAL JSON for TYPES-LOOKUP's OfferMaterial. The exact
sentence is data copied from the checked source version. The senses are data copied
from the held entry. This is the only source-text substitution this clause permits.

```text
Use the applicable meaning from the entry below.
Write the sentence again. Keep its meaning and literals unchanged.
```

Record this template in the full compiled inventory and its digest at load. Check the
exact template, slot class, material and metadata structurally under TEMPLATES. The
message remains one user Text block,
and instruction.matched must equal material.matched. No scheme extension is made.

Author loop.instruction with the source model event as causal_parent before placing
the expansion or starting its model pass. Keep the current external turn. The model's
re-emission is an ordinary recorded message.assistant under its own source identity.
Retain its generation accounting and attempted-call evidence. No tool is dispatched.
The loop's shape strikes, retry placement and numeric offer cap are elected by the
workflow.

The single-use offer grant binds its Recorded instruction to one AppendAndGenerate
transaction before that transaction starts. Retain that private binding through the
response's own Recorded receipt. Author the resulting message.assistant with
causal_parent equal to that instruction's sequence. Only that transaction's completed
response can produce the private offer result. TYPES-EMISSION-CHANGE's
method.offer.reemission names its exact recorded source. Neither a shared turn nor
caller-supplied source IDs prove this binding.

The offer's generation is subordinate to the original answer generation. It has no
independently releasable EffectiveEmission, client answer or answer contribution.
Its text reaches the effective answer only through an emission.change recorded on
the original block under OUTBOUND-CHANGE. Its ordinary recorded model context grants
no separate answer append or gate send. Keep the original generation's source and
finish for Y. For DECISION-BARRIER's answer decision and turn closure, the current
answer generation remains that original generation, never the last offer response.
The turn can answer only with that generation's Y after its required dispositions.
An unused offer does not close the turn or make its re-emission a fallback answer.

Before the first offer, require a positive u32 offer_pass_cap elected by the workflow
for the external turn. The workflow supplies it to the private turn owner. Fix it for
that whole turn, across all original emissions, blocks, matches, retries and offers.
There is no default. The workflow must name the measurement of yield and cost per
additional offer pass that elects the value. The private offer owner reserves one
allowance before authoring loop.instruction. It refuses if no cap is elected or consumed
plus reserved allowances reach the cap. Use RefusalRecord::Instruction with template_id
thesaurus-offer/1, case invalid_context, and detail naming the cap, consumed count and
reservations. No instruction or decode follows that refusal. A recorded instruction
consumes its reservation once, before granting a pass. Writer pressure retains the
reservation without charging again. A refused or cancelled instruction with no recorder
admission releases its reservation and grants no pass. An admitted instruction keeps its
reservation until accounted for. Consumed allowances are never refunded, including
unused or malformed responses and cancellation before decode. New matches and new answer
generations cannot reset the count. Stop and teardown keep their existing permissions. A
late Recorded instruction consumes its reserved allowance but grants no continuation.
MAX_TOOL_ROUNDS does not supply this bound.

**OUTBOUND-CHANGE.** A change to Y uses the exact EmissionChangeRecord of
TYPES-EMISSION-CHANGE and TRACE-EMISSION-CHANGE. This defines O02-6 for lookup splices
and offers. The record holds the
original model source, the previous change, the changed span, both texts, the lookup
match and the method's evidence. The trace keeps all model emissions unchanged.
The harness records the change before using the new Y at the gate or in an argument.
This implements ruling A (#432) and #437, comment 6586494090, on 2026-11-02.
[OUT-1, CLASS-10, FLOW-3, FLOW-8]

Reconstruct one block's current Y from its original decoded Text and its recorded
change chain. previous_change is null for its first change. Otherwise it names the
last emission.change sequence for that same original source. Apply each record's
span replacement to that version. Offsets name UTF-8 bytes in the preceding version,
not the original bytes after an earlier edit changes length. Keep other blocks and
the LF separators of OUTPUT-UNIT unchanged. Refuse a stale head, overlapping pending
change or replaced text that differs from the exact slice. Do not branch the chain.

For splice, require a current lookup match on a splice-tagged entry with one sense
and one use. The span equals matched.word_span. The replacement is the deterministic
rendering of that use under the workflow's word-form rules. For offer, the span equals
matched.sentence_span. Require a recorded offer instruction with that exact match and
the private result of the decode transaction that consumed its grant. Require
method.offer.reemission to name that result's recorded message.assistant and original
Text index. Its envelope's causal_parent must equal method.offer.instruction.sequence.
An absent parent or a different instruction or response refuses invalid_context,
including a response from another offer in the same turn. replacement equals the exact
decoded reemission_span of that Text block. The primitive verifies these identities
and bytes. The workflow decides whether the result meets its checks.

An unused or malformed re-emission stays on the trace and creates no Y change. A
proposed change keeps the old Y until its record is Recorded. Writer pressure keeps
the same pending record under the existing authoring bound. A refusal, Stop, leave or
flow failure grants no changed output or new decode. Existing teardown accounts for
any admitted record. A late Recorded result during teardown grants no continuation.
This adds no filing, tool permission or time allowance. Pairing
model output with changes for training remains WeaverAnalysis's work under CLASS-10.

**SEED-CERTIFICATE.** The foundation's SeedCertificate fields remain unchanged. The
separately run qualification tool in WeaverAnalysis produces the certificate outside any
serving run, from the operator's review of all nine PROMPT-3 duties, never from an
input to a live store. No classifier checks the prompt (`state-management-spec-15`
section 0), so the certificate holds no bindings and a null checker artifact hash,
beside the prompt hash, scheme, review reference and complete duty IDs already required
by TYPES-PERSIST. This is the operator's ruling of 2026-11-02 on #437 (Q7), which now
holds for every seed. [PERSIST-5, PROMPT-2, PROMPT-3, CLASS-2, October 18 R9]

Add `verify_seed_certificate(prompt, prompt_digest, certificate, scheme,
checker_digest)` to the floor's state_flow validation module. checker_digest is an
optional Digest, and it is always absent. Admin and the member each compute
prompt_digest from the exact supplied UTF-8 bytes through their own hash
implementation. The floor validator compares that digest and the scheme identity,
requires the certificate's checker identity null and its bindings empty, and checks all
duty IDs once and a nonempty review_reference. TYPES-SEED carries the exact
ste100_scheme bytes and a null checker_artifact_sha256 to the member. Decode and
validate that scheme under SCHEME, including its byte digest, before using its verb
dictionary. Compare the request's scheme_id and the certificate's scheme_id with that
result. It returns VerifiedSeed, carrying the same absent checker identity, or the
foundation's seed_certificate_invalid. Admin runs it before the seed command, and the
member repeats the byte checks before insertion. Nothing is filed, so no binding is
used. Neither runs a model or treats a checksum as proof of language. The protected
certificate is an operator-provided attestation from the reviewed tool. Its pass is
structural and attributional. Semantic qualification remains the producer's duty, and
that producer and normative artifact are explicit cutover prerequisites. [PERSIST-5,
PROMPT-2]

## 5. Input at the harness frame path

**INPUT.** Keep credential admission in the gate and request parsing in the harness.
After parse_request and dialer judgment, before Ports is granted and before
turn.started, the harness checks the request's shape. The wire grammar remains
{text:String}, with any role member refused after cutover. That retires #76's live
system seeding line as part of the foundation, not in an earlier standalone act. Origin
is operator exactly when the gate-authenticated dialer UID equals the operator UID
carried at enter, otherwise external. JSON text cannot choose it. Reason: the gate owns
who may connect, not the meaning of a line. [GATE-1, TAP-1, PERSIST-5, PERSIST-7]

No input text is checked for STE100 conformance and none is refused for it, since the
classifier is retired (`state-management-spec-15` section 0). A well-formed request
mints AcceptedInput directly, with no classifier request and no gate wait. Every source
is declared, and that is the safety: the gate admits only a source some route names, and
the source's turns run the loop the operator laid for it (`state-management-spec-15`
section 1, VB-ROUTE and VB-LOOP). A loop puts gate input into STE where it asks a
`translate`. The operator-only rule of the ruling of 2026-11-02 on #437 (Q6) is lifted
on the planning seat's ruling of 2026-12-16, and VB-ROUTE and `state-management-spec-15`
section 7 replace it. [GATE-1, CLASS-4]

The foundation's input.offered is authored before parsing, with its exact original
frame. input_id is assigned on serialized intake, not arrival behind an active turn.
Gate input may not open another turn while an earlier turn or intake owns service.
[FLOW-3, CLASS-4, GATE-1, COST-4]

| Input state | Event | Action and next state |
| --- | --- | --- |
| HeldFrame | Earlier turn or intake still owns service | Remain queued |
| HeldFrame | Frame becomes eligible | Assign input_id, author input.offered, Offered |
| Offered | Shape/dialer refusal | Record refusal, send unnamed refused close, Idle |
| Offered | Admin section 3.0's current-position table requires NoResidency before parsing | INPUT-NO-RESIDENCY refusal, no turn, Idle after the refused close |
| Offered | input.offered recorded, shape and dialer accepted | Mint AcceptedInput, no turn or message.user yet |
| Offered or AcceptedInput | Quiesce or operator leave | Cancel this input operation, revoke any token, send unnamed stopped close |
| Offered | Component failure | Halt, no turn or model input, send unnamed stopped close if transport stands |
| AcceptedInput | Component failure | Halt and revoke token, no turn or model input |
| AcceptedInput | Engine consumes token | Author turn.started and message.user with causal_parent=input.offered sequence, consume token once |

A cancelled input never remints its revoked token. Reason: input intake and turn
authoring are different steps, and neither cancellation nor a nested cut may reuse the
input. [GATE-1, CLASS-8, FLOW-3, FLOW-4]

For shape rejection, the refused close is the following single line. It has neither run
nor turn.

```json
{"kind":"refused","reason":"The request is not well formed."}
```

Do not echo a large input in the close or add fields to the gate-world contract. The
sender already has that input. A halted intake uses {"kind":"stopped","reason":"The
agent stopped because state flow failed."}. Operator leave uses reason "The agent is
leaving." Both are unnamed when no turn opened. The gate merely relays the line.
[GATE-1, FLOW-4, FLOW-5]

**INPUT-NO-RESIDENCY.** Use this outcome only when weaver-admin-Spec section 3.0's
current-position table requires NoResidency for a dialer request: serving at rest
with the SPU dead, S2(Dead). SPU death alone does not select it. The leave positions
S4/S5 keep their Unloading refusal, including when the SPU is dead. Follow the
existing serialized intake: assign input_id and record input.offered with the exact
original frame. After that record, and before parsing, retain the lifecycle refusal
required by weaver-gate-world-contract section 5 and weaver-admin-Spec section 3(B).
This outcome precedes the input-shape check on that road. It does not read the
request's contents. An opened turn retains its own failure and cancellation duties.
This clause does not reinterpret those outcomes. [GATE-1, FLOW-3, CLASS-8]

Author one refusal with TYPES-WORLD-REQUEST's LifecycleAsk::WorldRequest and the
existing LifecycleRefusal::NoResidency. Its envelope uses the same run, no turn,
internal/runtime and subsystem harness, with causal_parent equal to this request's
input.offered sequence. Retain that original frame, gate exchange and author ticket
through trace pressure. Only after Recorded may the worker send the existing
unnamed close {"kind":"refused","reason":"no model is resident"} on that exchange.
No AcceptedInput, message.user, turn.started, filing, placement or generation is
granted. The required-send waits retain their applicable existing bounds. Partial
progress grants no renewed interval. A flow failure keeps HARNESS-HALT's precedence,
and cannot be reported as a successful lifecycle refusal. [GATE-1, FLOW-2, FLOW-3,
FLOW-4, CLASS-8]

This is a serving boundary refusal, not a shape rejection, so it uses the existing
world-contract sentence instead of the shape sentence above. After complete delivery
the next queued request can receive its own refusal while the run remains standing. No
second organ death is inferred from another request. [GATE-1, FLOW-3]

**REUSE.** AcceptedInput privately holds input_id and the exact UTF-8 text. Its
consumed message.user is Role::User with one Text block at content index zero, consumed
once. The resulting source key is the trace run/sequence/index, with input.offered
linked by causal_parent. The partition must still select an actual copy. A mismatch is a
harness contract failure, never permission to create a second feed. The classifier
result this clause reused is retired with the classifier (`state-management-spec-15`
section 0). [CLASS-4, FLOW-1, SEAM-2, GATE-1]

Operator plan updates arrive through the separate root management verb specified by 07,
not a fabricated gate role, and that Spec defines its own admin reply. A decode's tool
round returns to the model as it is. An external tool's return, or a named query's
answer marked `external`, is put into STE and looked up only where its `tools` row or
its query sets `translate_returns` (`state-management-spec-15` section 7, VB-TOOLS).
Every declared source is the safety (VB-ROUTE), and the tripwire holds a turn for a
person (`state-management-spec-15` section 6, VB-TRIPWIRE). A safety classifier is a
separate seam for its own Spec. [PLAN-6, STORE-2, CLASS-4, DEFER-4]

## 6. Model emission, repair and internal recall

**OUTPUT-UNIT.** Enumerate every Text block of each message.assistant in its original
content Vec, independent of partition paths. Its source is run, event sequence and that
original content index. Never renumber after removing tool blocks. ToolCall and
UnrecoveredCall are not Text. No Text block is checked, since the classifier is retired
(`state-management-spec-15` section 0), so DECISION-BARRIER has no check to wait for and
no repair begins. EffectiveEmission has empty statements, and its text joins the
generation's original Text blocks with a single LF, in original index order, after any
change recorded under EFFECTIVE-EMISSION. LOOKUP-OFFER's subordinate generation has no
independently releasable EffectiveEmission. Its selected text reaches the original
answer's Y only through OUTBOUND-CHANGE. This follows from the operator's ruling of
2026-11-01 (ruling C). [CLASS-2, CLASS-3, OUT-1, TAP-1]

**DECISION-BARRIER.** Do not dispatch an emitted tool request, start the next decode
round or close a successful answer until the receipts the pair contract requires before
dispatch have a recorded disposition. The generation is already in the argument. This
barrier does not wait for ordinary filings to finish. Use the loaded
`[state-management].decision_wait` while a required send/terminal receipt or an ordinary
placement measurement blocks progression. Arm it when that wait starts and disarm it
when the required disposition is recorded. It does not run while the decoder generates
or the gate executes a tool. Partial traffic, unrelated results and intermediate
receipts within one barrier never restart its deadline. Normal background filing has no
new age deadline. Reason: a blocked model must have a finite wait under CLASS-8. This
is delta C02-3, not a redefinition of cut_wait. [CLASS-8, CLASS-9, CLASS-6, PAIR-1]

**REPAIR.** Retired with classifier repair, on the planning seat's ruling of 2026-12-16:
no classifier reports a block as not STE100, so no RepairLedger, restatement or repair
cap stands. Where the adapter cannot put a text into STE it answers `untranslated` to
the loop, which chooses what follows (`state-management-spec-15` section 1, VB-LOOP).
[CLASS-9, CLASS-10]

**EMPTY-CORRECTION.** Retired with REPAIR, on the planning seat's ruling of 2026-12-16:
no correction is requested, so none can be empty (`state-management-spec-15` section 1,
VB-LOOP). [CLASS-9, CLASS-10]

**CANCELLED-CORRECTION.** Retired with REPAIR, on the planning seat's ruling of
2026-12-16: no correction pass exists to count at cancellation
(`state-management-spec-15` section 1, VB-LOOP). [CLASS-9, CLASS-10]

**EFFECTIVE-EMISSION.** After the generation, expose a private EffectiveEmission to the
caller. Its fields are source:SourcePosition, finish:weaver_types::Finish,
statements:Vec<StatementRef>, requests:Vec<PairStarted>, text:String and
attempted_call:bool. source and finish are the original generation's. requests contains
the pending model request records in Spec 05's dispatch order, not receipts or
permission to execute them. Review requests are never model records. statements is
empty and text is the joined Text of OUTPUT-UNIT. attempted_call is true if the original
parse found ToolCall or UnrecoveredCall. Physical argument Messages and trace events are
never edited. The eventual client answer uses the same text. The repair substitution
and RepairAccount this clause carried are retired with REPAIR. [CLASS-9, CLASS-10,
STORE-3, OUT-1]

EffectiveEmission is the act Y of OUT-1. The trace keeps the model's emission, e, and Y
never takes its place there. What leaves the gate and what the store files is Y. A
change to Y by the outbound sort is authored on the trace beside e before Y is used,
naming the source block, the changed span, the text replaced and the text that replaces
it. How the loop chooses a change belongs to the loop's workflow document.
OUTBOUND-CHANGE, TYPES-EMISSION-CHANGE and TRACE-EMISSION-CHANGE define the record
required by O02-6. This is the operator's ruling of 2026-11-01 (ruling A), confirmed on
2026-11-02 (#432). [OUT-1, CLASS-9, CLASS-10]

LOOKUP-OFFER preserves the original answer generation's source and finish. Its model
re-emissions are subordinate evidence, never independent answers. Only the original
generation's Y can be released as the answer after an offer.

**REPAIR-REFUSAL.** Retired with REPAIR, on the planning seat's ruling of 2026-12-16: no
repair cap exists to exhaust (`state-management-spec-15` section 1, VB-LOOP). [CLASS-9,
COST-5]

**TOOL-STATEMENT.** Keep Message and ToolCall unchanged. The STE100 request statement
that an accepted Binding in the preceding Text block supplied is retired with the
classifier (`state-management-spec-15` section 0). A recovered ToolCall supplies the
name and executable arguments of its send, and Spec 05 owns the typed pair record, the
copied call payload and its result. Do not dispatch without the pair contract's filing
acknowledgment. A decode's tool round reaches the gate's shell and its return goes back
to the model as it is. An external tool's return is put into STE and looked up only
where its `tools` row sets `translate_returns` (`state-management-spec-15` section 7,
VB-TOOLS). An UnrecoveredCall never acquires a successful send by inference, and its
visible refusal leaves the agent available to the user. The empty tool set of the
ruling of 2026-11-02 on #437 (Q7) is lifted on the planning seat's ruling of 2026-12-16,
and VB-ROUTE and `state-management-spec-15` section 7 replace it. [CLASS-3, STORE-2,
PAIR-1, PAIR-3]

**RECALL.** No classifier Binding exists, so no model-output statement requests the
noun-history action by a recall key (`state-management-spec-15` section 11). The read
itself stands. `weaver-internal::recall::query(subject)` is a pure constructor
returning a borrowed RecallQuery or EmptySubject. It is not a new `sh` tool-set entry
or a new gate tool. The harness owns the state socket, executes the foundation's noun
query and records its answer as recall. The helper owns no socket, clock or store.
Reason: READ-3 fixes the action and lets the caller supply only the subject. [READ-1,
READ-3, SEAM-3]

A conforming internal call uses the pair amendment's send/return accounting and the
store's bounded read result. A refused read completes that valid pair with its typed
refusal, never an empty successful history. A valid pair's result can be placed only in
a later decode round, through the existing tool-result grant. It supplements the
automatic retrieval floor. This adds one framework internal member and amends the
calculator-only cap explicitly in section 8. It does not advertise a callable schema or
enlarge the merged tool registry beyond sh. [READ-2, READ-3, PAIR-1, CAP-4]

The exact constructor, borrow and refusal representations are INTERNAL-QUERY and
HARNESS-RECALL in the [internal amendment][internal]. That amendment also names the
harness dependency-set change and its instruments. It carries no store implementation
into the library. [READ-3, SEAM-3]

**RECALL-REFUSAL.** Retired with classifier repair, on the planning seat's ruling of
2026-12-16: it rested on an accepted recall Binding's shape, and no classifier supplies
a Binding (`state-management-spec-15` section 1, VB-LOOP). [READ-3, CLASS-9]

## 7. What is enforced, and by which instrument

**QUALIFICATION.** Retired with the classifier, whose span binder, template proof and
repair it qualified (`state-management-spec-15` section 11). The waits that stand are
measured under O02-3, and the lookup's time is measured under
`state-management-spec-15` section 7 (VB-TIME). [CLASS-6, CLASS-7, FALS-2]

| Claims | Instrument | Protective change that must fail |
| --- | --- | --- |
| SCHEME, CUSTODY | Strict-codec and root-custody fixtures, load digest and immutable dictionary tests | Change artifact after inventory, accept an unknown key, or invent a runtime verb |
| TEMPLATES | Compile-fail typed-slot fixtures and structural expansion checks | Allow arbitrary String slots, pass an expansion that fails its structural check or use an unlisted template |
| LOOKUP-OFFER | Lookup fixture with exact held senses, changed source/version, noun/verb positions and a recorded re-emission | Require a rejected block, accept caller-supplied prose, bypass a verb check through a noun entry, or decode before the instruction records |
| LOOKUP-OFFER, answer ownership | Original output with several sentences and a one-sentence offer response, both used and unused | Release the bare response, append a second answer, use the response's source/finish for Y or close the turn on the last generation |
| LOOKUP-OFFER, pass cap | Small fixture cap across matches, blocks and original emissions, with pending capacity, cancellation and malformed responses | Omit the cap, overbook pending reservations, refund a consumed grant, reset the count or decode after exhaustion |
| LOOKUP-OFFER, generation binding | Two offers in one turn with distinct Recorded instructions and responses, plus an ordinary response | Swap responses, omit or change a response's instruction parent, or make a private result from caller-supplied source IDs |
| OUTBOUND-CHANGE | Two length-changing splices followed by an offer, reconstructed from real records, plus stale head, byte mismatch, trace pressure and Stop | Apply a change before Recorded, interpret later offsets against the original, branch the chain, rewrite e, or continue after cancellation |
| SEED-CERTIFICATE | Offline produced certificate and shared TYPES-SEED admin/member fixtures | Alter a prompt byte, scheme bytes or duty ID, or carry a binding or checker digest, and still seed |
| INPUT, REUSE | Gate-to-worker integration with byte/UID substitution, queued input and held trace capacity | Parse content in gate, open a turn early, trust payload origin, reuse changed text or remint a cancelled token |
| OUTPUT-UNIT, EFFECTIVE-EMISSION | Mixed Text/ToolCall messages with sparse indices and a recorded change | Renumber indices, reorder or drop a Text block from Y, or use Y before its change is Recorded |
| DECISION-BARRIER | Pair receipts held behind trace pressure, stop/leave and fake-clock cases | Dispatch before the required receipts, renew the deadline on partial traffic, or run the wait during decode or tool execution |
| TOOL-STATEMENT, RECALL | Pair and read-port doubles, shell schema regression, real pure helper tests | Dispatch before the filing acknowledgment, register recall at gate or omit the internal return |

Every behavioral invariant above must fail under the named removal or inversion. Type
properties use compile-fail or manifest checks. Review-only claims state the review
evidence and cannot be marked passed by a green codec test. [FLOW-7, PROMPT-2]

## 8. Owning-document amendments and foundation deltas

**AMENDMENTS.** The following replacement/addition text is part of the document act,
before implementation. The old label contract remains in force for labels. Every owning
section also carries the transition sentence from section 0. Reason: an implementer
must not choose between two incompatible contracts or write missing charter amendments
inside a code PR. [FLOW-7, CLASS-8, October 18 A1, R10]

| Owning document and clause | Text to add or replace |
| --- | --- |
| weaver-types-PRD section 2.3 and Spec sections 2 and 4 | Add template types and certificate validation. The legacy label trio is neither removed nor reinterpreted. |
| weaver-harness-PRD sections 2 and 4, Spec sections 1, 2.1 and 6 | Add typed template construction, the input state table and the decision barrier. Permit the pure weaver-internal recall constructor as a member dependency. Legacy Ports::classify retains its separate semantics through the shared pump. |
| weaver-trace-PRD section 3 and Spec section 3 | Keep refusal for refused operations. Legacy classify.request/classify.output remain label traffic. |
| weaver-admin-PRD sections 2 and 4.1, Spec sections 4, 6 and 9 | Inventory the protected scheme, carry its exact bytes at enter and validate the seed certificate. Admin runs no conformance model. All load work consumes the existing remaining load budget. |
| weaver-gate-world-contract sections 2 and 3 and gate Spec section 4 | At foundation cutover retire the role system seeding line. Harness refuses a request of bad shape before a turn, returning kind/refusal reason with no run or turn. Gate relays those lines unread and keeps its existing credential and size checks. |
| weaver-internal-PRD section 2 and Spec sections 1, 2 and 5 | Add the pure noun-query constructor under READ-3 as the second framework member. It accepts only the subject and has no dependencies or I/O. Harness dispatches the query on its existing store seam. No new shell or gate registry entry is created. |
| harness loop documents and Rust worker contract | After cutover all serving input uses AcceptedInput. Every loop instruction follows TEMPLATES and INSTRUCTION-METADATA, including LOOKUP-OFFER. Every generation follows DECISION-BARRIER. No loop synthesizes the boot system prompt or dispatches a pending call. |

The SPU's rows this table carried, the [harness-SPU STE100 contract][ste100-contract]
and TYPES-STE100-ADMISSION are retired with the `weaver-spu-ste100` checker bin
(`state-management-spec-15` section 11). [CLASS-2, CLASS-8]

| Delta | Earlier owner and required change |
| --- | --- |
| C02-1 | TYPES-CONFIG/ENTER and TRACE-LOAD add the exact scheme bytes. flow.scheme keeps its field names and gains the content-derived scheme_id rule. |
| C02-2 | TEMPLATE-CHECK records the complete inventory bytes in load and sends no template for certification. |
| C02-3 | HARNESS-CLOCK/PUMP add the loaded `[state-management].decision_wait`, decision_bound and blocked_stage decision. Each receipt barrier has one absolute deadline, disarmed during decode or tool execution and never reset by partial traffic. |

C02-1 through C02-3 have their named owning clauses in this set. Spec 05 supplies inward
pair accounting, and 07 shares the scheme's step:<local_id> condition spelling. The
final consumer and finding checks still assess those joined texts. This list is not a
runtime-conformance claim. [CLASS-3, CLASS-9, PAIR-1, PLAN-3]

## 9. Open elections and review evidence

**OPEN.** The following are dependencies, not silently chosen production values. Reason:
the PRD assigns budgets and qualification to measurement. [CLASS-6, CLASS-7, CLASS-9,
PROMPT-2]

| Item | Method and closure evidence |
| --- | --- |
| O02-1 | Supply the pinned STE100 edition and lexical rights, normative grammar/compiler with rule correspondence, computing dictionary, condition/StepId grammar and negative corpus. Qualification must show its coverage before the scheme can pass. |
| O02-3 | Measure task obstruction, then freeze the loaded `[state-management].decision_wait` and the cut wait before the held-out run. Record scheduling and transport contributions. |
| O02-4 | Qualify the complete admin enter, with the exact scheme and thesaurus bytes, against its unchanged MAX_ENVELOPE_BYTES bound. No measured number is invented here. |
| O02-5 | Produce the separate PROMPT-3 document, its review, prompt certificate and the WeaverAnalysis producer/verifier fixtures. No prompt is written by this Spec. |

O02-6 is defined by OUTBOUND-CHANGE, TYPES-EMISSION-CHANGE and
TRACE-EMISSION-CHANGE. Their implementation and instruments must precede any code
that uses a changed Y. The workflow's first splice tags and the placement of literal
checks and shape retries remain open on #437. The workflow also owes offer_pass_cap
from the yield and cost measurement named by LOOKUP-OFFER. This amendment elects no
value for those cells.

This Spec supplies the template, input, output and seed seams absent from the original
draft. It is not yet a production qualification result.

[prd]: state-management-primitives-prd-v0_6.md
[foundation]: state-management-foundation-Spec.md
[transition]:
state-management-foundation-Spec.md#1-applicability-and-the-serving-cutover
[rulings]: state-management-foundation-Spec.md#0-what-this-document-is
[internal]: weaver-internal-Spec-amendment.md
[ste100-contract]: weaver-harness-spu-ste100-contract.md
