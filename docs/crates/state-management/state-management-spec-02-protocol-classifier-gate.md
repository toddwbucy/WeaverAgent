# State management Spec 02 - STE100 protocol, classifier and input check

**Status:** MERGED.

**Landing PR:** #441

**Version:** 0.21 **Date filed:** 2026-10-21 **Document ID:** state-management-spec-02
**Parent:** state-management-primitives-PRD

## 0. What this document is

This Spec serves CLASS-1 through CLASS-10, GATE-1, READ-3, the protocol part of PROMPT-2
and PROMPT-3, and their FLOW-8, COST-4 and COST-5 obligations. Read it with the
[PRD][prd], [foundation][foundation] and [October 18 rulings][rulings]. It uses the
foundation's TYPES-CLASSIFIER, HARNESS-CLASSIFY and TEMPLATE-CHECK ports. The owning
additions are in the types, harness, SPU and internal amendments and the separate
STE100 contract. The system prompt's text is a separate owed document.

The code baseline is 2eb5c5a2e47f89309631327ff121393d393be85c. On that baseline,
`weaver-spu/src/bin/classify.rs` serves ModernBERT label scores through one
SOCK_SEQPACKET descriptor. It cannot emit these bindings. R10 keeps that duty, its
LabelDirective/LabelAnswer/LabelRefusal types, its optional presence, and its existing
consumers. This Spec adds a separate STE100 duty. It does not convert a score into a
conformance verdict. The gate continues to relay content unread.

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
step 3. Until a classification adapter returns, this Spec's classifier, its binding and
its input check describe no part of the agent, and its scheme is the part that stands.

## 1. Ownership and the scheme

**PROTOCOL-OWNER.** Add `weaver-spu-ste100`, an SPU binary with its implementation in
`weaver-spu::ste100`. The worker starts it under the existing organ fork, exec,
credential, stderr and reaping machinery. It receives one inherited connected socket at
fd3 and no state, gate or trace descriptor. The harness owns its near end in
`flow/classifier.rs`. The SPU duty owns sentence analysis, model execution, binding and
template proof. The harness validates the result's representation, records it and
decides its use. Reason: classification is model-based sort on the SPU, while routing,
admission and filing remain separate duties. [CLASS-1, CLASS-2, CLASS-4, SEAM-2, October
18 R10]

**SCHEME.** Use one immutable UTF-8 JSON artifact, `ste100-scheme.json`, provisioned as
a judged regular file in admin's config root with the root/group/mode checks of admin
Spec 9. It contains the fields below, rejects unknown or duplicate keys at every depth,
and carries no self-hash. Its exact bytes, including final whitespace, hash to the
lowercase 64-hex SHA-256 in flow.scheme.artifact-sha256. scheme_id is `ste100:` followed
by that digest. The declaration's ordered verbs must equal the artifact's keys in order.
No runtime ask extends this dictionary. Reason: the store, input check, output check and
template checker must agree on one language instance. [CLASS-1, CLASS-2, STORE-2,
STORE-8]

| Artifact field | Type and meaning |
| --- | --- |
| format | Literal ste100-scheme/1 |
| reference | {edition:String, document_sha256:Digest, rule_ids:Vec<String>, dictionary_sha256:Digest}, all nonempty and unique where listed |
| grammar | {format:String, bytes_base64:String, sha256:Digest}, the checked executable grammar described in PARSER |
| verbs | Ordered Vec<{key:String, forms:Vec<String>, sense:String, authority:RuleReference}>, unique keys and unambiguous forms |
| technical_names | Vec<{text:String, authority:RuleReference}>, exact source spellings |
| conditions | {format:String, bytes_base64:String, sha256:Digest}, the grammar for conditions and step references |
| recall_keys | Nonempty unique subset of verbs.key, all with the same noun-history action |
| qualification | {report_sha256:Digest, corpus_sha256:Digest, checker_abi:String}, identifies the separately reviewed qualification record |

Digest means lowercase 64-hex SHA-256. RuleReference is {rule_id:String,
disposition:String}, with disposition approved_word or technical_use. The grammar and
condition blobs decode canonically and match their digests. The record identifies the
normative material that the qualified checker implements. It is not a copy of the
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
file. It gives those bytes to the new duty during bootstrap and checks the ready echo.
All three retain the same artifact identity. Rebinding the same dump cannot change its
scheme, as ADMIN-REBIND requires. The configuration has no prompt field. Reason:
repeating a path lookup after inventory would allow a different scheme to serve the
checked declaration. [TAP-2, CLASS-2, PERSIST-3, PERSIST-7]

With the governing tables held in state (weaver-state STATE-GOVERNING), inventory reads
the scheme and, where elected, the thesaurus from the selected save point's files under
PERSIST-FORMAT, not from admin's config root. It verifies each digest against the bound
declaration as above and carries the exact bytes at enter, the thesaurus in its own
field. The root files ste100-scheme.json and ste100-thesaurus.json are the seed and
install sources only. Load neither reseeds nor overwrites state. This is the operator's
ruling of 2026-11-02 on #437 (C3 and Q8). [TAP-2, PERSIST-3, STORE-2]

The enter carrier retains the floor's MAX_ENVELOPE_BYTES bound, currently 64 KiB for the
complete lifecycle envelope. It does not use CHANNEL's fragmented transport. Admin's
existing send_with_sink checks the fully serialized envelope, including the escaped
scheme text, before sendmsg. An over-bound envelope uses ChannelFault::Truncated and
follows the existing DescriptorsUnusable enter-send refusal and rollback, with pre-load
diagnostic enter_frame_too_large. It is not non_ste100 and no model input is admitted.
Qualification must fit the complete declared instance through both carriers. An artifact
that needs a larger enter requires a separately reviewed transport amendment, never
silent truncation or a worker path lookup. [CLASS-8, FLOW-3, PERSIST-6, SEAM-2]

**DECLARATION.** Add `state-management.ste100` with model-binding in the existing
ModelBinding grammar, model-artifact-sha256, instances, max-wire-bytes, measurement-ref,
repair-cap and decision-wait. `instances` is a positive u32. max-wire-bytes is a
positive DecimalU64 that fits usize. repair-cap is {attempts:positive u32,
measurement-ref:nonempty String}. decision-wait is the foundation's MeasuredWait. In
TOML use kebab-case, and in shared Rust/JSON use snake_case as the existing floor does.
All values are required for serving, with no default. Production rejects fixture
artifacts. Reason: resource choices and a repair cap must be explicit, attributable and
testable, rather than implicit queue or model behavior. [CLASS-6, CLASS-7, CLASS-8,
CLASS-9]

`state-management.ste100` is a declaration election. Absent, it elects no classifier: no
checker starts, nothing is classified or filed by verb, and the agent converts its
emission under CLASS-2. The root key `ste100-binary` is then not required, the load
tuple holds no checker executable digest, and the enter payload and loaded facts carry
no Ste100Instruction. Present, every value above is required for serving, with no
default, and the rest of this clause holds unchanged. This is the operator's ruling of
2026-11-01 (ruling C), made a declaration election by the ruling of 2026-11-02 on #437
(Q3). [CLASS-2, CLASS-3, STORE-2]

Add the root key `ste100-binary` with the existing organ-binary custody judgment. It
stays in admin's root, outside the bound declaration. Add its executable digest to the
load tuple. The serving enter payload carries `Ste100Instruction` once at
state_management.ste100 and the scheme bytes at ste100_scheme. Loaded facts retain
those same fields, without changing legacy ClassifyInstruction. Admin syntax errors
are ConfigInvalid naming the field. Semantic artifact failure during enter is
StateManagementInvalid and follows EnterFailure::AfterLoad's existing refusal and
rollback path in HARNESS-CLASSIFY, under the original load deadline. Map the checker
admission result as follows. The code vocabularies remain distinct. [FLOW-3, CLASS-8,
PERSIST-6]

| Checker admission code | Lifecycle stage | Lifecycle code |
| --- | --- | --- |
| scheme_mismatch | template | scheme_mismatch |
| unsupported_artifact, invalid_grammar, insufficient_capacity, invalid_instruction | template | template_failed |

Retain the checker code and its exact detail in the lifecycle detail when the complete
encoded lifecycle refusal fits MAX_ENVELOPE_BYTES. A failed artifact path or reference
identified by the checker remains within that exact detail. Do not parse checker prose
to populate the optional lifecycle path. That field is present only when independently
attributable under its owning contract. Check the whole serialized envelope, including
its wrapper and JSON escaping. An over-bound refusal follows the existing channel-fault
and after-load cleanup path. Do not truncate, substitute a new refusal or restart the
load deadline. Qualification must fit the complete worst-case admission-failure
envelope as well as the enter. No Ready or template grant is produced. This mapping adds
no lifecycle code, carrier limit or fresh timeout. [CLASS-8, FLOW-3, PERSIST-6, SEAM-2]

Ste100Instruction has the seven fields of state-management.ste100 above, using the
same floor types. The model artifact's manifest supplies its supported binder ABI,
encoder family, tokenizer, weight files and their digests. model_artifact_sha256
hashes the manifest bytes. Admission verifies each named file against it before
reporting Ready. For Ste100Instruction this manifest admission replaces ModelBinding's
legacy container resolution and read. Its shared syntax and device-assignment
judgments remain. It never assumes that a sequence-classifier artifact has a
compatible head. [CLASS-2, CLASS-7, FLOW-3]

The manifest is UTF-8 JSON with format ste100-model/1, checker_abi ste100-span/1,
encoder:{family:String,config:ArtifactFile,weights:Vec<ArtifactFile>},
tokenizer:ArtifactFile, span_head:ArtifactFile, alignment:String,
max_sentence_tokens:positive u32, and labels:Vec<String>. ArtifactFile is
{name:String,sha256:Digest}. A name is a relative artifact path with no empty, dot or
parent component and no symlink escape. Family and alignment must name compiled adapters
supplied by O02-2. The label array is exactly MODEL's seven labels in that order.
Duplicate/unknown fields refuse. checker_artifact_sha256 on ready and seed certificates
is this manifest digest. artifact_sha256 on ready is the scheme digest. The checker
executable's separate digest remains in the load tuple. [CLASS-2, CLASS-7, FLOW-3]

**MANIFEST-LOCATOR.** For Ste100Instruction only, ModelBinding.artifact is an absolute
pathname naming the exact ste100-model/1 manifest file. A relative value is a syntax
failure at admin. The SPU independently refuses it with invalid_instruction before
filesystem acquisition, including a bootstrap supplied outside admin's TOML path.
Neither party resolves it against a working directory. It does not name a directory,
a weight container or a model catalog entry. There is no conventional manifest basename,
directory scan or filename fallback. The SPU resolves this pathname as the agent uid
during bootstrap admission. Admin and the harness carry the declared binding unchanged.
Neither discovers the model files or sends extra artifact descriptors across exec.
Legacy decoder and label-classifier bindings keep their existing resolution rules.
[CLASS-2, CLASS-7, SEAM-2, October 18 R10]

Resolve the absolute parent pathname through the filesystem as the agent uid, including
symlinked ancestors and parent components. Do not lexically collapse a parent component
across a symbolic link. Pin the resulting directory instance before opening the
manifest's final path component relative to it. That acquired instance defines the
artifact root, not a lexical pathname prefix. The final component must be a regular
file, not a symbolic link. Check object kind without waiting for special-file data,
for both the manifest and every referenced file. An ordinary blocking open followed by
a check is insufficient. Read and retain its exact bytes. Parsing and
model_artifact_sha256 verification use
those same bytes, including whitespace. The pinned parent is the artifact root for
every ArtifactFile.name. Resolve those names beneath that root, with DECLARATION's
component checks and no symbolic-link escape. A relative link is permitted only when
every intermediate resolution step stays beneath the root, as with RESOLVE_BENEATH.
Leaving that root and later re-entering it still refuses. Absolute link targets and
magic links refuse. No alternate root is tried. Every referenced object must resolve
to a readable regular file. [CLASS-2, CLASS-7, SEAM-1]

Acquire referenced files relative to that retained root and verify every declared
digest before Ready. The compiled adapter consumes the retained owned bytes that were
hashed, or the same acquired file instance through its retained descriptor or mapping.
The file-backed choice relies on the provisioned content stability below. It cannot
reopen a pathname for configuration, tokenization, alignment, the span head or weights
after checking a different instance. Keep each required owner until the adapter's last
read, including deferred reads after Ready. Repeated names may share one acquired
instance, but every declared digest must agree with it. Unreferenced files are not
adapter inputs. Their presence alone does not refuse admission, and they are not
discovered or consumed implicitly. The manifest digest hashes only its exact bytes.
Each referenced file has its own declared SHA-256. [CLASS-2, CLASS-7, FLOW-3]

The model artifact retains SPU PRD section 7's provisioned custody: it is owned
outside the agent uid, readable into the agent and not alterable by it. Pinning a
descriptor prevents pathname replacement from substituting a different instance.
It does not make externally writable file contents immutable. Provisioning must
preserve the admitted bytes for any retained mapping or deferred file read. This
does not apply admin's root-file ownership rule to model files or relocate them
into admin's config root. [CLASS-2, CLASS-7, SEAM-1]

A missing, unreadable, nonregular, escaping or digest-mismatched model artifact
refuses bootstrap with unsupported_artifact and identifies the failed path or
reference in detail. It grants no Ready and uses DECLARATION's lifecycle mapping and
HARNESS-CLASSIFY's after-load refusal and rollback under the original load budget.
This locator adds no wire field, digest
algorithm, grammar format, model adapter, language qualification or serving cutover.
[CLASS-7, CLASS-8, PERSIST-6]

The scheme-load pass certifies byte identity, the fixed vocabulary and compatible
checker ABI under the recorded qualification. It does not certify safety, truth, or
unseen model accuracy. Root custody makes the qualification reference an operator
attestation. A hash alone is not a conformance proof. [CLASS-4, CLASS-7, PROMPT-2]

## 2. Parsing and the model's narrow job

**PARSER.** `ste100::grammar` applies the pinned grammar to complete Text blocks. It
preserves the original UTF-8 bytes, identifies sentence and word spans, validates the
declared lexical/rule constraints and yields candidate action, object and condition
spans. It splits computation at sentence boundaries, never the content block or its
filing obligation. A valid rejection names a rule in detail and exact defect spans under
code non_ste100. The grammar artifact's ABI, compiler and rule coverage are part of
O02-1. An unsupported rule is failed admission, not a rule silently omitted from
checking. Reason: a model capacity limit and a language defect must not be the same
verdict. [CLASS-1, CLASS-2, CLASS-8, STORE-3]

**MODEL.** The SPU owns `ste100::binder`, a span-labeling model adapter. Its required
output is a finite score matrix over source words and the fixed labels O, B-VERB,
I-VERB, B-NOUN, I-NOUN, B-COND and I-COND. Word-to-token alignment returns source byte
intervals. It is not the ModernBERT sequence head's id2label vector. A model artifact
without this adapter and alignment contract refuses admission. The selected encoder,
tokenizer and head, their digests, backend ABI and supported sentence capacity are
recorded in the measured model selection. The existing label model may be evaluated as
an encoder candidate, but its sequence scores cannot satisfy this port. Reason: the
required output is a verb bound to its objects and condition, not a ranked label for the
whole message. [CLASS-2, CLASS-6, CLASS-7]

For each grammar action, the binding decision selects the highest total model score
among the grammar's valid tag assignments, in source word order. Each assignment has one
governing verb span, one or more object spans, and at most one governing condition span
for that action. Compound objects give several nouns in the same Binding. Distinct
governing actions produce distinct Bindings. Ties use the lexicographically smallest
full label sequence in the label order written above. Scores are finite f32 values,
summed in source order after conversion to f64, with no epsilon tie rule. No deployment
confidence cutoff changes admission. Nonfinite scores, missing word scores, broken
alignment or no model result are component failures. An empty grammar parse is a correct
defect only when a pinned rule supports that result. This is a model judgment, whose
binding error is measured, not a claim of certainty. [CLASS-2, CLASS-8, STORE-3]

O02-2 must select a model and a working adapter that meet this interface. A different
representation shown necessary by that measurement returns as a Spec delta before code
relies on it. The fixed score interface is a writer-seat proposal for review, not a
claim that the current tree contains such a head. [CLASS-7]

**BINDING.** Emit the foundation's Binding, NounBinding and Span types unchanged.
Offsets are half-open byte positions in the exact decoded text. statement_span contains
verb_span, noun spans and any condition_span. noun.value is exactly the substring named
by its span, with neither case folding, lemmatization nor trimming. Non-step conditions
likewise use exact source text. A condition recognized by the scheme's step-reference
grammar yields `step:<local_id>`, with the positive DecimalU64 local ID from Spec 07's
PLAN-TYPES. The loaded store supplies the seed identity. The condition does not embed a
JSON StepId or a second seed spelling. That grammar has one owner in the scheme and is
shared with the plan amendment. Empty Text is non_ste100. Accepted text has a nonempty
ordered binding list. Template targets have the exception in TEMPLATES. Reason: the noun
index must query what the classifier filed and the source must remain reconstructible.
[STORE-2, STORE-3, READ-1, PLAN-3, CLASS-2]

**CAPACITY.** A grammatical sentence over a pinned language-rule limit is non_ste100,
with that rule named. An otherwise conforming sentence beyond the selected model's
capacity is component_failed with code no_result and detail artifact_capacity. It is
never called bad STE100. The qualification must demonstrate capacity over the
deployment's supported inputs and outputs, including long technical names and tokenizer
expansion. A block may contain many sentences and they may be scheduled across the
declared instances, but one terminal reply covers the entire original block. No accepted
prefix is filed from a rejected block. Reason: whole-block filing must not hide loss
behind model limits or segmentation. [CLASS-2, CLASS-8, CLASS-10, STORE-3, PLACE-4]

## 3. The SPU seam and its states

**CHANNEL.** Create a separate SOCK_SEQPACKET pair using the existing child-end
placement and non-inheritance pattern. No organ envelope crosses it. One logical message
can occupy several datagrams, because a complete binding answer can exceed the label
seam's 64 KiB. The old label seam still uses its original whole-datagram contract. This
is transport framing, not document chunking or partial classification. Reason: preserve
connected-pair custody without adding a second process that owns store or gate traffic.
[CLASS-2, SEAM-2, FLOW-4, October 18 R10]

Each datagram has a 26-byte header followed by data. Byte 0 is version 1. Byte 1 is tag:
bootstrap 1, request 2, reply 3, ready 4, admission_refused 5. Bytes 2..10 are the
big-endian u64 message ID, 10..18 the total payload byte length, and 18..26 the offset.
The maximum datagram, including header, is 65536 bytes. Fragments have nonempty data,
start at zero, advance without overlap or gaps and finish exactly at total. Bootstrap,
ready and admission_refused use ID zero. Request and reply use the request_id in their
JSON. The receiving end checks total against the loaded max_wire_bytes before
allocating, and holds at most one partial logical message. MSG_TRUNC, excess length,
repeated fragments, wrong order or mixed IDs fail the channel. There is no fragment
acknowledgment or result before full reassembly.

JSON is UTF-8 with the foundation's strict codec, decimal counters and duplicate-key
refusal. Bootstrap uses shared Ste100Bootstrap and is {protocol:"state-ste100/1",
scheme_text:String, instruction:Ste100Instruction}. Ready is {protocol:"state-ste100/1",
scheme_id, artifact_sha256, checker_artifact_sha256, instances, max_wire_bytes}. Its
values must equal the inventory. It uses shared Ste100Ready. AdmissionRefused uses
shared Ste100AdmissionRefused and is {protocol:"state-ste100/1", code, detail}, where
code is scheme_mismatch, unsupported_artifact, invalid_grammar, insufficient_capacity or
invalid_instruction. The complete request and reply JSON are exactly Ste100Request and
Ste100Reply from TYPES-CLASSIFIER. [CLASS-2, CLASS-8]

The binary takes exactly `--max-wire-bytes <positive-decimal>` on its trusted launch
vector. That bounds the first receive before bootstrap is available. Bootstrap must
agree with that value and carries the complete model binding. The harness starts this
duty after load and before template checks and boot, using the remaining admin load
budget. No stage receives a fresh full load timeout. [CLASS-8, PERSIST-6, FLOW-3]

**PORT.** Keep Ste100Port's submit/try_result/readiness shape and its one outstanding
request. One harness pump owns its read cursor. The duty may use several resident model
instances internally to process independent sentences of that request. Instances use the
same model and scheme and results are reassembled in sentence order. Their count is
measured. No second thread or runtime is added to the harness. No legacy LabelAnswer or
LabelRefusal maps to a Ste100Reply: receiving one on this new seam is invalid_result.
Reason: preserving the floor's closed result shape prevents optional label-service
behavior from entering the mandatory flow. [CLASS-4, CLASS-6, CLASS-8, October 18 R10]

try_result's Completed transfers the complete reply once. The adapter then has no
outstanding request. HARNESS-CLASSIFY's coordinator keeps ResultHeld until its
ste100.result authoring completes and forbids another submit during that interval. This
local retention adds neither a wire acknowledgment nor another trait method. The
held-result fixture blocks trace capacity and requires no duplicate completion or new
request before Recorded. Removing the coordinator guard must fail it. [FLOW-3, CLASS-8,
SORT-4]

| Duty state | Event | Result and next state |
| --- | --- | --- |
| Starting | Valid complete bootstrap and successful admission | Ready once, then Idle |
| Starting | Invalid bootstrap, artifact or grammar | AdmissionRefused then exit, enter refuses |
| Starting | Request before readiness | Protocol failure, close, enter refuses |
| Idle | Request with next ID and matching scheme | Checking, own the whole request |
| Checking | Complete valid accepted or non_ste100 result | Reply once, then Idle |
| Checking | Backend component fault | component_failed reply if writable, then Failed and exit |
| Checking | Another logical request | Protocol failure, close |
| Idle | Peer closes on orderly teardown | Exit without invented result |
| Any live state | Malformed transport or peer loss | Close, harness observes component failure |

| Harness observation | Result/code and record |
| --- | --- |
| Peer exit or EOF during service | crashed, fault with the outstanding request |
| Terminal backend cannot return bindings, including capacity | no_result, ste100.result followed by fault |
| Wrong ID/target/scheme, extra or invalid spans, malformed JSON or unsolicited reply | invalid_result, fault with received identity and outstanding request |
| Failed send, bad fragment framing or MSG_TRUNC | transport_failed, fault |
| Correct non_ste100 reply | ste100.result then rejection/repair, never the halt latch |
| Still pending below an applicable bound | Pending plus lag measurement |
| Still pending at gate, cut or decision bound | Missing, foundation halt with the wait domain |

A single writer means one pump owner advances each socket's send cursor. It does not
mean a writer thread. Every complete reply is recorded as ste100.result before reuse,
repair or filing. Requests are attributable to their source, offered input or template
target. Template text and identity are in the load inventory. No new classify.output
meaning or gate.refused kind is introduced. [FLOW-3, SORT-4, CLASS-8, October 18 R10]

**PORT-SERIALIZATION.** The port accepts one complete request at a time and never
preempts it. A second submit returns Busy with ownership of the unsent request. The
caller chooses which pending work to submit next. Queue wait and execution time remain
separate measurements. Gate, decision and cut bounds cover their respective
model-blocking waits, including time before submission. Template certification must
complete before serving admission. No priority policy is embedded in the classifier or
this adapter. [CLASS-4, CLASS-6, CLASS-8, R20-12]

## 4. Harness templates and seed certification

**TEMPLATES.** The compiled harness inventory is the only template source. The scheme
contains grammar and lexical classes, never a second inventory. Each entry is
TemplateSpec {template_id:String, kind:String, parts:Vec<TemplatePart>}. TemplatePart is
externally tagged literal:String or slot:{name:String, class:SlotClass}. The certified
slot classes are technical_name and step_id. The former is one of the scheme's
technical_names and the latter is the scheme's step-reference token class.
LOOKUP-OFFER adds thesaurus_offer only for its unclassified offer template. Arbitrary
noun spans and arbitrary strings are not substitution classes. Long held content uses
the store's HeldMaterial contribution. Classifier-rejected text stays in its current
argument for repair and is named by source ID, never manufactured as HeldMaterial or
inserted into a template slot. Reason: accepting a source sentence does not prove that
concatenating it into a different sentence conforms. [CLASS-2, FLOW-8, SORT-4, PLAN-2]

For a template target, Ste100Request.text is the canonical compact JSON encoding of
TemplateSpec, with fields in the order above. The target's template_id must match. The
checker parses the template and proves inclusion of all its substitutions in the
compiled grammar. The elected proof method is language inclusion over the grammar's
finite-state token classes, including its bounded word/noun-cluster counters: intersect
the template language with the grammar's complement and require that intersection to be
empty. An unsupported construct refuses certification. This is a symbolic rule check,
not a universal inference from sampled model outputs. O02-1 must supply that compiler
and its normative rule correspondence. [CLASS-2, FLOW-8]

Accepted template replies have bindings:[] and no invented text span. Text-target
replies retain nonempty bindings. A valid bad template returns non_ste100 and refuses
load. An invalid checker result is component failure and refuses load through the same
after-load rollback. The harness derives its TemplateCertificate from the exact accepted
replies, scheme digest, checker digest and inventory digest. Replies are turnless
ste100.result events, after load. The inventory bytes are serialized in the load tuple
so replay can recover what was checked. [FLOW-3, CLASS-8, PROMPT-2]

On the classifier path, runtime TemplateExpansion is private and constructed only from a
certified ID and typed TechnicalName or StepId values. Invalid substitutions or unknown
IDs refuse the operation before authoring, with refusal evidence. The harness emits each
expansion's own event before its text reaches the argument. A correctly rejected
expansion still follows state_template_rejected and operation failure, never model
repair or component halt. A certificate does not make a model infallible. [FLOW-8,
CLASS-8, CLASS-10]

The template pass certifies the enabled inventory entries' grammar closure under exactly
those classes. Evidence is the inventory, grammar, proof outcome and exact replies. It
does not prove arbitrary substitution, safety, step authorization or model accuracy.
Removing either the inclusion check or typed-value constructor must make its respective
acceptance test fail. [CLASS-2, FLOW-8]

With no state-management.ste100 binding, no checker certifies templates. The harness
starts no STE100 duty, sends no template to a checker, waits for no reply, and serves
without a TemplateCertificate. The steps above that name the checker or the certificate
apply only where the binding is elected. The compiled inventory stays the only template
source, the load tuple records its digest, and no TemplateCertificate is issued. Each
expansion is checked structurally, by template ID, slot classes and the metadata of
INSTRUCTION-METADATA, before it reaches the argument. This is the operator's ruling of
2026-11-02 on #437 (Q7). [CLASS-2, FLOW-8]

**INSTRUCTION-METADATA.** loop.instruction has one trace-owned shape,
LoopInstructionRecord {template_id:String,message:Message,
instruction:LoopInstructionMeta}. message is role user with exactly one complete Text
block from a certified expansion. instruction is externally tagged by the closed
variants below. With no classifier, TEMPLATES substitutes its structural check for
certification. References remain metadata. Only LOOKUP-OFFER permits its checked
sentence and held entry to appear as the typed thesaurus_offer slot.
SourceContext and StatementEffect remain null when that Text is filed. The metadata is
retained on the trace, with any required plan/pair references held by their own typed
records. Reason: every loop instruction must have its own trace record and a declared
purpose before it affects a decision. [FLOW-8, CLASS-9, PLAN-4, STRAT-2]

| Variant | Exact metadata | Valid authoring condition |
| --- | --- | --- |
| restatement | source:SourceBlockId, attempt:DecimalU64 | Current correctly rejected model block, attempt starts at one and respects the repair cap |
| offer | matched:ThesaurusMatch | Current outbound lookup match on an offer-tagged held entry, with no classifier elected, under LOOKUP-OFFER |
| retry | retry_of:CallId, attempt:DecimalU64 | Filed terminal from Spec 05 RETRY, same-session identity and positive attempt |
| plan_proposal | plan:PlanRef, authorization:SourceBlockId | Current authorized plan and exact operator source, no previous lock |
| step | plan:PlanRef, step_id:StepId, instruction:StatementRef, span:SpanRef | Filed activation and exact held instruction of the active step |
| review | setup:ReviewSetupRef, work:WorkRef | Matching held plan/setup identity and immutable work reference |
| compact | reservation:SpanRef, through:SourcePosition | Closed reservation and committed frontier, no trigger or summary decision implied |
| wind_down | Empty object | Existing lifecycle wind-down phase |

Only wind_down permits an absent turn. Other variants require the current open external
turn, except restatement of the lifecycle wind-down's own emission, which uses that
already bracketed wind-down turn. No instruction opens a turn by itself. The variant
chooses its template family under TEMPLATES. Review and step use the referenced step ID
for the typed slot. Compaction chooses the fixed system or task reservation template,
never arbitrary source content as a slot. Metadata mismatches refuse the operation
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

**LOOKUP-OFFER.** On the no-classifier path, the outbound sort can request an offer
from a lookup match against the loaded thesaurus. It requires neither a classifier
result nor a rejected block. Use the named offer variant. Restatement keeps its repair
condition, and retry keeps its tool-terminal condition. Reason: a lookup match and a
classifier rejection have different evidence. This implements ruling B (#433) and the
operator's ruling of 2026-11-02 on #437, comment 6586494090. [OUT-1, FLOW-8]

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
an absent or wrong-tagged entry or elected classifier is invalid_context. Use the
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

Record this template in the full compiled inventory and its digest at load. It is
enabled only when no classifier is elected. With a classifier, exclude kind offer from
the certification requests and disable its constructor. The certificate covers only
the remaining inventory entries, in their original order. It never certifies this
slot or its raw sentence. With no classifier, check the exact template, slot class,
material and metadata structurally under Q7. The message remains one user Text block,
and instruction.matched must equal material.matched. No scheme extension is made.

Author loop.instruction with the source model event as causal_parent before placing
the expansion or starting its model pass. Keep the current external turn. The model's
re-emission is an ordinary recorded message.assistant under its own source identity.
Retain its generation accounting and attempted-call evidence. No tool is dispatched.
An offer does not enter REPAIR or charge the classifier repair cap. The loop's shape
strikes, retry placement and numeric offer cap are elected by the workflow.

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
Neither the classifier repair cap nor MAX_TOOL_ROUNDS supplies this bound.

**OUTBOUND-CHANGE.** A change to Y outside classifier repair uses the exact
EmissionChangeRecord of TYPES-EMISSION-CHANGE and TRACE-EMISSION-CHANGE. This defines
O02-6 for lookup splices and offers on the no-classifier path. The record holds the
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
This adds no classifier result, filing, tool permission or time allowance. Pairing
model output with changes for training remains WeaverAnalysis's work under CLASS-10.

**SEED-CERTIFICATE.** The foundation's SeedCertificate fields remain unchanged. The
separately run qualification tool in WeaverAnalysis produces the certificate from a full
accepted prompt check through this same SPU protocol, paired with the operator's review
of all nine PROMPT-3 duties. It uses input target {input_id:1, block:0} outside any
serving run, never an input to a live store. The certificate holds the exact bindings,
prompt hash, scheme, checker artifact hash, review reference and complete duty IDs
already required by TYPES-PERSIST. [PERSIST-5, PROMPT-2, PROMPT-3, CLASS-2, October 18
R9]

Add `verify_seed_certificate(prompt, prompt_digest, certificate, scheme,
checker_digest)` to the floor's state_flow validation module. Admin and the member each
compute prompt_digest from the exact supplied UTF-8 bytes through their own hash
implementation. The floor validator compares that digest, scheme and checker identity,
all duty IDs once, a nonempty review_reference, and the same binding span/dictionary
checks used for filing. TYPES-SEED carries the exact ste100_scheme bytes and expected
checker_artifact_sha256 to the member. Decode and validate that scheme under SCHEME,
including its byte digest, before using its verb dictionary. Compare the request's
scheme_id and the certificate's scheme_id with that result. Admin takes the expected
checker digest from the authoring declaration, never from the certificate itself. It
returns VerifiedSeed or the foundation's seed_certificate_invalid. Admin runs it before
the seed command, and the member repeats the byte/binding checks before insertion.
Neither runs a model or treats a checksum as proof of language. The protected
certificate is an operator-provided attestation from the reviewed tool. Its pass is
structural and attributional. Semantic qualification remains the producer's duty, and
that producer and normative artifact are explicit cutover prerequisites. [PERSIST-5,
PROMPT-2]

With no state-management.ste100 binding, the seed takes the prompt with its digest and
the operator's review reference. The certificate then carries no bindings and a null
checker_artifact_sha256. verify_seed_certificate takes checker_digest as an optional
Digest: absent exactly where the authoring declaration elects no binding, when it
requires the certificate's checker identity null and its bindings empty and checks the
prompt digest, the scheme identity, the duties and a nonempty review_reference. Present,
it requires equality as above. VerifiedSeed carries the same optional value. Nothing is
filed, so no binding is used. This is the operator's ruling of 2026-11-02 on #437 (Q7).
[PERSIST-5, PROMPT-2]

## 5. Input at the harness frame path

**INPUT.** Keep credential admission in the gate and request parsing in the harness.
After parse_request and dialer judgment, before Ports is granted and before
turn.started, the harness checks request.text. The wire grammar remains {text:String},
with any role member refused after cutover. That retires #76's live system seeding line
as part of the foundation, not in an earlier standalone act. Origin is operator exactly
when the gate-authenticated dialer UID equals the operator UID carried at enter,
otherwise external. JSON text cannot choose it. Reason: the gate owns who may connect,
not the meaning of a line. [GATE-1, TAP-1, PERSIST-5, PERSIST-7]

With no state-management.ste100 binding, the harness checks no input text. After
parse_request and dialer judgment, a well-formed request of origin operator mints
AcceptedInput directly, with no ste100 request and no gate_wait. A request of any other
origin is refused before any token as refusal/Input(invalid_input_shape), with the
refused close above. Admin's inventory already refuses a declaration with no binding
whose gate admits another uid (weaver-admin ADMIN-STE100), so this refusal is a second
lock. The agent takes only input the operator controls, under GATE-1. The table below
applies where the binding is elected. This is the operator's ruling of 2026-11-02 on
#437 (Q6). [GATE-1, CLASS-4]

The foundation's input.offered is authored before parsing, with its exact original
frame. Input checks use target input {input_id,block:0}. input_id is assigned on
serialized check intake, not arrival behind an active turn. The gate deadline starts
there, before classifier queueing. All subsequent delays for that check count without
reset, including a wait to author input.offered. Gate input may not open another turn
while checking. [FLOW-3, CLASS-4, GATE-1, COST-4]

| Input state | Event | Action and next state |
| --- | --- | --- |
| HeldFrame | Earlier turn/check still owns service | Remain queued, no new check deadline |
| HeldFrame | Frame becomes eligible | Assign input_id, start gate_wait, author input.offered, Offered |
| Offered | Shape/dialer refusal | Record refusal, send unnamed refused close, Idle |
| Offered | Admin section 3.0's current-position table requires NoResidency before parsing or check submission | INPUT-NO-RESIDENCY refusal, no classifier request or turn, Idle after the refused close |
| Offered | input.offered recorded, shape and dialer accepted | Submit exact text, Checking |
| Checking | Accepted reply recorded | Mint AcceptedInput, disarm gate_wait, no turn or message.user yet |
| Checking | Correct non_ste100 recorded | Record refusal/Input(non_ste100), send unnamed refused close, Idle |
| Offered, Checking or AcceptedInput | Quiesce or operator leave | Cancel this input operation, revoke any token, send unnamed stopped close, keep any outstanding exchange accounted until result or bounded teardown |
| Offered or Checking | Component failure or gate_wait reached | Halt, no turn or model input, send unnamed stopped close if transport stands |
| AcceptedInput | Component failure | Halt and revoke token, no turn or model input |
| AcceptedInput | Engine consumes token | Author turn.started and message.user with causal_parent=input.offered sequence, consume token once |

Correct refusal disarms gate_wait only after its required trace records complete.
Cancellation with no outstanding check disarms it after the cancellation disposition.
With a submitted check, retain that exchange and its original deadline until its
recorded result or bounded teardown. A late accepted result never remints the revoked
token. Reason: the input check and turn authoring are different steps, and neither
cancellation nor a nested cut may reuse the input or silently renew its check. [GATE-1,
CLASS-8, FLOW-3, FLOW-4]

For shape or language rejection, the refused close is the following single line.
It has neither run nor turn.

```json
{"kind":"refused","reason":"Restate the input in STE100."}
```

Do not echo a large input in the close or add fields to the gate-world contract. The
sender already has that input. A halted check uses {"kind":"stopped","reason":"The agent
stopped because state flow failed."}. Operator leave uses reason "The agent is leaving."
Both are unnamed when no turn opened. The gate merely relays the line. [GATE-1, FLOW-4,
FLOW-5]

**INPUT-NO-RESIDENCY.** Use this outcome only when weaver-admin-Spec section 3.0's
current-position table requires NoResidency for a dialer request: serving at rest
with the SPU dead, S2(Dead). SPU death alone does not select it. The leave positions
S4/S5 keep their Unloading refusal, including when the SPU is dead. Follow the
existing serialized intake: assign input_id, start gate_wait, and record
input.offered with the exact original frame. After that record, and before parsing
or submitting a content check, retain the lifecycle refusal required by
weaver-gate-world-contract section 5 and weaver-admin-Spec section 3(B). This
outcome precedes input-shape and language checks on that road. It does not classify
the request's contents. An already-submitted check or opened turn retains its own
failure and cancellation duties. This clause does not reinterpret those outcomes.
[GATE-1, FLOW-3, CLASS-8]

Author one refusal with TYPES-WORLD-REQUEST's LifecycleAsk::WorldRequest and the
existing LifecycleRefusal::NoResidency. Its envelope uses the same run, no turn,
internal/runtime and subsystem harness, with causal_parent equal to this request's
input.offered sequence. Retain that original frame, gate exchange and author ticket
through trace pressure. Only after Recorded may the worker send the existing
unnamed close {"kind":"refused","reason":"no model is resident"} on that exchange.
No AcceptedInput, message.user, turn.started, filing, placement or generation is
granted. The input and required-send waits retain their applicable existing bounds.
Partial progress grants no renewed interval. If gate_wait expires while either
input.offered or its refusal is still unrecorded, the existing input deadline row
halts with GateBound. It grants no late successful refusal. A flow failure keeps
HARNESS-HALT's precedence, and cannot be reported as a successful lifecycle refusal. [GATE-1,
FLOW-2, FLOW-3, FLOW-4, CLASS-8]

This is a serving boundary refusal, not a language rejection, so it uses the
existing world-contract sentence instead of the STE100 restatement sentence above.
After complete delivery the next queued request can receive its own refusal while
the run remains standing. No second organ death is inferred from another request.
[GATE-1, FLOW-3]

**REUSE.** AcceptedInput privately holds input_id, exact checked UTF-8 text, scheme_id
and bindings. Its consumed message.user is Role::User with one Text block at content
index zero. Reuse requires byte-for-byte text equality, equal scheme and that token's
single use. The resulting source key is the trace run/sequence/index, with input.offered
linked by causal_parent. The partition must still select an actual copy. A mismatch is a
harness contract failure, never permission to reuse labels or create a second feed. The
gate-release pass certifies only this qualified check and correlation, not safety or
authorization of text instructions. [CLASS-4, FLOW-1, SEAM-2, GATE-1]

Operator plan updates arrive through the separate root management verb specified by 07,
not a fabricated gate role. That Spec must use this check before applying a statement
update and must define its own admin reply. Tool returns bypass this check and remain
unclassified. Safety can attach before or after input conformance and has its own
result, never an alias for accepted. [PLAN-6, STORE-2, CLASS-4, DEFER-4]

## 6. Model emission, repair and internal recall

**OUTPUT-UNIT.** Enumerate every Text block of each message.assistant in its original
content Vec, independent of partition paths. Its source is run, event sequence and that
original content index. Never renumber after removing tool blocks. ToolCall and
UnrecoveredCall are not text for this check. A selected Text copy reuses the result only
after exact source, scheme and decoded text comparison. Unselected Text is still checked
for the emission contract and repair, but produces no filing. Accepted siblings remain
ordinary filings even if another block is rejected. [CLASS-3, CLASS-9, CLASS-10,
STORE-3, TAP-1]

With no state-management.ste100 binding, no Text block is checked, DECISION-BARRIER has
no check to wait for, and REPAIR is never begun. EffectiveEmission then has empty
statements, and its text joins the generation's original Text blocks with a single LF,
in original index order, after any change recorded under EFFECTIVE-EMISSION.
LOOKUP-OFFER's subordinate generation has no independently releasable EffectiveEmission.
Its selected text reaches the original answer's Y only through OUTBOUND-CHANGE. This
follows from the operator's ruling of 2026-11-01 (ruling C), made a declaration election
by the ruling of 2026-11-02 on #437 (Q3). [CLASS-2, CLASS-3, OUT-1]

**DECISION-BARRIER.** Do not dispatch an emitted tool request, start the next decode
round or close a successful answer until the current generation's Text checks and any
required repair have a recorded disposition. The generation is already in the argument.
This check does not wait for ordinary accepted statements to finish filing, except where
the pair contract requires a send receipt before dispatch. Use the declared
decision_wait only while a classifier result or required filing receipt blocks
progression. Arm it when that wait starts and disarm it when the required disposition is
recorded. It does not run while the decoder generates a correction or the gate executes
a tool. A later correction's check is a new wait. Partial traffic, unrelated results and
intermediate receipts within one barrier never restart its deadline. Normal background
filing has no new age deadline. Reason: late rejection cannot repair an answer already
delivered as successful, while a blocked model must have a finite wait under CLASS-8.
This is delta C02-3, not a redefinition of gate_wait or cut_wait. [CLASS-8, CLASS-9,
CLASS-6, PAIR-1]

**REPAIR.** RepairLedger is a passive harness primitive. begin(generation) owns a repair
queue of rejected Text source IDs in original index order. Each context holds original
source, current correction sources, failed_corrections and the measured cap.
request_restatement(source) returns a private RestatementRequest with
{source,attempt,instruction:TemplateExpansion}. It authors and records the certified
restatement loop.instruction before returning the grant. The caller may pass its text to
a decoder, and then submit observe_correction(source, effective_generation) with the
complete checked result. The ledger never calls the decoder. The instruction names the
held source in its metadata and reaches the trace before the next decode call. Its
rejected text is already in the current turn's argument. It is held there for this
repair, not copied into a template or refiled. No cut occurs inside this turn. A
correction is an ordinary message.assistant and each Text block goes through
OUTPUT-UNIT. [CLASS-9, FLOW-8, MARK-4, October 18 R7]

Before the first restatement request for that original source, author state.flow with
phase repair_requested, source_id, failed_corrections zero and retry_cap. Emit that
phase once per repair context. Later failed attempts update that context and its result
records, without creating a second repair operation for the same source. The final cap
event is repair_exhausted. [CLASS-9, COST-5, FALS-2]

| Repair state | Event | Action and next state |
| --- | --- | --- |
| CheckingGeneration | All Text accepted | Complete required RECALL-REFUSAL accounting, then return EffectiveEmission to the caller |
| CheckingGeneration | One or more correct defects | Complete required RECALL-REFUSAL accounting, hold actions, enqueue sources, NeedRestatement |
| NeedRestatement | Request recorded | Return RestatementRequest, AwaitingCorrection |
| AwaitingCorrection | At least one Text block, all correction Text accepted, no attempted calls | Resolve that source, advance queue or release held generation |
| AwaitingCorrection | Correct defect, correction attempts a call, or empty correction under EMPTY-CORRECTION | Complete required defect, refusal and pair accounting, then increment failed_corrections once |
| AwaitingCorrection | Failed corrections below cap | NeedRestatement for the unresolved source |
| AwaitingCorrection | Cap reached | Record repair_exhausted, account conforming requests without dispatch, return RepairExhausted, no successful answer grant |
| Any repair state | Stop or operator leave | Cancel ledger, retain dispositions and complete-attempt counts under CANCELLED-CORRECTION, no successful answer grant |
| Any repair state | Component failure or an armed decision wait expires | Foundation halt, no dump and no action dispatch |

The initial defect is not a failed correction. Every new correction pass counts at most
once for that source, even with several rejected blocks. A correction may contain
several Text blocks, all checked and filed normally when accepted. A call inside a
correction is recorded but not executed, since this pass was asked to restate the held
block. That protocol refusal is not component failure. Accepted correction text is never
erased from state. Rejected text owes no filing. Original and correction remain on the
trace, and training-pair analysis remains external. [CLASS-8, CLASS-9, CLASS-10,
SCOPE-1]

**EMPTY-CORRECTION.** The [2026-10-21 operator ruling][empty-correction-ruling]
counts a correction with zero Text blocks and no attempted call as one failed
correction for its current rejected source. It neither resolves that source nor
contributes an empty replacement to EffectiveEmission. Record the complete correction
as its ordinary message.assistant, then record RefusalRecord::ProtocolRepair with case
empty_correction. Its detail is exactly
`correction contains no Text block or attempted call`.
source_id names the current rejected original Text. The refusal's
causal_parent names the empty correction's message.assistant sequence, and its turn is
the same open turn. Do not invent a source block inside the empty correction. Reason:
an empty correction supplies no replacement for the unresolved statement. Counting it
under the existing cap gives that repair a finite outcome without erasing the source.
[CLASS-9, CLASS-10, FLOW-3]

After that refusal is recorded, increment failed_corrections once. While repair remains
live, follow the same below-cap or cap-reached row. After Stop or leave, retain that
count under CANCELLED-CORRECTION without reopening either continuation. This preserves
the operator's Recorded refusal boundary. This is an operation refusal, never non_ste100
fabricated without a checker result and never component failure. It creates no
statement, binding or pair. A correction containing a ToolCall or UnrecoveredCall
follows correction_call instead, even if it contains no Text. A Text block whose text is
empty still takes OUTPUT-UNIT's normal classifier path and its recorded non_ste100
outcome. This rule applies only to a requested correction. An original generation with
no Text retains the existing OUTPUT-UNIT and DECISION-BARRIER behavior. [CLASS-8,
CLASS-9, CLASS-10, FLOW-3]

Every conforming request in a forbidden correction pass still takes Spec 05's start and
terminal path, ending not_dispatched/pass_purpose while live. Stop or leave may own the
unclaimed suffix under Spec 05 PAIR-LEAVE. Already admitted terminal causes remain
unchanged. This includes a valid recall binding.
An accepted recall binding with invalid operation shape is also an attempted call.
Record correction_call once for that correction pass and each RECALL-REFUSAL separately
for its identified invalid request. Complete all required refusal and pair accounting
before incrementing failed_corrections once or retiring that pass's request account.
Several invalid requests never consume several attempts. [CLASS-9, CLASS-10, PAIR-1]

Correctly rejected or unassociated call blocks have no accepted send and do not acquire
a pair by inference. On repair exhaustion, conforming requests held from the original
pass end not_dispatched/repair_exhausted. Discarding their proposed execution does not
discard their ledger account. [CLASS-9, CLASS-10, PAIR-1, PAIR-4]

**CANCELLED-CORRECTION.** Stop or operator leave revokes repair continuation, not a
completed failed attempt. Count one failed attempt for the requested correction only
when all of these facts are retained under the original rejected source and the exact
correction message.assistant identity:

- The complete correction message is Recorded, every Text has its complete checked
  result Recorded, and the pass has a correct defect, an attempted call, or the
  EMPTY-CORRECTION shape. An all-accepted, nonempty, call-free correction is not a
  failed attempt merely because it was cancelled.
- Every required correction refusal is Recorded, including correction_call and each
  attributed RECALL-REFUSAL where applicable. The empty pass requires its exact
  EMPTY-CORRECTION refusal and no invented classifier or pair evidence.
- Every conforming request has its actual Spec 05 CompletedPair. Both opening commits
  and the terminal filing receipt, with their recorded observations, must match the
  original request and terminal. Recorded PairEnded alone is insufficient. Each
  forbidden correction terminal is failed/not_dispatched with its actual pass_purpose,
  stop or unload cause. Correctly rejected or unassociated calls need no invented pair.

The last required fact establishes completion. Returning a loan, taking an account or
running a later ledger hook does not choose that boundary. Count once per correction
identity: a pass completed before cancellation keeps its count. A failed pass whose
owed accounting completes after cancellation updates only the retained cancelled
account. An unfinished decoded message, missing checker or refusal record, outstanding
opening/terminal filing receipt, or only a completed prefix of several calls contributes
no attempt. Ordinary accepted Text filings do not add a wait beyond DECISION-BARRIER.
Request filings required by Spec 05 remain mandatory. [CLASS-8, CLASS-9, CLASS-10,
PAIR-1, PAIR-4]

After cancellation, reaching the count boundary or the cap never returns
RestatementRequest, EffectiveEmission or RepairExhausted, starts another correction,
or authors a new repair_exhausted continuation. Preserve any already Recorded cap
event without replay. Keep the original Decision bound and any earlier lifecycle bound.
No receipt, cancellation, extraction or delayed completion renews either. Owed work may
finish only through existing lifecycle and recording permissions. This rule adds no
permission to check, author or file after those permissions end. Foundation halt and
its ban on new store writes remain unchanged. Incomplete evidence cannot become a
completed attempt by teardown. [CLASS-8, CLASS-9, FLOW-4, FLOW-5, PERSIST-4]

A refused restatement instruction or runtime-template rejection is an operation
refusal, not a new failed correction: without a complete requested correction and the
facts above, there is no attempt to charge. Its own recorded refusal/check evidence
remains retained. Several defect/refusal records or pair terminals for one correction
still contribute at most one attempt. [CLASS-9, CLASS-10]

**EFFECTIVE-EMISSION.** After repair, expose a private EffectiveEmission to the caller.
Its fields are source:SourcePosition, finish:weaver_types::Finish,
statements:Vec<StatementRef>, requests:Vec<PairStarted>, text:String,
attempted_call:bool and account:RepairAccount. source and finish are the original
generation's. requests contains the pending model request records in Spec 05's dispatch
order, not receipts or permission to execute them. Review requests are never model
records. text joins the effective statement spans with a single LF. attempted_call is
true if the original parse found ToolCall or UnrecoveredCall, or the effective bindings
request recall. Replace each rejected original Text in that logical list with its
successful correction's bindings, in correction-block and binding order. Accepted
original siblings keep their positions. A rejected correction contributes nothing to the
list. Physical argument Messages and trace events are never edited by this substitution.
For a held external call, the replacement still meets TOOL-STATEMENT's one-statement
rule. [CLASS-9, CLASS-10, STORE-3, OUT-1]

Text-only plan or summary consumers use this complete logical list, including
corrections from later emissions. They cannot select convenient accepted sentences from
failed attempts. The store verifies that each referenced statement is held, while the
harness owns the private repair proof. The eventual client answer uses the same
corrected text order. Reason: repair changes what may be acted on without rewriting the
record or forcing a valid correction back into its old source ID. [CLASS-9, PLAN-1,
STRAT-2, FLOW-3]

EffectiveEmission is the act Y of OUT-1. The trace keeps the model's emission, e, and Y
never takes its place there. What leaves the gate and what the store files is Y. A
change to Y by the outbound sort, beside repair, is authored on the trace beside e
before Y is used, naming the source block, the changed span, the text replaced and the
text that replaces it. How the loop chooses a change belongs to the loop's workflow
document. OUTBOUND-CHANGE, TYPES-EMISSION-CHANGE and TRACE-EMISSION-CHANGE define the
record required by O02-6. This is the operator's ruling of 2026-11-01 (ruling A),
confirmed on 2026-11-02 (#432). [OUT-1, CLASS-9, CLASS-10]

LOOKUP-OFFER preserves the original answer generation's source and finish. Its model
re-emissions are subordinate evidence, never independent answers. Only the original
generation's Y can be released as the answer after an offer.

RepairAccount is the private owner of original and correction-pass evidence under their
own generation identities. Its inspection view is
recall_refusals:Vec<RecordedRecallRefusal>, with each entry
{refusal:RecallRequestRefusal,sequence:DecimalU64}. Only the owner can construct an
entry after its exact RECALL-REFUSAL event is Recorded. sequence is that event's trace
sequence. The view preserves record order across the original and correction passes and
confers no constructor or mutable access. EffectiveEmission exposes that retained
account alongside its valid request list. A refused CallId is absent from requests,
while its accepted effective statement remains in statements and text. Failed
corrections still contribute no effective statements. The refusal account grants no
dispatch or model-facing result and chooses no subsequent workflow or final-answer
policy. [CLASS-9, CLASS-10, OUT-1, FLOW-3]

**REPAIR-REFUSAL.** RepairExhausted is {source:SourceBlockId,
failed_corrections:DecimalU64,retry_cap:DecimalU64,account:RepairAccount}. Its account
retains the same RecordedRecallRefusal view and original/correction evidence defined by
EFFECTIVE-EMISSION. Exhaustion does not discard that account. The ledger records
state.flow phase repair_exhausted before returning it. This is a conformance outcome,
not component failure. It grants no successful response or action. The caller uses the
existing stopped/refused surface, with run and turn only when answering an open turn.
The service remains available for another input. Lifecycle callers retain their existing
earlier deadline. How they schedule correction passes belongs to the loop. [CLASS-9,
COST-5, FALS-2, R20-12]

**TOOL-STATEMENT.** Keep Message and ToolCall unchanged. For a recovered ToolCall, the
immediately preceding Text block supplies its STE100 request statement. Require one
accepted Binding in that block, whose verb is not a recall key. Its source ID and
binding ordinal zero identify the send, and the original ToolCall block supplies name
and executable arguments. The latter are not misrepresented as STE100. Do not dispatch
without the statement and the pair contract's filing acknowledgment. Missing or
ambiguous association is an operation refusal with source evidence, not a fabricated
binding or a component halt. Spec 05 owns the typed pair record, the copied call payload
and its result. Reason: the statement supplies verb and noun while the execution payload
preserves what the model asked the tool to run. [CLASS-3, STORE-2, PAIR-1, PAIR-3]

A repair of that Text block must yield one accepted statement before releasing its held
call. It can change the statement, but cannot silently replace the original name or
arguments. The system prompt and qualification must test this association. It does not
prove that a shell command safely implements its description. Empty text before a call,
bare calls and UnrecoveredCall never acquire a successful send by inference. Their
visible refusal leaves the agent available to the user. [CLASS-3, CLASS-9, PROMPT-3,
PAIR-1]

With no state-management.ste100 binding, no tool request is dispatched, because no
statement can be accepted. The agent's tool set is empty, and admin refuses a
declaration that elects a tool with no binding. A later loop that needs tools elects the
classifier. This is the operator's ruling of 2026-11-02 on #437 (Q7). [CLASS-3, PAIR-1]

**RECALL.** A model-output Binding whose verb is one of scheme.recall_keys requests the
noun-history action. It must have exactly one noun and no governing condition. This is
an inward call recognized from the classified statement, not a new `sh` tool-set entry
or a new gate tool. `weaver-internal::recall::query(subject)` is a pure constructor
returning a borrowed RecallQuery or EmptySubject. The harness owns the state socket,
executes the foundation's noun query and records its answer as recall. The helper owns
no socket, clock or store. The selected request statement still enters state by the tap
and file seam. Reason: READ-3 fixes the action and lets the model supply only the
subject, while R10 preserves other classification consumers. [READ-1, READ-3, SEAM-3]

A conforming internal call uses the pair amendment's send/return accounting and the
store's bounded read result. A refused read completes that valid pair with its typed
refusal, never an empty successful history. An invalid operation shape instead follows
RECALL-REFUSAL below before pair creation. A valid pair's result can be placed only in a
later decode round, through the existing tool-result grant. It supplements the automatic
retrieval floor. This adds one framework internal member and amends the calculator-only
cap explicitly in section 8. It does not advertise a callable schema or enlarge the
merged tool registry beyond sh. [READ-2, READ-3, PAIR-1, CAP-4]

The exact constructor, borrow and refusal representations are INTERNAL-QUERY and
HARNESS-RECALL in the [internal amendment][internal]. That amendment also names the
harness dependency-set change and its instruments. It carries no store implementation
into the library. [READ-3, SEAM-3]

**RECALL-REFUSAL.** An accepted recall Binding with more than one noun or a
non-null governing condition is a correct operation refusal. Reserve its CallId in
PAIR-IDENTITY's enumeration and retain its original Text index as call_block and its
exact StatementRef. Author RefusalRecord::RecallRequest, defined by
TYPES-RECALL-REFUSAL, before releasing the disposition. Do not choose or concatenate a
subject, invoke the query helper, read state, open a pair or grant a ToolResult for this
request. No empty-history success or not_dispatched cause represents it. Its selected
accepted Text still files normally, and unrelated conforming requests keep their
identities and dispositions. Reason: the language result is valid, but it supplies no
single unconditional noun-history operation. [READ-3, CLASS-9, CLASS-10, PAIR-1]

This choice supplies trace and caller evidence only. It gives the model no ToolResult
or other new feedback for this request, and attempted_call remains true. A later model
round may repeat the same malformed recall until the caller's existing round bound.
This refusal does not itself request a restatement or choose another workflow. Providing
a stored pair and model-facing refusal instead requires the alternative PairRequest
election, not an invented result grant. [READ-3, CLASS-9, OUT-1, STRAT-2]

An Accepted Text reply containing any binding with zero nouns violates MODEL and BINDING
before a checked generation exists. PORT treats it as invalid_result/component failure,
not RecallRequest refusal. A correctly reported non_ste100 result instead follows
ordinary repair. Neither case invents an accepted StatementRef or recall CallId from
rejected or unclassified text. This rule does not change the checker's grammar.
[CLASS-2, CLASS-8]

Use kind refusal, channel internal, origin runtime and subsystem harness, on the same
open turn. causal_parent names the message.assistant sequence containing the referenced
checked statement. Record the exact original CallId and associated StatementRef as
separate identities. Never rebuild one from the other, substitute a guessed original
recall for a correction's attempted recall, or renumber later requests after a refusal.
A repaired external sibling keeps its original CallId and corrected StatementRef.
[FLOW-3, CLASS-9, PAIR-1, STORE-5]

| Refusal state | Event | Required disposition |
| --- | --- | --- |
| Checked invalid operation | Construct exact identity-bearing refusal | Retain the refusal and its checked evidence before fallible author admission |
| Awaiting author | Capacity or recoverable lifecycle wait | Retain the same event, source and original Decision bound |
| Awaiting author | Recorded | Preserve the exact receipt before other fallible work, release the typed operation refusal once |
| Any occupied state | Stop or leave | Revoke successful continuation, retain the required refusal account under existing lifecycle permissions and bounds |
| Any occupied state | Component failure or expired bound | Follow the existing halt account, with no successful operation result or invented pair |

Cancellation does not erase an admitted event or a Recorded receipt. Before Releasing,
settle retained required refusal work while ordinary authoring remains permitted. A
component halt accounts unfinished work under HARNESS-HALT. This rule adds no teardown
reserve, permission to author in Closed or fresh wait interval. A correct refusal alone
never latches component failure. The caller chooses later work through existing ports.
[CLASS-8, FLOW-3, FLOW-4, FLOW-5]

## 7. What is enforced, and by which instrument

**QUALIFICATION.** Protocol fixtures and doubles test mechanics. Production conformance
is a separate pass against the pinned corpus. WeaverAnalysis fixes candidate sets,
calibration/held-out split, task identities and metric definitions before calibration.
It freezes accuracy/obstruction thresholds and chosen limits before the held-out run.
The held-out set cannot tune them. Measure exact verb, noun, condition and span
agreement, false acceptance/rejection, template proof coverage, repair yield, gate wait,
decision wait, cut wait, filing lag and throughput with both directions active. Compare
decoder candidates across all CLASS-7 duties. Select the qualified tuple by the declared
task-completion and cost ordering, not by an unstated post-hoc threshold. [CLASS-6,
CLASS-7, FALS-2, FALS-5, COST-4]

That pass certifies the stated tasks and tuple against frozen criteria. It does not
prove all future inputs conform, replace safety screening or qualify another model.
O02-1 and O02-2 must exist before production cutover. The double is never a fallback for
a serving declaration. [CLASS-4, CLASS-7, PROMPT-2, FLOW-7]

| Claims | Instrument | Protective change that must fail |
| --- | --- | --- |
| PROTOCOL-OWNER, PORT | Manifest, fd-count and fork/exec integration tests, loop-thread review | Link an organ into harness, give the duty a store/gate fd, or replace the legacy label consumer |
| SCHEME, CUSTODY, DECLARATION | Strict-codec and root-custody fixtures, load digest and immutable dictionary tests | Change artifact after inventory, accept an unknown key, or invent a runtime verb |
| MANIFEST-LOCATOR | Agent-uid acquisition fixtures with pinned directories/files, path replacement, link confinement, nonregular files and exact-byte digest checks | Guess a manifest basename, escape the pinned root, reopen a checked path or load unhashed sidecars |
| PARSER, CAPACITY | Normative boundary and long-name corpus with a deliberately undersized adapter | Call capacity a language defect or file an accepted prefix |
| MODEL, BINDING | Model-adapter shape tests plus exact-span held-out corpus | Return sequence scores, accept NaN, select a condition's verb or case-fold a noun |
| CHANNEL | Real SEQPACKET tests at exact datagram and whole-message bounds | Skip total/offset check, accept MSG_TRUNC, or use an incomplete reply |
| PORT, PORT-SERIALIZATION | Single-thread pump with held output and later input | Submit two requests or omit queue time from a model-blocking bound |
| TEMPLATES | Grammar-inclusion negative examples and compile-fail typed-slot fixtures | Certify samples only, allow arbitrary String slots or use an unlisted template |
| LOOKUP-OFFER | No-classifier lookup fixture with exact held senses, changed source/version, noun/verb positions, disabled offer template and a recorded re-emission | Require a classifier rejection, accept caller-supplied prose, bypass a verb check through a noun entry, or decode before the instruction records |
| LOOKUP-OFFER, answer ownership | Original output with several sentences and a one-sentence offer response, both used and unused | Release the bare response, append a second answer, use the response's source/finish for Y or close the turn on the last generation |
| LOOKUP-OFFER, pass cap | Small fixture cap across matches, blocks and original emissions, with pending capacity, cancellation and malformed responses | Omit the cap, overbook pending reservations, refund a consumed grant, reset the count or decode after exhaustion |
| LOOKUP-OFFER, generation binding | Two offers in one turn with distinct Recorded instructions and responses, plus an ordinary response | Swap responses, omit or change a response's instruction parent, or make a private result from caller-supplied source IDs |
| OUTBOUND-CHANGE | Two length-changing splices followed by an offer, reconstructed from real records, plus stale head, byte mismatch, trace pressure and Stop | Apply a change before Recorded, interpret later offsets against the original, branch the chain, rewrite e, or continue after cancellation |
| SEED-CERTIFICATE | Offline produced certificate and shared TYPES-SEED admin/member fixtures | Alter a prompt byte, binding, scheme bytes, expected checker or duty ID and still seed |
| INPUT, REUSE | Gate-to-worker integration with byte/UID substitution, queued input, delayed check and held trace capacity | Parse content in gate, open a turn early, trust payload origin, reuse changed text, start the check clock on queued arrival or after input.offered records |
| OUTPUT-UNIT | Mixed Text/ToolCall messages with sparse selected indices | Renumber indices or skip checking unselected Text |
| DECISION-BARRIER, REPAIR | Multiple-block generation, delayed rejection, repair cap, stop/leave and fake-clock cases | Deliver success early, dispatch before acceptance, omit cap evidence or halt on correct rejection |
| EMPTY-CORRECTION | Requested empty correction below and at cap, held refusal recording, empty original, empty Text and call-only correction fixtures | Resolve the rejected source with no text, count an attempt twice, continue before the refusal is recorded, fabricate a checker result or change the original-generation rule |
| CANCELLED-CORRECTION | Stop/leave before decode completion, during checks/refusals, between two call terminals, with terminal filing held, after complete facts before ledger resumption, and below/at cap | Count an incomplete suffix, treat Recorded as Filed, change an admitted cause, erase or double-count a complete failed pass, depend on extraction timing, renew a bound or reopen cancelled continuation |
| TOOL-STATEMENT, RECALL | Pair and read-port doubles, shell schema regression, real pure helper tests | Bind unrelated text, execute a correction call, register recall at gate or omit the internal return |
| RECALL-REFUSAL | Mixed valid and invalid recall bindings, correction calls, cap, recorder pressure, stop/leave and zero-noun Accepted fixtures | Select a subject, open a pair, renumber a call, lose a corrected source, return before Recorded, count one correction twice or treat invalid classifier evidence as an operation refusal |
| QUALIFICATION | Review of frozen protocol plus held-out qualification run | Accept a tuple whose thresholds were changed after its held-out results |

Every behavioral invariant above must fail under the named removal or inversion. Type
properties use compile-fail or manifest checks. Review-only claims state the review
evidence and cannot be marked passed by a green codec test. Phase A carries the ports,
framing, scripts, tables and negative instruments against the double. Phase B supplies
the normative grammar, model adapter, certificate producer and qualification. Phase A
can be reviewed and merged as specification work but cannot clear the serving cutover by
itself. [FLOW-7, CLASS-7, PROMPT-2]

EFFECTIVE-EMISSION is checked by a multi-block original with accepted siblings, several
rejected corrections and a final valid correction in another emission. Only the ordered
effective StatementRefs reach plan/summary consumers. Removing the private repair proof
or admitting one failed correction into that list must fail the fixture. Pair spies also
require terminals for conforming calls barred by correction purpose or repair
exhaustion, with no gate dispatch. [CLASS-9, CLASS-10, PAIR-1, PLAN-1, STRAT-2]

## 8. Owning-document amendments and foundation deltas

**AMENDMENTS.** The following replacement/addition text is part of the document act,
before implementation. The old label contract remains in force for labels. Its
optionality and retirement do not apply to the new STE100 seam, required where the
declaration elects the classifier binding (the operator's ruling of 2026-11-02 on #437,
Q7). Every owning section also carries the transition sentence from section 0. Reason:
an implementer must not choose between two incompatible contracts or write missing
charter amendments inside a code PR. [FLOW-7, CLASS-8, October 18 A1, R10]

| Owning document and clause | Text to add or replace |
| --- | --- |
| weaver-spu-PRD sections 6 and new 16 | Add a separate STE100 seam between harness and SPU. The SPU checks the fixed language instance and returns complete bindings, a correct defect or component failure. This duty is required where the declaration elects the classifier binding, and holds neither policy nor state. Section 15 continues to govern the optional label scorer. |
| weaver-spu-Spec sections 1 and new 12 | Add the third binary target and its owned module. Add PROTOCOL-OWNER, PARSER, MODEL, BINDING, CAPACITY, CHANNEL, PORT and TEMPLATES with their state tables and instruments. Move the current Open elections section 12 to 13. Section 11 and its label binary remain unchanged. |
| weaver-types-PRD section 2.3 and Spec sections 2 and 4 | Add Ste100Instruction, scheme bootstrap/readiness/refusal types, template types and certificate validation. TYPES-CLASSIFIER remains the request/reply definition. The legacy label trio is neither removed nor reinterpreted. |
| weaver-harness-PRD sections 2 and 4, Spec sections 1, 2.1 and 6 | Add the STE100 duty and pump-owned port, typed template construction, input state table and repair barrier. Permit the pure weaver-internal recall constructor as a member dependency. Legacy Ports::classify retains its separate semantics through the shared pump. |
| weaver-trace-PRD section 3 and Spec section 3 | Keep foundation ste100.result for exact bindings and refusal for refused operations. Extend state.flow with the repair phases and fields below. Legacy classify.request/classify.output remain label traffic. |
| weaver-admin-PRD sections 2 and 4.1, Spec sections 4, 6 and 9 | Inventory the protected scheme, ste100-binary and qualified instruction, carry exact bytes at enter and validate the seed certificate. Admin runs no conformance model. All load work consumes the existing remaining load budget. |
| weaver-gate-world-contract sections 2 and 3 and gate Spec section 4 | At foundation cutover retire the role system seeding line. Harness refuses failed input checks before a turn, returning kind/refusal reason with no run or turn. Gate relays those lines unread and keeps its existing credential and size checks. Named repair-exhausted closes answer an opened turn. |
| weaver-internal-PRD section 2 and Spec sections 1, 2 and 5 | Add the pure noun-query constructor under READ-3 as the second framework member. It accepts only the subject and has no dependencies or I/O. Harness dispatches the query on its existing store seam. No new shell or gate registry entry is created. |
| harness loop documents and Rust worker contract | After cutover all serving input uses AcceptedInput. Every loop instruction follows TEMPLATES and INSTRUCTION-METADATA, including LOOKUP-OFFER on the no-classifier path. Every generation follows the applicable DECISION-BARRIER election. No loop synthesizes the boot system prompt or dispatches a pending/rejected call. |

The complete [harness-SPU STE100 contract][ste100-contract] sits beside the owning
amendments in docs/crates/state-management/ under R20-14. It
governs admission, requests, whole outcomes, lag, failure, custody and pass meanings
without electing transport. CHANNEL owns the transport representation. The [SPU
amendment][spu] supplies new section 12's duty, launch, model-instance ownership and
instruments. TYPES-STE100-ADMISSION supplies the shared bootstrap/readiness structs.
Charter section 4 supplies the exact SPU, types, harness, admin and internal duties.
These are authored clauses, not work left to an implementer. [CLASS-2, CLASS-8, FLOW-4,
SEAM-2]

| Delta | Earlier owner and required change |
| --- | --- |
| C02-1 | TYPES-CONFIG/ENTER and TRACE-LOAD add Ste100Instruction, exact scheme bytes and executable/model identities. flow.scheme keeps its field names and gains the content-derived scheme_id rule. |
| C02-2 | TEMPLATE-CHECK accepts canonical TemplateSpec text for template targets, bindings:[] on accepted template replies, and complete inventory bytes in load. Text targets still require nonempty bindings. |
| C02-3 | HARNESS-CLASSIFY/CLOCK/PUMP add decision_wait, decision_bound and blocked_stage decision. Each result/receipt barrier has one absolute deadline, disarmed during decode or tool execution and never reset by partial traffic. |
| C02-4 | FlowObservation adds repair_requested and repair_exhausted phases, failed_corrections and retry_cap only for those phases. Repair records require source_id. Other phases reject those fields. |
| C02-5 | RefusalRecord gains ProtocolRepair {source_id,case,detail}, case correction_call, empty_correction, missing_tool_statement or ambiguous_tool_statement. These use kind refusal and authorize no filing or halt. EMPTY-CORRECTION defines the added case. TYPES-INPUT defines source_id for each case. |
| C02-6 | TYPES-RECALL-REFUSAL adds the exact RecallRequestRefusal carrier. RECALL-REFUSAL accounts a valid binding with invalid recall shape before pair creation, preserving request identity and correction-attempt accounting. |

The foundation port's logical request/reply shapes are unchanged. C02-1 through C02-6
have their named owning clauses in this set. Spec 05 supplies inward pair accounting,
and 07 shares the scheme's step:<local_id> condition spelling. The
final consumer and finding checks still assess those joined texts. This list is not a
runtime-conformance claim. [CLASS-3, CLASS-9, PAIR-1, PLAN-3]

## 9. Open elections and review evidence

**OPEN.** The following are dependencies, not silently chosen production values. Reason:
the PRD assigns model choice, budgets and qualification to measurement. [CLASS-6,
CLASS-7, CLASS-9, PROMPT-2]

| Item | Method and closure evidence |
| --- | --- |
| O02-1 | Supply the pinned STE100 edition and lexical rights, normative grammar/compiler with rule correspondence, computing dictionary, condition/StepId grammar and negative corpus. Qualification must show its coverage before the scheme can pass. |
| O02-2 | Compare compatible span-model adapters, model digests and instance counts with both directions active under the named tuple. Include the operator's stock-encoder candidate. Select and freeze the artifact and runtime limits before held-out evaluation. No current label head is assumed sufficient. |
| O02-3 | Measure repair yield per additional attempt and task obstruction, then freeze repair_cap and gate/cut/decision waits before the held-out run. Record scheduling and transport contributions. |
| O02-4 | Qualify max_wire_bytes against the largest supported exact source blocks, complete binding answers, scheme and inventory messages, with memory pressure included. The complete admin enter must also fit its separate unchanged MAX_ENVELOPE_BYTES bound. No measured number is invented here. |
| O02-5 | Produce the separate PROMPT-3 document, its review, prompt certificate and the WeaverAnalysis producer/verifier fixtures. No prompt is written by this Spec. |

O02-6 is defined by OUTBOUND-CHANGE, TYPES-EMISSION-CHANGE and
TRACE-EMISSION-CHANGE. Their implementation and instruments must precede any code
that uses a changed Y. The workflow's first splice tags and the placement of literal
checks and shape retries remain open on #437. The workflow also owes offer_pass_cap
from the yield and cost measurement named by LOOKUP-OFFER. This amendment elects no
value for those cells.

The foundation's HARNESS-CLASSIFY replacement addresses the missing mandatory production
result port and preserves the legacy classifier side identified by R10. It also supplies
the template, input, output and seed certification seams absent from the original draft.
It is not yet a production qualification result.

[prd]: state-management-primitives-prd-v0_6.md
[foundation]: state-management-foundation-Spec.md
[transition]:
state-management-foundation-Spec.md#1-applicability-and-the-serving-cutover
[rulings]: state-management-foundation-Spec.md#0-what-this-document-is
[internal]: weaver-internal-Spec-amendment.md
[spu]: weaver-spu-Spec-amendment.md
[ste100-contract]: weaver-harness-spu-ste100-contract.md
[empty-correction-ruling]:
https://github.com/toddwbucy/WeaverAgent/pull/213#issuecomment-6330669954
