# weaver-harness / weaver-spu - STE100 contract

**Status:** MERGED.

**Landing PR:** #439

**Version:** 0.8 **Date filed:** 2026-10-21 **Document ID:**
weaver-harness-spu-ste100-contract **Parent:** weaver-agent-PRD, invariant 5.3
**Editorial:** Per the Working Rules.

**Landing path:** docs/crates/state-management/weaver-harness-spu-ste100-contract.md.
The domain container holds this agreement with the final set under R20-14. Its apex
parent matches the other harness/SPU seams. The state-management PRD charters the
elected duty, without changing that contract parent.

## 0. Scope and applicability

This agreement governs the separate STE100 duty chartered by CLASS-1 through CLASS-10
and October 18 R10. Its parties are the loop compiled into the weaver-harness worker,
the caller, and weaver-spu, the checker. The seam is state-ste100/1. The checker runs
as its own SPU process behind its own Unix socket. It applies at the [foundation
cutover][cutover]. Until then the previous serving contracts apply. The label-scoring,
residency and decode agreements retain their distinct duties. [CLASS-2, SEAM-2, R10]

**The checker is replaced for now** by the plain lookup of `state-management-spec-15`
(VB-LOOKUP), on the operator's word of 2026-12-14 that the classifier adapter "can be
out for now". **This agreement is retired in the documents** with the
`state-management.ste100` election (Spec 15 section 11): no declaration elects the
binding, so no SPU stands as the checker, and the code that carries it retires in the
code act of Spec 15's step 3. It is kept as the record of the seam a classification
adapter may return to, in its own Spec, and describes no part of the agent until then.

Representation, transport and state tables belong to [Spec 02][protocol] and the types,
harness and SPU amendments. This agreement states what the parties may assume, what each
must refuse and what an outcome means. It does not grant the checker a store, tool,
trace or argument-writing duty. Reason: a classification result and the loop's use of it
are separate acts. [CLASS-1, CLASS-2, SEAM-1, SEAM-2, FLOW-1]

This agreement binds where the declaration elects the classifier binding,
state-management.ste100. With no binding, no checker stands, the agreement has no SPU
party for that agent, and the agent converts its emission and files nothing by verb
under Spec 02 DECLARATION. This is the operator's ruling of 2026-11-02 on #437 (Q7).
Reason: the strong requirements came from the first design of the full agent. The work
has since turned to a bootstrap, and a loop with no classifier is a deliberately simple
subset with one job the model can be graded on. Each requirement comes back when a loop
elects the part it belongs to. [CLASS-2, CLASS-3, STORE-2]

## 1. Admission and identity

The harness supplies one immutable scheme and the declared checker artifact. It may
assume that readiness confirms the exact admitted identities and declared instance
count. It must refuse a missing or mismatched admission result and may submit no content
request before readiness. Admission failure prevents serving load completion through the
existing rollback. [CLASS-2, CLASS-4, CLASS-8, PERSIST-6]

For this duty the supplied binding identifies one exact model manifest under Spec 02's
MANIFEST-LOCATOR. The harness passes it unchanged. The checker owns acquisition of
that manifest and its declared inputs, preserves their checked identities through its
last use, and consumes no input outside that declared set. Unreferenced files are not
inputs. Their presence alone does not refuse admission. Ready covers the manifest and
every named input. A substituted or unchecked input cannot satisfy that proof. This
changes no legacy decoder or label binding. [CLASS-2, CLASS-7, SEAM-2]

The lifecycle account of admission failure follows DECLARATION's existing envelope
bound. Exact checker code and detail, including any failed reference identified there,
are preserved when the complete encoded lifecycle refusal fits. An over-bound account
remains a transport failure and follows existing after-load cleanup. It is neither
truncated nor replaced with a new refusal code. Qualification covers the whole encoded
failure envelope, including its wrapper and JSON escaping. No optional lifecycle path is
inferred by parsing checker prose. [CLASS-8, PERSIST-6, SEAM-2]

The checker may assume that the harness supplies the inventory's exact bytes. It must
validate its artifact, grammar, vocabulary and compatibility before claiming readiness.
It refuses an unsupported language construct or incompatible model instead of silently
reducing the language checked. It neither extends the verb set during service nor
changes the scheme between requests. The parties' load pass proves identity and
compatibility, while production fidelity requires the separately recorded qualification.
[CLASS-1, CLASS-2, CLASS-7, STORE-8]

The protected seed certificate is an operator-provided attestation produced by offline
qualification against this same checking contract. It is not a serving store write and
not permission to skip the normal input or output checks. Its producer assumes the
caller's obligations when exercising the checker offline. The certificate's
interpretation and seed verification belong to PERSIST-5 and Spec 02's SEED-CERTIFICATE.
[PERSIST-5, PROMPT-2, CLASS-2]

## 2. Requests and outcomes

The harness supplies an exact whole Text block with its source or input target, or a
template from the recorded inventory with its template target. It retains the target,
scheme and bytes until the result is disposed. The checker may assume one outstanding
request and must return one complete, correlated result. It may divide computation
internally, but it cannot return a partial acceptance that permits a prefix of the
requested block to be filed. [CLASS-2, CLASS-4, STORE-3, PLACE-4]

For accepted Text, the result binds every admitted statement's verb to its noun or nouns
and governing condition, with exact source spans. The harness validates the
representation and correlation before using it. Acceptance is a qualified
language/binding judgment, not a claim of truth, safety or authorization. The checker
does not know whether the partition selected that source for state. [CLASS-2, CLASS-4,
STORE-2, STORE-3, TAP-1]

Each accepted Text binding has one or more nouns. An Accepted reply with no noun for
a binding is a malformed result and follows component failure, not an invented
accepted recall request. A valid compound or conditional binding can instead violate
the recall operation's narrower shape. Spec 02 RECALL-REFUSAL belongs to the harness
and does not change the checker's grammar or authorize a fabricated non_ste100 result.
[CLASS-2, CLASS-8, CLASS-9, READ-3]

For a template, acceptance means that every substitution from its declared classes
satisfies the checked grammar. It is not sampled approval of a few example expansions
and carries no invented bindings over template syntax. The harness may instantiate only
the certified template and typed substitution classes. Arbitrary strings cannot acquire
that certificate. [CLASS-2, FLOW-8, PROMPT-2, review S2]

A correctly reported language defect is an ordinary result. The harness records it and
refuses external input or restates a model emission under CLASS-9. A bad template
refuses load or its current operation. None of those outcomes is component failure. The
checker cannot request a retry or decide when the agent's plan, input or model response
is accepted. [GATE-1, CLASS-8, CLASS-9, CLASS-10, PLAN-5]

The checker judges the model's emission, e, as the decoder emitted it. Each correction
is itself a model emission, judged as e. A valid correction enters the harness's
EffectiveEmission under Spec 02, which is the agent's act Y of OUT-1. Y is what leaves
the gate and what the store files, and the trace keeps e. This is the operator's ruling
of 2026-11-01 (ruling A), confirmed on 2026-11-02 (#432). [OUT-1, CLASS-9, CLASS-10]

A crash, absent terminal result or malformed result is component failure. Capacity that
prevents a conforming input from being checked is absent work, not a language defect.
The harness refuses wrong targets, changed schemes, invalid spans, extra results and
incompatible reply vocabularies. It does not reinterpret a label score or channel
closure as an accepted STE100 result. [CLASS-2, CLASS-8, FLOW-4, R10]

## 3. Ordering, lag and termination

The harness records the load before the checker starts and records every complete result
before reuse, filing, repair or a dependent decision. No reply changes an earlier trace
event. Template checks complete before boot placement and opening the user channel. The
checker authors no trace event of its own. [FLOW-2, FLOW-3, SORT-4, PROMPT-1, PERSIST-6]

Ordinary output lag is measured. Where a check blocks input, a cut or another model
decision, the harness owns the declared bound and its failure disposition. Partial
progress does not renew a bound. A pending result below the bound is not missing. A
result still pending at the bound is missing and the flow halts. The checker may not
extend that wait by withholding its terminal answer. [CLASS-6, CLASS-8, GATE-1, MARK-4,
FLOW-4]

Once failed, the serving flow does not reattach this checker and continue. The halt
stops further decisions and uses the foundation's terminal account. It creates no
recovery dump under October 18 R3. During orderly teardown the parties account for an
outstanding exchange rather than inventing success from closure. [FLOW-4, FLOW-5,
October 18 R3]

## 4. Custody and permitted effects

Only the paired caller may submit requests to a checker instance. Neither party permits
another child or caller to acquire this access. The checker receives no capability to
read the store, modify the trace, dispatch tools or place text in the argument. Its
model instances share one immutable scheme and answer through the one owned port. The
harness remains responsible for source attribution and one-time disposition. [SEAM-1,
SEAM-2, FLOW-1, FLOW-8]

The trace remains the operating agent's one content feed into state. Reusing accepted
input labels requires the same bytes, scheme and single-use target token, followed by
the normal selected tap copy. A conformance result alone never grants a store write.
Correct rejection owes no filing. [FLOW-1, FLOW-2, CLASS-4, CLASS-10, STORE-8]

## 5. Vocabulary and definition sites

The floor's state_flow module owns Ste100Instruction, Ste100Bootstrap, Ste100Ready,
Ste100AdmissionRefused, Ste100Target, Ste100Request and Ste100Reply. Their
representations are TYPES-CONFIG, TYPES-STE100-ADMISSION and TYPES-CLASSIFIER in the
[types amendment][types]. TemplateSpec and its slot vocabulary are Spec 02's TEMPLATES,
carried as shared floor types. No legacy LabelDirective, LabelAnswer or LabelRefusal is
an alias for this vocabulary. [CLASS-2, CLASS-4, SEAM-2, R10]

Binding, NounBinding, Span and source identity use the existing foundation definitions.
The harness owns the private AcceptedInput, TemplateExpansion and EffectiveEmission
capabilities. They are local proofs of disposition, not checker-issued permission to
act. [CLASS-4, CLASS-9, SEAM-1, STORE-3]

## 6. Conformance and changes

| Claim | Owning instrument and required evidence | Protective change that must fail |
| --- | --- | --- |
| Admission identity | TYPES-STE100-ADMISSION and SPU-STE100 readiness corpus | Accept a mismatched scheme, model, count or initial limit |
| Manifest custody | Spec 02 MANIFEST-LOCATOR acquisition fixtures | Reopen a checked pathname and consume its replacement instance, or consume an undeclared input |
| Admission-failure account | Exact-bound and one-byte-over complete lifecycle envelopes, including escaped detail and wrapper | Measure only detail bytes, truncate an oversized account or infer an optional path from prose |
| Whole result and correlation | CHANNEL/PORT tests plus the harness ledger fixture | Accept a partial answer, wrong target, extra reply or legacy label score |
| Meaning of a pass | MODEL/BINDING corpus and TEMPLATES inclusion proof | Treat samples as template proof or a capacity fault as bad language |
| Defect versus failure | INPUT/REPAIR and terminal fault matrix | Halt on correct rejection, continue after broken checking or report closure as success |
| Trace and one feed | HARNESS-CLASSIFY, REUSE and TRACE-RESULT fixture | Use an unrecorded reply, reuse different bytes or write without a tap copy |
| Custody | Process/descriptor and manifest instruments | Give the checker another organ's handle or add a second harness owner |
| Bounds and lag | Pump fixture under gate/cut/decision waits | Reset the deadline on partial traffic or halt background lag by age |

These instruments prove the named mechanics under their fixtures. The production
grammar, model and template evidence remains the separate qualification required by
CLASS-7. A double never certifies a production language instance. Both parties and their
owning documents change together before code relies on a changed contract. [CLASS-7,
FLOW-7, SEAM-2]

[cutover]:
state-management-foundation-Spec.md#1-applicability-and-the-serving-cutover
[protocol]: state-management-spec-02-protocol-classifier-gate.md
[types]: weaver-types-Spec-amendment.md
