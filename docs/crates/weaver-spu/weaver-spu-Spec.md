# weaver-spu - Spec

**Status:** MERGED. Cut 2026-08-02, seventh of the Spec pass and the last of the set.
Code is written against it under the gates of Working Process section 6.

**Date filed:** 2026-08-02
**Document ID:** `weaver-spu-Spec`
**Parent:** `weaver-spu-PRD`
**Editorial:** Per the Working Rules.
**Landing PR:** #417

---

## 0. What this document is

Build instructions for `weaver-spu`: the binary's layout, the two channel ends
it holds, the residency mechanics, the decode submodule's interior, the family
libraries' shape, and the elections a builder would otherwise invent. It is
derived from `weaver-spu-PRD` and from the contracts this crate is party
to, `weaver-coordinator-spu-contract`, `weaver-coordinator-spu-decode-contract` and
`weaver-coordinator-spu-classify-contract`, together with `weaver-organ-channel`,
the drawn material the first of them draws.

Level discipline. The charter says what the crate needs and why. This document
says how it is represented, and per gate G2 it elects against grounds the
charter and the contracts state rather than developing grounds of its own.
Where this document and the charter disagree the charter yields nothing.

**This document declares its crate's assertion records and no other record,**
per Document Format sections 3 and 4 as of the notation of 2026-08-03, which
retired the no-records sentence this paragraph replaces. The charter stays the
source of this crate's node, its parent edge, its two floor links as this act
corrects them, and its two declared seams, and a Spec that restated any of them
would give the mapper two sources for one record, per that format's section 1.
What this document sources is the claims code must conform to, declared at the
clauses that argue them rather than gathered in one place, per that format's
section 6, and `asserts` runs from the crate rather than from this document,
which is why the document needs no node of its own.

**A claim this Spec cites and another Spec argues carries no record here,** and
there are nine of them, named again in section 10 with the crate that declares
each. Five are `weaver-types-Spec`'s. The floor's exhaustive wire enums are that
Spec's section 4.2. The `SOCK_SEQPACKET` election, the 64 kibibyte envelope
bound that election carries, and the lifecycle channel's JSON encoding are its
section 4.3, the bound being a record that Spec declares beside the election
rather than inside it, which makes the first two a pair of records and not one.
`ModelBinding`'s ordered device set is its section 2. Three are
`weaver-coordinator-Spec`'s: the descriptor numbering with the order of the two ends
of section 2.2, the OS-surface election of section 2.4, and the fork discipline
that leaves this process two inherited descriptors, of sections 2.2 and 8, which
`weaver-coordinator-spu-contract` section 1 requires of the coordinator loop and this
crate relies on rather than re-tests. The ninth is `weaver-trace-Spec`'s, the
absent-rather-than-zero serialization of its sections 3 and 10, which this
crate's own refusal to produce an empty vector meets from the other side.

**It is written from the merged corpus, with the salvage survey as its quarry
map.** The salvage survey, at
`git show 0bca344:docs/archive/weaver-spu-salvage-survey.md`, records what the quarry
tree holds, what maps across, and the seven places its working code yields to
merged rulings, the seventh filed with the device-assignment ruling. This
document elects against the merged corpus and cites the
survey where a mechanic's provenance matters, per the ruling of 2026-08-01
that keeps the old tree's Specs out of the pass.

**Two corrections to merged documents land in this act, because this Spec
cannot be written truthfully without them,** and both are the token
workflow's own reach arriving late. The charter's section 6 said this crate
does not link `weaver-traits`, and the framing ruling made the family library
render the coordinator loop's canonical messages, so it does. The handoff of
the coordinator loop's Spec placed one inherited descriptor at number 3, and the decoder
cut gave this crate a second channel, so the placement needs two numbers and an order.
Each is corrected where it lives, in this act, rather than filed.

## 1. The crate

**One binary, forked and exec'd by the coordinator loop during the enter fan-out,** per
apex section 12. Nothing links this crate: it is a process the coordinator loop starts,
not a library it calls, which is what the seam being a socket rather than a
link means read as a manifest fact.

```graph
node: spu-one-binary
kind: assertion
tag: manifest

edge: asserts
from: weaver-spu
to: spu-one-binary

edge: grounds
from: spu-one-binary
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**Layout.** The crate is the umbrella's substrate, per charter section 2: the family
libraries and the socket presentation, with each semantic domain in its own submodule.
One submodule exists. The rows below are read from `crates/weaver-spu` rather than kept
beside it: the modules under `src` other than the test modules, the family modules
standing on one line here, with the build script and the kernels directory. The test
targets are section 1.2's and are not repeated here. **Nothing holds this table to the
tree**, and it drifted to two paths no file answered to and six unlisted modules before
the reading of 2026-09-15. The walk that would catch the next drift belongs beside the
fixture surface's own, which section 1.2 names, and is not bought here, so a reader
wanting the rows current takes the walk rather than trusting them.

    src/lib.rs                  the module declarations, and the lib target the
                                doctest instruments run under
    src/main.rs                 entry, the hygiene sets, the service loop
    src/bin/classify.rs         the classify arm's own binary, section 11
    src/channel.rs              the two channel ends and envelope I/O, section 2
    src/residency.rs            admit and release, and the device judgment that
                                is the third free step, section 3
    src/artifact.rs             resolution and the header read, the first two
                                free steps, and the weights hash, section 3
    src/measurement.rs          measurement production, section 6
    src/readout.rs              the residual tap and its reduction, section 7
    src/sampling.rs             the carried set, its ranges, and the session
                                parameters' dispositions, section 8
    src/artifact/directory.rs   a GGUF file's metadata and tensor directory
    src/devices.rs              the admission judgments that read the process
                                environment or the driver, section 3
    src/division.rs             the even layer split of a multi-device GGUF load
    src/room.rs                 room per device for a GGUF artifact
    src/placement.rs            placement facts on the decode owner
    src/emission.rs             the emission's text from its bytes, section 6
    src/lora/                   the adapter request, its preflight and the
                                placement observer
    src/family/mod.rs           the family surface and its registry, section 5
    src/family/rendered.rs      a render, its spans of outside text and the pieces the
                                tokenizer takes, section 5
    src/family/recorded.rs      a recorded render's markers, read by the recorded
                                identifiers, section 4.6
    src/family/<name>.rs        one module per family
    src/decoder/mod.rs          the decode submodule, section 4
    src/decoder/session.rs      the resident session and its append path
    src/decoder/backend.rs      the backend seam, GGUF and native as peers
    src/decoder/gguf.rs         the GGUF backend
    src/decoder/gguf_tap.rs     the GGUF tap, the readout's one unsafe surface
    src/decoder/gguf/theta.rs   the `engine` and `device` blocks on GGUF,
                                sections 3.1.1 and 3.1.2
    src/decoder/scales.rs       one context per adapter scale
    src/decoder/native.rs       the candle-native backend
    src/decoder/native_pair.rs  the native forward sharded across two devices
    src/gpu/mod.rs              the device queries the admission judgment reads,
                                compiled under `cuda` alone, section 3
    build.rs                    the kernel compile, gated on `cuda`
    kernels/transformer.cu      the salvaged kernels, section 10
    kernels/PROVENANCE.md       what crossed and what has not

**`kernels/transformer.cu` would owe a conformance header and the verbatim carry
is what it would owe it under**, CUDA being a supported unit since the operator's
ruling of 2026-09-17 and the header rule suspended until release since
2026-09-27. **No act may write that header while the carry stands**, and the
reason rather than the reading is what this row states: the file crosses verbatim
under section 10's claim, `kernels/PROVENANCE.md` records the hash that makes the
claim checkable, and an edit adding a header falsifies the very assertion the
header would cite. That file carries the rest of it. The header the kernel does
carry is the previous program's and resolves to nothing here, and which assertion
the kernel should cite is a question for this Spec at the act that takes the
kernels off the verbatim carry. The obligation is therefore reported rather than
exempted, an exemption being a hole where a reading is an answer, and until release
nothing reads its standing, the census that read it having retired on 2026-09-27.

**`src/bin/classify.rs` is a second `[[bin]]` target, and `spu-one-binary` above
reads as one.** The manifest declares more than one, and section 11 states the
classify arm's in prose, so this table and the clause that opens this section
disagree. **This act
reads the layout and does not re-cut the record**, because which way the clause
settles is not a layout reading: narrowed to the serving binary it leaves the
classify arm as a declared second target, retired it takes with it whatever the
record was buying, which on the prose beside it is that nothing links this crate
rather than that one target exists. The second moves the record set and the
counts section 10 states. The finding is at
`docs/project/audit-2026-09-14-the-corpus-against-v5.md` under the heading on a
manifest tag its own manifest falsifies. **The instrument
that stands pins the declared set of bins**, in
`crates/weaver-spu/tests/manifest.rs`, and not one target, while `src/lib.rs`'s
header still cites `spu-one-binary`.

**A later operation type is a sibling of `decoder/`, in its own process.**
Per charter section 13.1 the encoder and the other operation types arrive as
their own submodules with their own sockets, and per the operator's ruling of
2026-08-02 each runs in its own process under this domain root. Nothing is
laid in for them: no trait, no variant, no feature, no socket bound early. What
this layout does provide is that adding one is adding a directory beside
`decoder/`, which is the reversibility test passing on this crate's own future.
**The absence is review's, and the ground is stated rather than assumed.** Its
feature half is mechanical already, section 1.1's gates being a manifest fact,
and what remains is an absence with no name to pin: a doctest fixes a named
shape and there is no shape here, the claim being about what was not written for
a submodule that does not exist. This is one of the few places in this Spec
where review is the instrument available rather than the instrument unbought.

```graph
node: spu-nothing-laid-in-for-later-operations
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-nothing-laid-in-for-later-operations
```

**Edition and toolchain.** Edition 2024 on the pinned nightly. Unlike the
floor, this crate may use a nightly feature where the GPU path needs one, and
names any it takes at the site, because a nightly requirement here is a
requirement in one binary rather than everywhere.

### 1.1 The dependency set, and each is argued

**Internal, and one of them is a correction.** `weaver-types` is the charter's
floor link, taken **without its `config` feature**, because this crate reads no
configuration file, per charter section 3, and a parser in a process whose
argument is that it holds little is the weight `weaver-types-Spec` section 1
gates against. **`weaver-traits` is now a second floor link, which corrects
charter section 6 in this act.** That section said this crate draws no trait
and ended by leaving the answer to the decode workflow, and the decode workflow
changed it: the framing ruling of 2026-08-02 has the family library rendering
the coordinator loop's canonical messages, and
`weaver-coordinator-spu-decode-contract` section 7 draws the message model from
`weaver-traits` into this crate accordingly. The link follows the draw, per apex section
5.3, which is what makes the party list checkable against the dependency graph. **This
record carries both floor edges.** That the crate links the floor at all is 5.1's, the
floor being shared vocabulary a socket cannot carry, and that `weaver-traits` in
particular is linked is 5.3's, the draw determining the set. The feature the
`weaver-types` link is taken without grounds in nothing, being a build election that
would read the same under any invariant, per 5.1 as corrected on 2026-08-04.
`provider-trait` is still not implemented here and the charter's reasoning for that
stands untouched: the abstraction lives at the coordinator loop's composition root, on
the far side of this seam's transport.

```graph
node: spu-two-floor-links-types-without-config
kind: assertion
tag: manifest

edge: asserts
from: weaver-spu
to: spu-two-floor-links-types-without-config

edge: grounds
from: spu-two-floor-links-types-without-config
to: axiom-floor-is-vocabulary-behavior-is-socket

edge: grounds
from: spu-two-floor-links-types-without-config
to: axiom-contract-is-a-complete-interface
```

**External, the model half.** The two fork pins are the load-bearing dependencies of the
whole crate and the survey names them preconditions. `llama-cpp-2` and `llama-cpp-sys-2`
come from the same git source and revision, never one from the fork and one from the
registry, because two sys crates resolve to two distinct types for one C library and the
flash-attention policy type stops typechecking across them, which the archived tree
recorded against itself. The fork exists for one reason, the ggml scheduler's eval
callback, which is the only route to per-layer activations from a GGUF model without
replacing the engine, and section 7 makes that seam a compile-time pin rather than a
comment. `candle-core`, `candle-nn`, and `candle-transformers` come from their own
pinned fork for `forward_with_intermediates`, the readout's working path, and the qwen2
rotary precision fix: the angle is computed in fp32 and the sine and cosine are cast to
the model dtype afterwards. The pair builder holds that ordering in this crate and is
read directly, and the single card holds it inside the fork's private rotary, which is
watched through the generation: past position 256, the first integer BF16 cannot hold,
the single card agrees with the pair only while both keep the angle. This describes
revision `aee9af9c3e0b23ab9188a492d0b3ebdb5f3a3f4b`, which the pins below record.
`cudarc` is caret-pinned rather than exact, so Cargo unifies this crate's device handles
with candle's inside one minor line, exactness coming from the lock file rather than
from a requirement that becomes unsatisfiable the day candle raises its floor. The
manifest requires `0.19.8` and the lock resolves `0.19.10` as of #684, the first release
whose build script accepts the CUDA 13.4 toolkit.

**The pins, recorded here because no document of this corpus carried them
until 2026-08-06.** `llama-cpp-2` and `llama-cpp-sys-2` both resolve to
`https://github.com/toddwbucy/llama-cpp-rs` at revision
`4389729fdb0bff3d6d98279ad1fbdad64cda8321`, the fork's branch
`weaver/v1.1.1-on-8057364`, moved 2026-12-14 from `bebe55d6` (branch
`weaver/tensor-split-on-ecce255`). It is utilityai main `8057364`, which vendors
llama.cpp v1.1.1 (`1579b02545274244eb159d204218d8dfab37baf0`) unpatched, with the
fork's own commits replayed on it: the scheduler eval callback, `load_from_splits`
and the idempotent relink. The two upstream cherry-picks `bebe55d6` carried on
`params.rs`, `with_tensor_split` (`e7af607`) and override appends that no longer
overwrite slot 0 (`ef551b0`), are in `8057364`. An engine citation at `e21cdc11`,
`ecce255` or `bebe55d6` names the previous engine, llama.cpp b8783.
`ecce255bcb14dd6d88f184cc8776c23a85afafeb` had moved 2026-08-17 from `277e4100`
by the split-artifact ruling: the fork gains `load_from_splits`, the
explicit-set door llama.cpp holds for callers whose paths carry no sibling
pattern, which is what a descriptor path is, and the build script's DLL
relink becomes idempotent under concurrent builds. `candle-core`, `candle-nn`,
and `candle-transformers` resolve to `https://github.com/toddwbucy/candle` at
revision `aee9af9c3e0b23ab9188a492d0b3ebdb5f3a3f4b`, moved 2026-09-26 from
`429615148582d62f285879b97cb63dbdd17b47fd` on the operator's ruling of that date.
The new revision is the fork's merge of its pull request #33 and holds the old
one as an ancestor, so `forward_with_intermediates` and the qwen2 fp32 rotary
fix carry over unrewritten. It adds upstream through `aebc405d` of 2026-09-25,
which brings cudarc `0.19.10` and removes `ug`, and the fork's fix for upstream
regression #3972, where `rms_norm` failed on every checkpoint without a norm
bias. **No revision between upstream's of 2026-09-02 and this one is a safe
pin without that fix**, which upstream has not yet merged. **A bf16 reading
does not carry across this move**: greedy tokens agree while logits move by up
to 0.5, reduction order changing under upstream's kernel work, and f32 is
bit-identical, so a bf16 figure compared across the two revisions is re-taken
at this one. **`candle-flash-attn`
is not a fourth name resolving to it,** the manifest declaring it nowhere and
`Cargo.lock` holding it nowhere: it shares the pin as a value rather than as a
resolution, which is what the manifest states and what this clause overstated
until 2026-09-15. The manifest delegates that value to this section by name, so
this clause is the only place it lives. No branch is named for either fork,
because a branch tip moves and a pinned revision does not. Both are full
revisions rather than abbreviations, because an abbreviation is unambiguous only
until the repository
it names grows a collision, and this Spec is the durable record.

**The engine is built without HTTPS, because nothing in the agent downloads a model.**
The build holds the rule in the repository's `.cargo/config.toml`, which forces
`CMAKE_DISABLE_FIND_PACKAGE_OpenSSL=ON` for every cargo run started inside the tree. Both
stack scripts export it as well for every cargo run they make
(`deploy/engine-libraries.sh`), a belt beside the file. The fork's build script passes
every `CMAKE_*` variable in its environment to cmake. llama.cpp's one OpenSSL lookup, in its vendored
cpp-httplib, then finds nothing, and httplib is compiled without TLS. httplib serves only
llama.cpp's model downloader, `common/download.cpp` and `common/hf-cache.cpp`, in
llama.cpp's `common` library. **Since the llama.cpp v1.1.1 pin that library is built
shared**, `libllama-common`, because the fork's `common` feature, which `try_accept`
needs, builds it so. No member links it: the SPU's NEEDED entries name libggml,
libggml-base and libllama and no other engine library. The stack does not carry it, since
the stack scripts install `libggml*.so*` and `libllama.so*` alone, and an update removes
a copy an earlier install carried (`deploy/engine-libraries.sh`, `LIB_RETIRED_GLOBS`).
Before that pin it was static, and the linker took neither the downloader nor httplib
from it, since nothing in the SPU calls them. On 2026-11-11 `weaver-spu`,
`weaver-spu-classify`, `worker` and the five engine libraries named no libssl or libcrypto
and held no httplib or X509 symbol, in the stack installed before this rule and in a build
under it alike. The rule was forced that day, when the box's OpenSSL moved to 4.1.0 and
the cpp-httplib 0.40.0 in the vendored llama.cpp at `e21cdc11` stopped compiling against
it (a `const X509_NAME*` passed where `X509_NAME*` is taken). It is revisited at the next
engine move, and an httplib that compiles again does not by itself lift it, since the
agent still downloads nothing. At v1.1.1 (`1579b0254`) the vendored httplib compiles
against OpenSSL 4.1.1 again (measured 2026-12-09), so the rule now stands only because
the agent downloads nothing. **The fork's build script does not rerun when the variable
changes**: it declares no `rerun-if-env-changed` for `CMAKE_*`, so a target whose engine
was configured before the rule keeps HTTPS on. Each stack script reads the engine's
configure cache after its build and refuses an engine that does not record the lookup
off, naming a fresh target first and then the `cargo clean` that removes it.

**Vendoring to crates.io was tried against `0.11.0` on 2026-09-28 and cannot land at
that release**, which is the record #699's items 639.2 and 639.3 ask for where the move
does not go. Read from the published sources rather than from the fork's account of
them, crates.io `candle-transformers` 0.11.0 carries no `forward_with_intermediates` in
any model, its `qwen2` builds the rotary tables BF16-first, the ordering the fix of this
section retired and its single-card watch fails on,
`the_single_card_keeps_its_rotary_angle_past_position_256` in `tests/native_loaded.rs`,
and crates.io `candle-nn` 0.11.0 lacks the fork's `layer_norm` lookup of a legacy weight
and bias name, the fix for upstream regression #3972. The `cudarc` requirement matches,
`0.19.8` caret on both, so the lock is not what stops it. The fork stays until an
upstream release carries all three, and the pin above is the one to move it from.

**Why the values sit in a Spec at all, which is a question worth answering.** A
revision is representation and belongs here rather than in the charter. What
made recording them urgent is that they lived in exactly two places, the
archived tree's own manifest and a workshop note under no version control, and
the first of those is what phase two's closing checklist deletes. The survey
delegated them, saying both pins are named in the workspace's standing notes,
which was true and is not a home: a note outside every repository is outside
every gate. The G6 sweep of 2026-08-06 found the delegation and this clause
closes it. The forks themselves are external and survive the deletion, so what
was at risk was never the code, only the two numbers that say which commit of
it this program was built against.

**They are verified at first use and not assumed from this page.** The survey's
precondition stands: the llama-cpp fork is confirmed to expose the eval-callback
seam and the candle fork to carry `forward_with_intermediates` at the moment the
crate first builds against them, per section 7's compile-time pin, because a
revision recorded in a document and a revision that still does what the document
claims are two different facts.

```graph
node: spu-fork-pins-resolve-as-pinned
kind: assertion
tag: manifest

edge: asserts
from: weaver-spu
to: spu-fork-pins-resolve-as-pinned

node: spu-cudarc-caret-pinned
kind: assertion
tag: manifest

edge: asserts
from: weaver-spu
to: spu-cudarc-caret-pinned
```

**External, the rest.** `serde_json` for the lifecycle channel's envelopes,
whose JSON election is `weaver-types-Spec` section 4.3's and carries no record
here. `nix` for the OS surface, on the grounds `weaver-coordinator-Spec` section 2.4
argued and this crate inherits: the calls are `recvmsg`, `fcntl`, the dumpable
`prctl`, and the descriptor adoption of section 2. `safetensors` for the native
backend's weights, `half` and `bytemuck` for host-side tensor math,
`tokenizers` for the artifacts' tokenizers, `blake3` and `walkdir` for the weights
hash of section 3.

`sha2` supplies SHA-256 for the LoRA adapter file's digest that admission compares
with the declared `sha256` (the adapter binding amendment, ADP-2, under the LoRA
loading amendment's LORA-2), and for the engine libraries' digests in section 3.1.1's
`build.libraries`. It uses the workspace lock's existing 0.10 package. The older
weight-container BLAKE3 identity keeps its separate meaning. The admission tests pin
exact-byte hashing and refuse a mutated adapter file before the backend loads it. No
STE100 scheme, grammar blob or classifier manifest is hashed here, since the
`weaver-spu-ste100` checker bin is retired (`state-management-spec-15` section 11).

**What does not cross, from a working tree that had it.** No HTTP client and no
model downloader: an artifact this crate cannot reach is a refused admit, per
charter section 4.1, and fetching one would make this crate a provisioner of
the operator's own artifact. No logging crate, per the corpus's one-account
rule. No async runtime in this pass, the service being one directive at a time
against one resident session, and the executor question belonging to the
measurement `weaver-traits-Spec` section 6 names. That service is one
residency's, on the operator's ruling of 2026-12-09, "Serial rules are per
residency." No multi-model catalog and no
apparatus for holding more than one agent's model in one process, both dissolved
by one SPU per agent, per the survey.

```graph
node: spu-no-runtime-no-logging-no-http
kind: assertion
tag: manifest

edge: asserts
from: weaver-spu
to: spu-no-runtime-no-logging-no-http
```

**Feature gates are two and each names what it buys.** `cuda` compiles the
kernels of section 10 and the native backend's device path. `gguf` compiles the
llama.cpp backend. A build with neither compiles the channels, the residency
bookkeeping, and the family libraries, which is what keeps the family surface
testable on a machine with no device.

```graph
node: spu-two-feature-gates
kind: assertion
tag: manifest

edge: asserts
from: weaver-spu
to: spu-two-feature-gates
```

**The `gguf` gate is on by default as of 2026-08-23, and `cuda` is not.** The two gates
were written together and only one of them earns its default. The argument the pair
carried, that a build with neither keeps the family surface testable on a machine with
no device, covers `cuda` and does not cover `gguf`: llama.cpp builds and runs on the
host, so the GGUF engine's entry selection, marker promotion, and decode tests need no
card. Gating them bought nothing the argument named and cost twenty-eight tests, which
`cargo test --workspace` could not reach because the gate they sat behind was off.

**What the default costs, stated because it is a real cost.** A workspace build
now compiles llama.cpp, so a machine building this tree whole needs the C++
toolchain that build requires. A machine doing floor work alone is unaffected,
since `cargo build -p weaver-types` reaches no engine. The trade is that
whole-workspace operations gain a toolchain requirement and the workspace
command gains the family surface, and the second is what the gate said it
wanted to preserve.

**`cuda` stays gated and the reason is unchanged.** It needs a device, a build
that compiled candle CPU-only while claiming the device would load every
safetensors artifact into host memory, and the room judgment at admit cannot
see that lie. A machine with no card still builds and still runs everything
that does not need one.

**The engine's own device support rides this crate's gate rather than its
dependency line.** It was unconditional until 2026-08-23, which was harmless
while `gguf` was off by default and became a defect the moment it was on: a
host build would have compiled llama.cpp against CUDA and demanded that
toolchain on a machine with no card, which is the opposite of what the gate is
for. The weak form keeps it conditional on `gguf` rather than pulling the
engine in. **Read by a run rather than by the dependency tree**, which does not
render weak features: under `cuda` the engine reports finding the devices and
assigns layers to one, and under the default it reports no device at all.

```graph
node: spu-gguf-is-the-default-gate
kind: assertion
tag: manifest

edge: asserts
from: weaver-spu
to: spu-gguf-is-the-default-gate
```

### 1.2 The fixture surface, and what a machine can run

**A skip is a pass to the harness.** `tests/loaded.rs` states the rule this section
generalises: an explicit request that cannot be met is a failure rather than a skip,
because a green run on a machine without the fixture reports that the engine was
watched decoding when nothing was decoded. The implicit skip survives only where no
variable names the artifact and none stands at a default.

**What was missing is the account.** A green result carried no record of which subset
produced it, and no document enumerated what a machine would need to run everything.
This section is that enumeration, and the manifest test pins it so the table cannot
drift behind the tests.

Two feature gates decide which targets compile at all, per section 1.1, and Working
Process section 6 names the two invocations that reach them.

| target | gate | fixtures it reads |
|---|---|---|
| `entry.rs` | none | none |
| `manifest.rs` | none | none |
| `seam.rs` | none | none |
| `markers.rs` | `gguf` | `WEAVER_VOCAB_<FAMILY>`, one per registry entry |
| `granite_heldout.rs` | `gguf` | `WEAVER_GRANITE_R1_HELDOUT`, `WEAVER_VOCAB_GRANITE` |
| `granite_codebench.rs` | `gguf` | `WEAVER_CODEBENCH_PROMPTS`, `WEAVER_VOCAB_GRANITE` |
| `selection.rs` | `gguf` | `WEAVER_ARTIFACT_GEMMA4`, `WEAVER_ARTIFACT_MISTRAL_SMALL`, `WEAVER_ARTIFACT_PHI4`, `WEAVER_ARTIFACT_PHI4_MINI`, `WEAVER_ARTIFACT_SMOLLM2` |
| `classifier_room.rs` | `cuda` | none |
| `classifier_scores.rs` | `cuda` | none |
| `native_loaded.rs` | `cuda` | `WEAVER_ARTIFACT_QWEN25_SAFETENSORS`, `WEAVER_ARTIFACT_QWEN25_32B`, `WEAVER_TEST_GGUF`, `WEAVER_ARTIFACT_COLUMN_LAYERS`, `WEAVER_MEASURE_PACE` |
| `loaded.rs` | `cuda` and `gguf` | `WEAVER_TEST_GGUF`, `WEAVER_ARTIFACT_QWEN25_SAFETENSORS`, `WEAVER_ARTIFACT_COLUMN_LAYERS`, `WEAVER_ARTIFACT_COLUMN_WIDTH` |
| `two_card.rs` | `cuda` and `gguf` | `WEAVER_ARTIFACT_TWO_CARD`, `WEAVER_ARTIFACT_SPLIT` |
| `readout_neutral.rs` | `cuda` and `gguf` | `WEAVER_ARTIFACT_READOUT`, `WEAVER_ARTIFACT_READOUT_LAYERS` |
| `observed_division.rs` | `cuda` and `gguf` | `WEAVER_ARTIFACT_DIVISION` |
| `engine_settings_identity.rs` | `cuda` and `gguf` | `WEAVER_IDENTITY_ARTIFACT`, `WEAVER_IDENTITY_OUT` |
| `request_identity.rs` | `cuda` and `gguf` | `WEAVER_IDENTITY_AFTER`, `WEAVER_IDENTITY_ARTIFACT`, `WEAVER_IDENTITY_BEFORE`, `WEAVER_IDENTITY_OUT`, `WEAVER_IDENTITY_SHAPE` |
| `lora_proof.rs` | `cuda` and `gguf` | `WEAVER_LORA_BASE`, `WEAVER_LORA_BASE_BLAKE3`, `WEAVER_LORA_ADAPTER`, `WEAVER_LORA_ADAPTER_SHA256`, `WEAVER_LORA_SCALE`, `WEAVER_LORA_DEVICES`, `WEAVER_LORA_ENTRIES`, `WEAVER_LORA_REPORT`, `WEAVER_LORA_PINNED_ID` |
| `lora_heldout.rs` | `cuda` and `gguf` | `WEAVER_LORA_BASE`, `WEAVER_LORA_BASE_BLAKE3`, `WEAVER_LORA_ADAPTER`, `WEAVER_LORA_ADAPTER_SHA256`, `WEAVER_LORA_SCALE`, `WEAVER_LORA_DEVICES`, `WEAVER_LORA_ENTRIES`, `WEAVER_LORA_REPORT` |
| `scale_proof.rs` | `cuda` and `gguf` | `WEAVER_LORA_BASE`, `WEAVER_LORA_BASE_BLAKE3`, `WEAVER_LORA_ADAPTER`, `WEAVER_LORA_ADAPTER_SHA256`, `WEAVER_LORA_SCALE`, `WEAVER_LORA_DEVICES`, `WEAVER_LORA_ENTRIES`, `WEAVER_LORA_REPORT`, `WEAVER_SCALE_PROMPT_IDS`, `WEAVER_SCALE_DELTA_IDS` |

**A device machine names its artifacts: these variables have no default.** Where one is
unset its tests skip with a line that names it, which the harness counts as a pass, so a
device run that means to watch these sets every row. **The line shows only with
`--nocapture`** (`cargo test ... -- --nocapture`), because cargo hides the output of a
test that passes, so a run on a card machine uses it. A path of one machine's store is
not written in the source.

| variable | the tests that skip without it | the artifact |
|---|---|---|
| `WEAVER_ARTIFACT_QWEN25_SAFETENSORS` | six of `native_loaded.rs` (`the_header_reads_the_sidecars` needs no card), and `the_pair_reports_its_pace` under `WEAVER_MEASURE_PACE`; `loaded.rs`, `native_cancelled_refeed_retains_zero_prefix_and_answers_before_at_rest`; the unit suite's `the_halves_recompose_the_whole` and the native half of `real_residencies_measure_cut_and_generate_without_observable_mutation` | the Qwen2.5-0.5B-Instruct safetensors directory |
| `WEAVER_TEST_GGUF` | `native_loaded.rs`, `an_elected_readout_is_admitted_by_a_gguf_family_that_declares_a_tap` | a Qwen2.5-0.5B-Instruct GGUF, or another tapped ChatML family's with `WEAVER_ARTIFACT_COLUMN_LAYERS` |
| `WEAVER_ARTIFACT_QWEN25_32B` | `native_loaded.rs`, `a_large_sharded_safetensors_serves_across_the_pair` | the Qwen2.5-32B-Instruct safetensors directory; the emission's content is judged only where the directory's name ends in `Qwen2.5-32B-Instruct` |
| `WEAVER_ARTIFACT_TWO_CARD` | `two_card.rs`, `a_pair_binding_admits_split_by_layer_and_serves` | `Qwen-AgentWorld-35B-A3B-Q8_0.gguf` |
| `WEAVER_ARTIFACT_SPLIT` | `two_card.rs`, `a_split_artifact_larger_than_any_card_admits_across_the_pair` | `Qwen3.6-35B-A3B-BF16-00001-of-00002.gguf`, its second shard beside it |
| `WEAVER_ARTIFACT_READOUT` | `readout_neutral.rs`, `an_elected_readout_changes_no_token_on_the_device` | `Qwen-AgentWorld-35B-A3B-Q8_0.gguf` |
| `WEAVER_VOCAB_LLAMA`, `WEAVER_VOCAB_QWEN35`, `WEAVER_VOCAB_QWEN35MOE` | the family's row of the two `markers.rs` probes, where `/opt/weaver/models` does not hold the default | a GGUF of the family, its vocabulary enough |

**Set them only for a run that holds the cards.** With the cards hidden, a named
artifact fails `real_residencies_measure_cut_and_generate_without_observable_mutation`,
an explicit request that cannot be met. The other tests skip on the lease.

**A device target holds the device mask of each binding it admits.** The SPU refuses
a binding whose ordinals its process mask does not name in binding order (device pair
amendment PAIR-1), and one process holds one mask. So each device target admits in a
process of its own binary under that binding's
`CUDA_DEVICE_ORDER=PCI_BUS_ID CUDA_VISIBLE_DEVICES=<ordinals>`, or sets the mask on the
SPU binary it spawns, as the coordinator loop's fork does. The targets run under the
lease line `CUDA_DEVICE_ORDER=PCI_BUS_ID CUDA_VISIBLE_DEVICES=0,1`, or with no mask. A
run with the cards hidden (`CUDA_VISIBLE_DEVICES=`) skips every device test, except
`observed_division.rs`, `lora_proof.rs`, `lora_heldout.rs`, `scale_proof.rs`,
`engine_settings_identity.rs` and `request_identity.rs`: each is an explicit
accelerator instrument run with `--ignored`, and each fails by name without its
artifacts or its devices.

**Two targets name a fixture they do not read, and the first form of this
table recorded the mention as a read.** `seam.rs` cites `WEAVER_TEST_GGUF` in a
header discussing the convention that a fixture-less machine verifies nothing,
and `selection.rs` cites it to say in as many words that it is **not** reused.
Both were transcribed from a text search that could not tell a citation from a
read.

**The per-target check caught both on its first run, where a crate-wide union
could not.** That name is read by `loaded.rs`, so the union was
satisfied while the mapping was false in two rows. This is why the assertion is
per target rather than over the crate.

**Three fixtures name a shape rather than an artifact**, added 2026-09-02 with the qwen3
act: `WEAVER_ARTIFACT_READOUT_LAYERS` and the column pair say what the artifact a run
points at owes per forward and per column. They exist because a demonstration is per
architecture, so a run against another architecture must carry that architecture's
counts, and the counts are named rather than derived on the rule those instruments
already followed - a count taken from the thing under test agrees with itself whatever
the tap did. Each defaults to the shape of the fixture its target documents, so a run on
that fixture needs none of them.

**The vocabulary set is per entry rather than fixed.** `markers.rs` asks each registry
entry for its own artifact under `WEAVER_VOCAB_<FAMILY>`, so the set grows with the
registry and a table listing thirteen names would be stale on the next family. The
manifest test therefore checks the shape rather than the roster.

**`granite_heldout.rs` reads the granite vocabulary under the probe's own name.** It
re-renders the R1 held-out prompts through the granite renderer and compares their
token ids with the deposit's, so it needs the same artifact `markers.rs` probes, and one
name for one artifact keeps the two from pointing at different files.

**`granite_codebench.rs` checks the renderer against a stock server's prompts**, the
coding baseline's, under the same vocabulary name. Its gated test reads no fixture: it
pins the first prompt from its own text. Its instrument, run with `--ignored`, reads
the prompts file under `WEAVER_CODEBENCH_PROMPTS`, fails by name without it, and compares token
counts only where `WEAVER_VOCAB_GRANITE` is given.

**The two LORA-7 targets share one arm runner**, `tests/lora/fixture.rs`, per
`weaver-spu-lora-loading-Spec-amendment` section 7. A residency admits once per process
and the LORA-3 observer installs once per process, so each arm (a base-only control or
an adapted run) is a child process of its target's own binary, marked by
`LORA_PROOF_ARM`, which carries no `WEAVER_` prefix because it is not a fixture.
Each arm's command carries its binding's PAIR-1 mask. The arms keep their own spawner
rather than `common::run_masked`, so a held-out arm's progress lines stream as it
decodes. `lora_proof.rs` is the gate: one pinned entry, the base-only control twice and
the adapted run twice, each pair replaying bitwise: identical token ids, bit-identical
entropy and surprisal at every position (LORA-6's numerical trace), and the same
termination. `lora_heldout.rs` is the long run: every entry, base-only and adapted.
Both write their report outside the repository (LORA-6), with the numerical trace
of every entry, so a later run of the held-out set can be compared bitwise. Each arm judges the observed
division of every session as it closes, the load's records with the session's own, with
`lora::observation::judge_division` (PAIR-5), and the parent asserts the same computed
and observed division across arms.

**`WEAVER_DECODE_GGUF` is the decode module's own and is not a test target's.** It
points the engine's unit suite at an artifact whose vocabulary those tests read, which
is why it is separate from `WEAVER_TEST_GGUF`: one variable serving both would answer
a load-path request by failing as an engine error rather than as the mismatch it is.

```graph
node: spu-fixture-surface-pinned
kind: assertion
tag: manifest

edge: asserts
from: weaver-spu
to: spu-fixture-surface-pinned
```

## 2. The two channel ends, and the process facts

**Both ends arrive at descriptors 3 and 4, inherited rather than re-decided.**
`weaver-coordinator-Spec` section 2.2 elects the numbering with its order and owes
it to this document, and this document takes it: **3 is the lifecycle channel
and 4 is the decode socket**, lifecycle first because it is the channel every
organ has and the one an organ with a single end already places there, so the
gate's placement is unchanged and this crate's first end sits where the gate's
does. The correction that gave that paragraph two numbers and an order rather
than one number landed with the decoder cut of 2026-08-02, so what stands here is
the order read from the receiving side and the
election carries no record in this document.

**Entry adopts both, then performs its two sets, before the first read.** The process
wraps descriptors 3 and 4 as owned handles, sets close-on-exec on both, and clears its
dumpable flag, per charter section 7. Both are sets and never checks, per the rule
`weaver-organ-channel` section 2 states: a step that finds a flag wrong and reports
leaves the descriptor inheritable and the process attachable, which is the condition the
set exists to prevent. The close-on-exec set matters here even though this crate forks
nothing, because `execve` clears the flag and the requirement is stated against the last
exec. **The wrap is not a formality.** Descriptors are owned types end to end in this
crate, so no raw number outlives the thing it names and no close happens twice. **The
close-on-exec set is review's by election and not by impossibility,** an `fcntl` reading
the flag as cheaply as the `prctl` that reads the one set beside it: the second walk of
section 10 buys the dumpable flag and this suite does not buy its neighbour, which is
the same split `weaver-gate-Spec` section 2 takes on the same pair. **Both ground where
their twins ground, in apex section 5.1**, an end that crosses an exec and a process
that can be attached to being two routes to the same descriptor, and the possession case
rests on there being none. The argument is `weaver-coordinator-Spec` section 2.2's and
`weaver-gate-Spec` section 2's and is pointed at rather than restated. The ownership pin
beside them grounds in nothing, being the representation this crate elected for a
descriptor and not a claim about who can reach one.

```graph
node: spu-descriptors-owned-types
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-spu
to: spu-descriptors-owned-types

node: spu-dumpable-flag-cleared
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-dumpable-flag-cleared

edge: grounds
from: spu-dumpable-flag-cleared
to: axiom-floor-is-vocabulary-behavior-is-socket

node: spu-channel-ends-close-on-exec
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-channel-ends-close-on-exec

edge: grounds
from: spu-channel-ends-close-on-exec
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**Entry verifies that it holds exactly two descriptors beyond the standard
streams, and refuses to serve if it holds more.** Charter section 7 makes a
build in which this crate holds a trace descriptor broken whether or not it
writes through one, and the coordinator loop's fork discipline is what keeps that true,
argued at `weaver-coordinator-Spec` sections 2.2 and 8 and relied on rather than
re-tested here, but a property this crate depends on and cannot see is a
property worth checking at the one moment it is cheap. The check is a count
rather than an identification, since this crate cannot know what a stray
descriptor refers to, and a count above two means the discipline upstream failed
and this process is not the one to continue past it.

```graph
node: spu-descriptor-count-check
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-descriptor-count-check
```

**Entry arms the parent-death signal to `SIGKILL`, then asks whether the coordinator
loop's end is closed**, and refuses `worker_gone` where it is. The classify arm does the
same. The kernel clears the signal that the worker armed (`weaver-coordinator-Spec`
section 2.2) at an exec that changes the SELinux domain. Without it an orphan in a long
decode would hold the device until it next read its channel.

**The lifecycle channel carries the organ envelope and the decode socket does
not.** Per charter section 13.2 the decode socket is not an organ channel, so
the envelope crosses only on the first end, and the token trio crosses the
second in whatever encoding the measurement of section 12 elects. Both ends
carry the receive obligation the `SOCK_SEQPACKET` election attaches: a buffer
sized to the envelope bound on the lifecycle channel, a read returning with
`MSG_TRUNC` set treated as a channel fault and never a message, and the same
bound asserted on this crate's own writes. Since the segment series of
2026-08-20, the decode socket's writes segment any frame past the envelope
per `weaver-types-Spec` section 4.4, its reads reassemble a series under
the total bound with a short or oversized series a channel fault, and a
send that cannot complete prints its fault and the frame's size before
service ends, per issue #236's two defects closed together. The election
and its bound are
`weaver-types-Spec` section 4.3's, declared there as two records rather than
one, the bound sitting beside the election rather than inside it, and this crate
carries the obligation without redeclaring either. **The two claims stated here
carry two instruments, and the reason they differ is the reason one was unbought.**
The envelope's confinement to the first end becomes watchable the day the decode
socket's encoding is settled, which section 12 holds open, so no capture test has
a settled shape to assert against yet, and it stays review's by non-purchase on
that ground. The truncation fault was reachable all along and three sibling Specs
buy the instrument for it, `weaver-coordinator-Spec` section 8, `weaver-admin-Spec`
section 10, and `weaver-gate-Spec` section 6 each naming the same watch. Section
10 names it here too, in the act that closed issue 37, which leaves no receiving
crate in the corpus carrying this obligation on prose alone. **The two also ground
in two different invariants, along the same line their instruments took.** The
envelope's confinement is apex section 5.4 read at this crate's two ends: the
lifecycle channel is the two-initiator channel with the coordinator loop that makes this
crate an organ, and the decode socket is a second end its own contract governs, so an
envelope crossing it would put the organ channel's carriage on a channel that is
not one and leave the organ line unreadable from a capture. The truncation fault
grounds in apex section 5.1 instead, the obligation existing at all only because a
boundary-preserving socket type was elected under that invariant and a short read is
what defeats it.

```graph
node: spu-envelope-on-lifecycle-only
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-envelope-on-lifecycle-only

edge: grounds
from: spu-envelope-on-lifecycle-only
to: axiom-organ-and-submodule

node: spu-truncation-is-a-fault
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-truncation-is-a-fault

edge: grounds
from: spu-truncation-is-a-fault
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**The service is serial per channel and the two channels are one loop.** One
lifecycle directive at a time, one decode exchange at a time, per both
contracts' ordering, and the decode socket's traffic is what the process
spends its time on. Nothing here is concurrent in this pass, and the shape
that would change it is the executor election deferred in section 1.1. **This
is review's by non-purchase,** two asks pressed onto one channel being as
reachable a test here as the one-answer-per-request test `weaver-admin-Spec`
section 10 buys, and section 10 of this document buying none. **These rules bind
one residency, not the agent**, on the operator's ruling of 2026-12-09, "Serial
rules are per residency." The serial discipline inside a residency stays exactly
as it is, and an agent that holds more than one residency holds each one under
it.

```graph
node: spu-service-serial-one-loop
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-service-serial-one-loop
```

## 3. Residency

The two exchanges of `weaver-coordinator-spu-contract`, in the charter's order.

**Six of this section's ten records are review's, and the ground is non-purchase rather
than reach.** Section 10's perturbation list was written before the device-assignment
ruling of 2026-08-03 reshaped this section and was revisited in the act that closed
issue 37, which bought what needs no hardware and no seam work: the cheap refusals
below, and, in section 5, the architecture lookup against an artifact header and the
width refusal against a declared set. What is left standing on prose divides in two, and
the division is worth stating because the two halves are unbought for different reasons.
The room condition and the peer reachability condition each read a driver, and they
reach it through a seam a suite could double and this Spec does not introduce, so buying
them is a larger act than the three this one takes. The release's free-before-answer
ordering stood in that group until the load act of 2026-08-07 put the driver itself in
reach, and its record carries the instrument that act bought. The remainder needs no
device at all and is simply unbought: the devices coming from the binding, the
headroom's placement, and the once-only admit. Stating that here once is what keeps
five review tags from reading as five findings that no instrument exists.

**Admit runs the charter's five steps, and the first three are free.** Resolve the
binding to an artifact, read what the artifact declares about itself without loading it,
judge the assigned devices and the readout election, take them in shard order and load
each shard, confirm. The header read is the salvaged mechanic the survey names: parsing
an artifact's header and metadata answers what architecture this is and what its
dimensions are without touching tensor data or the device, which converts the common
shape of a bad binding, an artifact present and wrong, into a refusal costing no device
work. **What section 10 buys is the ordering rather than the parsing,** per the
charter's rule that every step before the fourth is refusable at no cost: a fixture that
would fail the judgment as well as the resolution is what makes the refusal's identity
report which step ran first, and a test that asserted only that the header parses would
pass with the whole ordering inverted.

**A context longer than the model was trained for refuses the load**, on the operator's
approval of 2027-01-01 (#1127), before any device is asked. On the GGUF path the header
names the length, `<arch>.context_length`. Past it the engine refuses nothing and only
writes a warning to its log, and the model's answers past that length may be poor. **A
file that names a stretching of its positions loads**, since such a model may be run
longer: an `<arch>.rope.scaling.type` other than `none`, or, where no type is named, an
`<arch>.rope.scaling.factor` or the older `<arch>.rope.scale_linear` other than 0 and 1.
A file that names no length is not judged. The refusal says both numbers. The native
path judges its config's `max_position_embeddings` (section 3.1.5).

**The binding's `sha256` and `file-type` are carried, and not judged here**, on the
operator's ruling of 2026-12-09 that precision is declared with the model
(`weaver-types-Spec` section 2). They are confirmed against the artifact by admin's
`check-model` as root, at pairing or from a root shell (`weaver-admin-Spec` section 4),
on the operator's choice of the same day, and admission adds no check for them. The
record's identity stays the BLAKE3 weights hash, and the read back records the
artifact's `general.file_type` as before (section 3.1.1).

```graph
node: spu-header-read-touches-no-device
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-header-read-touches-no-device
```

**A refusal on the artifact names the path and the identity it was judged
under, and the account stays on this side of the seam**, per charter section
4.1 step 1 and section 7. What crosses is the floor's typed case,
`ArtifactUnresolvable` where nothing stands at the path as this process and
`ArtifactUnreadable` where something does and will not open, read, or parse,
and the closed set carries no detail field, so the account lands on standard
error as one typed line, the way the engine's account of a failed load
already does: the refusal's name, the path the step failed on, the step, and
the uid and gid this process runs under. The line rides the worker's pipe to
the journal per `weaver-coordinator-Spec` section 2.2, and is the one place an
operator reads the fault the charter's step names. **Absent and denied are
told apart at the resolve.** The classification reads the error the lookup
returned and confirms no presence: a lookup the kernel refuses says that
something on the path denied this identity, the artifact or a directory above
it, and not that the artifact is there, so it refuses unreadable rather than
unresolvable, the reading the pin already gives an open that fails for a
reason other than absence. The perturbation is dropping the path from the
line, under which the test that reads the line back fails, and the resolve's
own test skips as root rather than passing on nothing, a uid that no
directory denies being unable to see the difference it watches.

```graph
node: spu-artifact-refusal-names-path-and-identity
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-artifact-refusal-names-path-and-identity
```

**A declared adapter is admitted on the fixture's path**, per the adapter binding
amendment ADP-2. Admit builds the LoRA amendment's adapter request from the binding's
`adapter` table, member for member, and admits it on the one path LORA-1 has the
fixture share, so LORA-2 to LORA-5 hold unchanged: custody and ownership, the pre-load
judgment, the declared `sha256` against the pinned file (`ArtifactUnreadable` at
`adapter-hash`) and the declared `base-blake3` against the base's BLAKE3
(`DeviceCannotAdmit` at `adapter-base-identity`) before any load, the load order, the
scale attachment and the refusal mapping. The declared scale is the load's context's,
and the scale a generation names is its own context's (section 4.2, the adapter scale
amendment, SCL-3). A base-only binding admits with no request.
An adapter refusal's account is one typed line beside the artifact's: `adapter`, the
adapter's path as declared, the LORA-2 stage and its detail, and the uid and gid.
**The placement observer is installed at process start**, before any backend call,
whether or not the binding carries an adapter, so an adapted load does not refuse at
`adapter-observer`. It keeps records only inside a window that opens at the load and
closes once the first session's context is made, a failed load closing it too, and
forwards every engine line, kept or not, to standard error, as the engine's default
logger writes it, but one family. **The debug lines of `llama_graph_n_input_tensors` do
not reach standard error**: since the llama.cpp v1.1.1 pin the engine logs one for each
input tensor and each node that uses it, at every graph reserve, several reserves to
each context made, and they bury the SPU's other lines. The capture keeps them as it
keeps any line, so a window's records still hold them.
**The window reopens for each later context's making** (the adapter
scale amendment, SCL-3), and closes once that context is made or its making fails.
Its records are written into that context's `model.context` event (section 6),
recorded and never compared: a new context's placement is not judged, as the serving
SPU judges no cache placement today. A read borrows the kept records. The fixture's
install is the same
function, keeping every record for its isolated process.

**The devices are the binding's and this crate selects none.** The assignment
arrives inside the model binding, per `weaver-types-Spec` section 2, ordered,
with the order the shard order. There is no device survey, no ranking, and no
fallback in this crate: the archived tree's `auto_select_gpu` does not cross,
per charter section 3 and the salvage survey's seventh yielding. What this
crate does with the set is judge it, in the order section 3's steps state. The
binding's own shape, the artifact with an ordered device set and an empty set a
parse error, is `weaver-types-Spec` section 2's and carries no record here.

```graph
node: spu-devices-from-the-binding
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-devices-from-the-binding
```

**An adapted load charges two contexts**, on the operator's approval of 2026-12-15
(the adapter scale amendment, SCL-3 and SCL-8), since the session may hold a second
context at a second scale, and a load that cannot hold both refuses at load. The need
charges a second KV cache term, computed as the first (the device pair amendment,
PAIR-4), and adds the residency's headroom a second time as the stand-in for the second
context's compute and output buffers. No compute-buffer estimate is made. The
stand-in is to be checked against measured numbers in a later act (section 12). A
base-only load charges one context, as before.

**A set larger than one is judged on three things rather than one.** Each assigned
device must have room for its shard plus the residency's headroom, which is the one
inequality read per device, the second context's terms included on an adapted load. The
devices must be able to reach each other, checked by
asking the driver whether peer access holds between each pair in the set, because a
sharded forward exchanges activations across them and a set without peer access is a set
that cannot serve, discovered at admit rather than at the first turn. And the registry
entry the artifact resolves to must declare that the backend can shard across that many,
per section 5. **Today that number is two where it is greater than one,** because the
salvaged tensor-parallel path is a two-device implementation, `forward_tp2` with an
all-reduce kernel written for a pair, per the survey. A wider set refuses against the
declaration rather than against a hidden limit, so the day an N-way path lands the
declaration changes and nothing else does.

**The room refusal carries the device's capacity beside what was free.** The
driver answers both when asked, and reporting only the free figure discards the
one fact that separates two failures wanting opposite responses. A card with
seven gibibytes free against a thirty-five gibibyte need is a card too small
where its capacity is eight, and a card held by something else where its
capacity is forty-eight. The first is a binding an operator must change. The
second is a machine an operator must clear, and nothing is wrong with the
binding at all.

**Measured rather than supposed.** Under a deliberate occupant on 2026-08-23
the refusal read `NoRoom { ordinal: 0, free: 7362707456, needed: 34911404576 }`
eight times out of eight, identically, and that text is indistinguishable from
a sizing defect in the binding. The failure is correct and the account of it is
not, which is the lie the fail-cheap rule exists to prevent one level up: a
refusal that names the wrong cause spends the operator's attention on the wrong
repair.

**No case is added and none is classified.** The refusal carries the third
figure and says nothing about which reading applies, because a reader with all
three can tell, and a `Contended` case would be a judgment this crate has no
ground to make. The device is not this crate's to arbitrate beyond the one
inequality, per charter section 4.1, and an occupant may be a second agent the
operator wants there.

```graph
node: spu-room-refusal-carries-capacity
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-room-refusal-carries-capacity
```

**The three are judged cheapest first, and the ordering is this document's to elect.**
Charter section 4.1 step 3 enumerates the three conditions and sequences none of them,
so the order is a representation question, and it takes the charter's own
before-the-fourth-step rule one level inward: the width condition is a comparison
between the binding's count and the resolved entry's declaration and reads nothing,
while the room and reach conditions each cost a driver query, so the width is judged
first and a set failing more than one condition is refused on the cheapest. That
ordering is what puts the width refusal inside a test on a machine with no device, which
is why it is elected here rather than left to a builder. **This record stays review's
and the ground is the seam rather than the purchase.** Two of its three conditions read
a driver, a suite could reach them through a double, and this Spec introduces no such
seam, so the judgment taken whole has no instrument here yet. The width condition alone
is watched, at the section 5 clause that declares the set, and dividing it out here
would mint a second record for a property that clause already carries with the same
test.

```graph
node: spu-admission-judges-room-reach-and-width
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-admission-judges-room-reach-and-width
```

**The device judgment reads the driver rather than this crate's own
accounting, and the charter's cell is settled that way.** Charter section 10
holds the question open with the archived tree's answer recorded as a
preference without a reason: that tree held its own allocation ledger as the
authority and marked the driver query as diagnostics only, which prefers the
number that cannot see the thing the check exists for. This crate holds no
fleet ledger to prefer, per charter section 3, and the case it exists to catch
is a device occupied by something this program did not put there, so the
authority is what the device reports free at the moment of admission. **The
cost is named rather than hidden:** one driver query on the admit path, which
happens twice per residency and never inside a turn.

```graph
node: spu-device-authority-is-the-driver
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-device-authority-is-the-driver
```

**The headroom term stays a construction parameter until a measurement
replaces it.** Charter section 9 stages the figure and names the entry
condition, a measurement on a real artifact against a real device, so the
admission inequality takes the headroom from the worker's composition root the
way `weaver-trace-Spec` section 6 takes its queue depth: a deployment fact
rather than an operator election, and a number a builder can supply before the
measurement exists.

```graph
node: spu-headroom-is-a-construction-parameter
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-headroom-is-a-construction-parameter
```

**The weights hash is computed at admit and travels with every measurement.**
The salvaged mechanic is BLAKE3 over a canonical manifest, a single file or a
walked directory. **A hash that cannot be computed refuses the admission**
`ArtifactUnreadable`, on the operator's ruling of 2026-10-01: an unreadable
member, a walk that cannot complete, and a pinned member the walk no longer meets
each refuse, because apex section 8 rests replay on the identity being right and an
agent serving under no identity, or under one that left out a member it could not
read, is the lie the rule forbids. The hash is the last free step, judged after the
device judgment and before any device is taken, so the refusal costs no device
work. A record written before 2026-10-01 may carry the empty string where a hash
could not be computed, and no admission since carries one.
**The third walk's test reaches the hash,** an alteration between two admits
showing a changed hash. **The manifest is stated so a second party computes the
same value**, as of 2026-09-06 per issue #465, because a catalog that keys on
another digest joins a record to nothing unless it can derive this one from the
files it registers. A reference naming a file hashes that file's bytes, and where
the file is one shard of a split every shard's bytes follow in split order, names
excluded, read through the descriptors the load pinned. **A reference naming a
directory hashes its canonical walk**, on the operator's ruling of 2026-10-01 on
#32: every regular file beneath it, walked in sorted name order, each contributing
its path relative to the directory and then its bytes, so a rename is a different
identity and a sidecar the index never names is inside it. A dot-entry and
everything under it is outside the walk, a downloader's `.cache/` the standing case,
since a digest that depended on which tool fetched the model and as whom would not
be a property of the weights, and the resolution never selects a container from
one. A symbolic link is followed and its target hashed under the link's name. The
container the load reads is hashed inside the walk through the descriptor the pin
holds, so a name replaced during the admit cannot move the identity off the bytes
the device holds, and a pinned name the walk no longer meets refuses. The value
renders as sixty-four lower-case hex characters. **This
is the record's identity of the artifact and it is at the grain of everything the
binding named**, which is coarser than one file and finer than the weights alone: two
directories holding the same shards beside a different sidecar are two record
identities, and the per-file digest map `weaver-analysis-Spec` section 3 keys a lens
on is determined by this value for a file or a directory and does not determine it.
**A split is the one case where the names are outside the hash**, so two split sets
of identical bytes under different stems are one record identity and two per-file
maps: this value fixes their digests and not their names. Whether the split's
manifest should carry the names, which would change the identity every later admit
of a split records, is the operator's to rule and is named at `weaver-web-Spec` section
10 (`git show 112bc65:docs/crates/weaver-web/weaver-web-Spec.md`, in the web's own
repository since 2026-09-26), where the consequence lands.

```graph
node: spu-weights-hash-at-admit
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-weights-hash-at-admit

node: spu-hash-failure-refuses
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-hash-failure-refuses
```

**Release frees the device before it answers, and the ordering is the
contract's.** Stop serving, free the weights and the working allocations and
the cache together because they are one residency, then confirm. A
confirmation is a fact about the device rather than a statement of intent, per
charter section 4.2, and the archived tree's inverse ordering is what its own
record names as producing an overcommit.

```graph
node: spu-release-frees-before-answering
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-release-frees-before-answering
```

**Nothing is idempotent and nothing retries.** This crate begins empty, admits
once, and dies, so a second admit has no prior residency to match, per charter
section 4.1, and the archived tree's idempotence rule loses its premise with
the daemon it was written for.

```graph
node: spu-no-idempotence-no-retry
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-no-idempotence-no-retry
```

### 3.1 What the engine resolved

**The record carries the engine's theta**, on the operator's ruling of 2026-11-11. Theta
is every engine setting whose change would invalidate the KV cache: a setting under which
the same weights, prompt and seed can produce different logits. A replay is judged
against the setting a generation ran under, so the record carries that setting and not a
default a reader must assume. The device settings are kept apart from theta. They say how
fast the engine calculated, not what it calculated, with one exception stated below. This
subsection names every member, its status and its source. Section 6 says where the two
blocks travel.

**Each member has one of four statuses.**

- **read back**: the crate asks the engine, or its own process, after the context is made
  and records the answer.
- **set**: the crate sets the value explicitly and records the value it set. A setting is
  set wherever the engine cannot be asked.
- **known**: the value is the crate's own construction, and the crate records it.
- **known by metadata and digest**: the model's raw metadata keys, recorded as the model
  carries them. The engine's build digest (`build`, below) pins the rule that resolves
  them. The crate chooses none of these values.

**The engine cannot be asked for most of its context.** llama.cpp has no public getter
for flash attention as resolved, the KV element types, the offload flags, or the resolved
RoPE and YaRN values. These values reach only the engine's log callback. The wrapper
(`llama-cpp-2`) keeps every raw handle crate-private: the context, the model, the
sampler and the parameter structs. So a getter the wrapper does not wrap cannot be
called from this crate. This crate changes no wrapper code. It reads back what the
wrapper exposes, and sets explicitly what it cannot read.

**An explicit set moves no draw.** Each value this crate sets is the value the engine
resolved before the set existed, measured on each device lane. The act that makes a
setting explicit changes no token and no f32 bit of any measurement. Its first test is
that identity: the same seed and prompt give the same tokens and the same per-token
entropy and surprisal f32 bits before and after, on the lane.

**An adapter's scale is set per context, read at the graph's build, and never reaches
the KV cache**, read at the pin and at the previous one, both C bodies included (the
adapter scale amendment, SCL-7). At the pin (the fork at `4389729`, llama.cpp v1.1.1
`1579b025`), the fork's `lora_adapter_set` takes the context as `&mut self`, passes one
adapter and one scale to `llama_set_adapters_lora` and replaces the whole set. The C
side (`llama-context.cpp` `set_adapters_lora`) returns early when the set and scales are
unchanged, drops an adapter whose scale compares equal to 0, which -0 does, sets
`sched_need_reserve`, and does not touch the KV cache. `llama_set_adapters_lora` returns
0 always. The previous pin (`bebe55d`, llama.cpp `e21cdc11`) read the same, with the
context taken by shared reference. v1.1.1's `llama.h` adds no per-sequence adapter call.
So a scale set again on a live context would decode the next tokens at the new scale
over keys and values computed at the old one, and no error would say so, which is why
each context is attached once (section 4.2). This needs no wrapper change at either pin.
The amendment landed at the previous pin, and its device tests compare runs inside one
run of the lane and pin no engine output, so v1.1.1's move of the seed's draw and the
greedy outputs changes none of their expectations. They first run at v1.1.1 on the lane
at the head that merged the two.

#### 3.1.1 The engine block (GGUF)

The `engine` block is one object. Its members are in this order.

| Member | Status | Value and source |
|---|---|---|
| `backend` | known | `"gguf"`, the backend the container derived (`decoder::backend::for_container`). |
| `mechanism` | known | The sampler mechanism's name (3.1.3). |
| `flush` | known | The resolved family's flush mechanism, `"truncate-to-position"` or `"reestablish-and-reprefill"` (`family::Declaration::flush`, section 4.4). |
| `build.ggml_version`, `build.ggml_commit` | read back | `ggml_version()` and `ggml_commit()`, free functions of the engine's library. |
| `build.libraries` | read back | One entry for each libllama and libggml file this process mapped, in path order: `path`, the path as mapped, and `sha256`, the hex digest of the file's bytes. The SPU reads the mapped paths from its own `/proc/self/maps`. It does not read admin's `library-path` key, which names a directory and not the files the loader chose. The digests are what carry the engine's build options: an option that changes the engine's bytes changes a digest. Two options are known today. The OpenSSL lookup is turned off (section 1.1, #538, merged at `61d99dcea6af3867d3437abecd09c609b5897db5` on 2026-11-11). The build's parallelism reaches the engine's configure line, an input not known to change a byte. A mapping the kernel marks ` (deleted)` refuses the load, since its path names other bytes than the ones mapped. So does a process that maps no engine library: the crate links the engine dynamically (the wrapper's `dynamic-link` feature). |
| `read_back.n_ctx` | read back | The context capacity as the engine padded it. |
| `read_back.n_batch`, `read_back.n_ubatch` | read back | The batch sizes the context holds. |
| `read_back.n_layer`, `read_back.block_count`, `read_back.n_ctx_train` | read back | The model's layer count, its block count and its training context length. `n_layer` is the engine's `llama_model_n_layer`, which at v1.1.1 leaves out the next-token-prediction layers (`<arch>.nextn_predict_layers`). `block_count` is the model's `<arch>.block_count` metadata, which counts every block the engine places. The two differ only on a model with next-token-prediction layers. |
| `read_back.rope_type` | read back | The RoPE type as the wrapper reports it: `"norm"`, `"neox"`, `"mrope"`, `"vision"` or `"imrope"`. `null` means none or a type the wrapper does not recognise (3.1.4). |
| `read_back.file_type` | read back | The model's `general.file_type` metadata value, the quantization. The weights hash (section 3) already covers the tensors' bytes. A model without the key refuses the load. |
| `set.n_ubatch` | set | 512, the engine's default before the set. |
| `set.type_k`, `set.type_v` | set | `"f16"`, the KV element types. |
| `set.flash_attn` | set | `"enabled"` or `"disabled"`. Never auto. AUTO resolves during graph reserve and reports its choice only in the log. So the crate sets the value AUTO resolved to on the lane, measured from that log line per placement. A context whose value is auto renders no blocks, and its session does not open. |
| `set.offload_kqv`, `set.op_offload`, `set.swa_full`, `set.kv_unified` | set | `true`, `true`, `true`, `false`: the engine's defaults at `1579b0254`, unchanged from `e21cdc11`. |
| `set.n_gpu_layers`, `set.split_mode`, `set.main_gpu`, `set.tensor_split` | set | The placement this crate already sets (`decoder::gguf::placement_params`): every layer offloaded, `"none"` on one device and `"layer"` across several, main device 0, and the division's split values. `n_gpu_layers` is the value the engine received, 2147483647: the wrapper narrows the crate's `u32::MAX` to `i32::MAX`. The split is the empty list on one device, from `decoder::gguf::handed_split`, the one function that hands the split to the loader. The engine offloads min(`n_gpu_layers`, `block_count` + 1) layers. It counts by blocks, not by `n_layer`, so next-token-prediction layers are placed and offloaded too. The record carries the set value and `block_count`, and a reader derives the count. The engine reports the actual count only in its log. |
| `metadata` | known by metadata and digest | One `{key, value}` pair for every key of the model's metadata that names RoPE or its scaling (`<arch>.rope.*`), and for `<arch>.context_length`, in key order. `value` is the string the engine's metadata reader returns. The crate passes no RoPE value and no key override, so these keys are the values in use. It is a list and not an object keyed by name: the model names the keys, so an object keyed by them could not be closed. |

The engine's `defrag_thold` is not recorded: this engine ignores it.

**The engine's `n_seq_max` is set and not recorded.** It is 1 in every session, set
explicitly (section 4.1, the adapter scale amendment SCL-5), so no two records can
differ by it. In a split cache the engine divides a context's cells among its
sequences, `n_ctx` divided by `n_seq_max` and padded to 256 (`llama-context.cpp` at
`1579b025`, as at `e21cdc11`). So a value above 1 changes each sequence's capacity as well as what a
forward pass may hold. The amendment that lifts SCL-5 adds it to `set` as `n_seq_max`.

**Each `set` value is read from the parameters the engine was handed**, the context's
(`theta::ContextSet::of`) and the model's, and not from the constants that built them.
So the record states what the engine received.

**Nothing is guessed.** A value the load cannot read refuses the load. A text value that
is not UTF-8 (the engine's build strings, `CUDA_DEVICE_ORDER`) is one: a lossy rendering
would state a value the process never had. A block the session open cannot render
faults the open as an engine fault. No measurement states a value the crate did not
read or set.

#### 3.1.2 The device block

The `device` block is one object. Its members are about how fast the engine calculated.

| Member | Status | Value and source |
|---|---|---|
| `n_threads`, `n_threads_batch` | set | 4 each, the engine's default before the set. |
| `use_mmap`, `use_mlock` | set | `true` and `false`, the engine's defaults. |
| `mmap_supported`, `mlock_supported` | read back | What the engine reports this platform supports. The engine can drop mmap without an error where it is not supported, so the set value alone does not say what happened. |
| `headroom` | known | Admin's headroom key, which reaches the SPU as an argument (section 3). |
| `cuda_device_order` | known | The process's `CUDA_DEVICE_ORDER`, or `null` where it is unset. |
| `devices` | read back | The engine's backend device list, in its order: `name`, `description` and `memory_total` of each. The SPU runs under its binding's mask (PAIR-1), so the list is the residency's cards and the host. The binding's ordinals are in the `load` event. |

The engine's `check_tensors` has no wrapper setter. It stays at the engine's default,
`false`, and is not recorded.

**On a run with no GPU, the thread count may bear on the logits.** The CPU backend
divides its work by the thread count, and this crate has not measured that a different
division gives the same bits. So on a CPU-only run, `n_threads` and `n_threads_batch`
are read as theta as well, and a reader does not take the split between the two blocks
as absolute (the operator's line of 2026-11-11).

**The two shapes, in their emitted order.** Every object is closed: a missing, unknown
or duplicate member is invalid. Counts are JSON numbers. A `tensor_split` on one device
is the empty list. `headroom` is in bytes.

```text
engine = {
    backend: "gguf",
    mechanism: String,
    flush: "truncate-to-position" | "reestablish-and-reprefill",
    build: {
        ggml_version: String,
        ggml_commit: String,
        libraries: [{path: String, sha256: String}]
    },
    read_back: {
        n_ctx: u64, n_batch: u64, n_ubatch: u64, n_layer: u64, block_count: u64,
        n_ctx_train: u64,
        rope_type: null | "norm" | "neox" | "mrope" | "vision" | "imrope",
        file_type: String
    },
    set: {
        n_ubatch: u64, type_k: String, type_v: String,
        flash_attn: "enabled" | "disabled",
        offload_kqv: bool, op_offload: bool, swa_full: bool, kv_unified: bool,
        n_gpu_layers: u32, split_mode: "none" | "layer", main_gpu: u32,
        tensor_split: [f32]
    },
    metadata: [{key: String, value: String}]
}
device = {
    n_threads: u32, n_threads_batch: u32,
    use_mmap: bool, use_mlock: bool, mmap_supported: bool, mlock_supported: bool,
    headroom: u64,
    cuda_device_order: null | String,
    devices: [{name: String, description: String, memory_total: u64}]
}
```

#### 3.1.3 The mechanism name

**The mechanism name changes whenever the sampler's arithmetic changes.** One name
covers the chain's order, each sampler's arithmetic, the seed's width and fold, the
seed's derivation (section 8.5) and the penalty window's rule. The act that changes any
of these names a new mechanism and adds its row to the table below in the same act. A
build renders its mechanism's name in the `engine` block, and no build renders one
before the act that adds that block.

| Name | Mechanism |
|---|---|
| `gguf-sampler-0` | Never rendered. Builds before #537's merge. The chain is penalties, top-k, top-p, temperature, dist. The u64 seed is folded to u32 (high half XOR low half), and derived as section 8.5 says. The window is seeded from the tail at the reseed, then takes two accepts per draw (the engine's and the crate's). |
| `gguf-sampler-1` | Never rendered. #537's merge, `2828fc9075ca13c7bc2344bbda8a375c4421c54c` (2026-11-11), up to the re-feed window act's merge: as `gguf-sampler-0`, with one accept per draw. The engine's own sample accepts the draw, so in a re-feed the window holds the draws. |
| `gguf-sampler-2` | The first name rendered. The re-feed window act's merge onward (the operator's ruling (b) of 2026-11-11): as `gguf-sampler-1`, except that the draw accepts nothing and the decode accepts each token it makes resident, once per position (section 8.5). A generation's window is `gguf-sampler-1`'s. In a re-feed the window holds the recorded tokens and not the draws. |
| `gguf-sampler-3` | The act that lands section 8.5's second rule onward (the operator's ruling of 2026-12-09, point 4): as `gguf-sampler-2`, except that a generation's seed is derived under the second rule, from the decode ask's tag and the generation's round. A re-feed of a record with no `seed_rule` derives under the first rule, as `gguf-sampler-2` drew it. |

**A record with no `engine` block carries no name.** Its mechanism is told by the SPU's
digest in the `load` event's `stack` (`weaver-trace-Spec` section 3), against the builds
before and after #537's merge and the re-feed window act's merge. A build between #537's
merge and the re-feed window act's merge is `gguf-sampler-1`, and a build from that
merge until the act that renders the block is `gguf-sampler-2`, each with no name in its
record.

#### 3.1.4 What this subsection does not fix

- **The wrapper's RoPE type has no IMROPE arm.** `LlamaModel::rope_type` maps
  `LLAMA_ROPE_TYPE_IMROPE`, and any later type, to `None`, the same answer it gives for
  none. So a `null` `rope_type` does not tell the two apart. The `metadata` keys and the
  `build` digest still pin the resolution. This act does not change the wrapper for it.
- **A library overwritten in place is not detected.** A file rewritten under the same
  path keeps its inode, and the kernel marks no ` (deleted)`, so `build.libraries`
  digests the new bytes and not the ones mapped. A replacement that unlinks the old
  file is refused (3.1.1).
- **The device block is measured at the residency, not at each draw.** A device's free
  memory and clocks move during a run, and the record carries neither.
- **Flash attention is set enabled on every placement.** AUTO resolved to enabled on
  every placement measured on 2026-11-11: the host, one card and two cards under layer
  split, across the qwen2, qwen3, gemma4 and granite families. AUTO disables it where
  some layer's attention op cannot sit on that layer's device. On such a placement the
  set value would move the draws, and the engine would run that op on another device.
  No placement this crate serves has shown it. The engine reports the resolution only
  in the log, and this act reads no log.
- **Two engine overrides bear on no registered family.** For the `grok` architecture
  the engine forces flash attention off. A graph that adds a bias to the attention
  scores (the `t5` architectures) skips flash attention. The registry admits neither,
  so neither override reaches a record.
- **The fused Gated Delta Net choice is neither set nor recorded.** The engine resolves
  it during the graph reserve, from whether each layer's fused op can sit on that
  layer's device, and reports it only in the log. No context parameter sets it. It
  bears on the `qwen35` and `qwen35moe` families, whose layers carry Gated Delta Net,
  and the mechanism that would carry it is the operator's ruling.

#### 3.1.5 The native engine

The native (candle) path renders the same two blocks in a later act. Its members differ,
because the crate owns more of the arithmetic. Until that act the native path renders
neither block. Its Open answer and its generations write `engine` and `device` as
`null`, as `adapter` states a base-only load, and never omit them.

| Item | Native |
|---|---|
| `backend` | `"native"` |
| build | The candle revision and its CUDA features, and the provenance of the crate's own kernels (`kernels/PROVENANCE.md`). |
| element type | BF16, a constant of the crate (`decoder/native.rs`). |
| attention | The crate's own code, with an F32 softmax on the pair path. |
| RoPE | `config.json`'s `rope_theta` and `max_position_embeddings`. A `context-capacity` past the second refuses at the load, before a device is opened, and so does a session's open. |
| KV | The crate's own cache, in the model's element type. |
| mechanism | `native-sampler-1`. The chain is penalty, temperature, top-k, top-p, dist, with top-p on the scaled probabilities. The seed is 64 bits. The window is read from the resident tokens at each draw. `native-sampler-2` from the act that lands section 8.5's second rule: as `native-sampler-1`, except that a generation's seed is derived under the second rule, and a re-feed of a record with no `seed_rule` under the first. |
| flush | The family constant, as on GGUF. |
| device | The device ordinals and the pair's division. |

## 4. The decode submodule

### 4.1 The backend seam

**One trait, two backends, peers rather than a legacy and a target.** The
archived tree's own ruling of 2026-06-11 made the GGUF and native paths
first-class peers and the survey carries the reasoning forward: GGUF owns
quantized artifacts on consumer devices, and the native path owns what a
tensor-parallel forward and a fine-tunable artifact need, since a GGUF cannot
be fine-tuned and a program that intends training as a continuation cannot let
that path decay. The seam is one trait over open, append-and-generate, cancel,
flush, and close, with the family library above it and the device beneath. The
peer status is review's by non-purchase: one trait with two implementations is a
compile property a bound would pin, and section 10 buys no such pin.

```graph
node: spu-backends-are-peers
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-backends-are-peers
```

**Which backend serves is a property of the artifact, decided at admit.** The
header read of section 3 already answers it, so nothing elects a backend
separately and no configuration field names one. The config's field list is
`weaver-types-Spec` section 2's and what this crate asserts is the derivation,
reachable by admitting two artifacts of different kinds under one configuration
and unbought here.

**Every forward pass carries the tokens of one request, on sequence 0 of one context**,
on the operator's word of 2026-12-15 that runs are single batch for now (the adapter
scale amendment, SCL-5). No batch holds two requests, two contexts or two scales.
`decode_at` builds a batch for one sequence, and this states it as a rule. The GGUF
device pair splits one context's layers across the pair (the device pair amendment,
PAIR-3) and runs the same `decode_at`, so the same rule holds. The native pair carries
no adapter and runs a batch of one, and a scale refuses there. A context's sequence
count, `n_seq_max`, is 1, the engine's default at both pins, and the engine sets it
explicitly so that a later default does not change it (section 3.1.1). Its tests are
guards (section 10): nothing at either pin batches today, so they hold the rule against
a later change. **The rule is the operator's for now, not a measured limit.** A later
amendment may lift it on the operator's ruling, when WeaverTrain's measurement at the
current pin and its repeat at llama.cpp v1.1.1, still owed, show run to run bitwise and
a batch repeating as a batch at the pin that will serve (SCL-5, which states the
figures). The adapter scale amendment's SCL-5 also proposes, not adopted, that a
batched generation replays as its batch on the same device class, build and precision.

```graph
node: spu-backend-from-artifact
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-backend-from-artifact
```

**An architecture the native path does not serve refuses as that, before any device is
opened.** That path serves one architecture this stage, the registry's qwen2 entry, and
the artifact it is handed declares its own. **The declared architecture is read before
the shapes are and before the device is**, both being free reads, so an artifact naming
another architecture refuses on the architecture it named whatever the card is doing.
**The refusal says this backend does not serve the architecture and never that the
binary does not carry it**: the registry carries qwen3 and the rest and the GGUF peer
serves them, so a reader told the architecture is unknown goes looking for a registry
row that is present. It names the peer that was asked beside the architecture, and
carries the spelling the file used rather than the fold of it, per section 5's rule that
a miss names the string the header carried. Parsing first answers an architecture
question with whichever field the other architecture happens to spell differently, which
is a true statement about a file and the wrong cause: a stock Qwen3 export declares
`sliding_window` as null where qwen2's struct requires a number, so the reader is sent
to a config line that is correct. **Opening the device first answers it with the card**,
which crosses as a device that could not admit and is the report issue #507 was filed
against. **The floor's word for it is the artifact and not the device**, the refusal
crossing as the unreadable artifact every unresolved selection crosses as, because an
architecture one peer does not serve is not a condition of the card. A config declaring
no architecture, or naming one in anything but a string, is judged by nothing here and
refuses on the field it lacks or the type it got wrong, since an architecture it never
named is not one it got wrong. **A served architecture whose shapes are wrong refuses as
a load and the refusal names where in the file it is**, which is the half of the account
the reader of a correct line was missing, so the shapes are read from the artifact's own
text rather than from a value parsed out of it. **The ordering against the device has no
watch here and the record does not claim one**: reddening it wants a card that is busy
or absent, which no test in this crate can arrange, so what the perturbation buys is the
refusal's identity and its precedence over the shapes.

```graph
node: spu-native-refuses-an-unserved-family-as-a-family
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-native-refuses-an-unserved-family-as-a-family
```

### 4.2 The session

**Append-only, `resident_len`, and nothing ever rewinds.** The session holds the
resident length and no prefix cache, and every generation decodes only the delta at
absolute positions from that length forward. The archived tree's proof is the reason and
the survey records it: a rewind fails silently on architectures that keep recurrent
layers, because the clear returns success while the recurrent state stays, and the
failure surfaces later as a position error far from its cause. **This crate calls no
scoped-clear on a resident range,** which is the discipline stated as an absence, and
the absence is what section 10 pins. **The behaviour and the surface are two records
with two instruments,** the resident length moving only by appends and the two recorded
reducers being section 10's perturbation test and the missing method being its
compile-fail pin, and neither claims the other's half: a pin says a rewind cannot be
written and says nothing about a turn that re-prefills through the append path instead.

```graph
node: spu-session-never-rewinds
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-session-never-rewinds

node: spu-no-scoped-clear-surface
kind: assertion
tag: compile-fail

edge: asserts
from: weaver-spu
to: spu-no-scoped-clear-surface
```

**The prefix is established at open and is permanent.** The open renders the identity
prefix through the renderer the resolved entry names, decodes it once, and records the
resident length it produced. Over a session that keeps serving, no operation reduces the
resident length below that figure - the flush bounds there as arithmetic and the elision
refuses a span that reaches into the prefix - and no operation short of those two
reduces it at all, the close over a backend fault clearing the account with the session,
per charter sections 13.3 and 13.13.

**One context per scale**, on the operator's approval of 2026-12-15 (the adapter scale
amendment, SCL-3). The rule it meets holds for every generation however the engine
schedules it: each is computed at the one scale it names, and attends only to its own
sequence's resident tokens, computed at that scale. So a KV cache holds tokens computed
at one scale, and no cache is extended, re-fed, read or measured at another. Today one
context per scale meets it together with one request per forward pass (section 4.1).
The pinned engine attaches an adapter
per context, and its set call does not touch the KV cache (section 3.1). So the GGUF
engine holds one context for each scale the session uses. Each context is made, attached
once at its scale before its first token, and never set again, so the LoRA amendment's
attachment rule and its "fixed until release" hold for each context (LORA-4). All the
session's contexts share the resident model and the resident adapter, whose weights load
once (LORA-3). Every rule of this section holds for each context: each has its own
resident tokens and resident length and its own identity prefix, under the session's
capacity.

- **The load's context.** Open makes the first context, at the declared scale, and
  decodes the identity prefix into it.
- **Another scale.** A generation at a scale with no context makes one, attaches the
  adapter at that scale, decodes the identity prefix alone into it, and then appends
  the generation's delta. The identity prefix is never decoded at another scale and
  copied in.
- **Scale 0 is the base model.** A context at scale 0 attaches no adapter, so a loaded
  adapter need not be used. Every record of that context and its generations carries
  the adapter's identity with `scale` `0`, which this rule reads as nothing attached.
  The engine also drops an adapter at scale 0 or -0 at both pins (section 3.1), and the
  SPU does not rely on that: it makes no attach call at 0.
- **A generation at a scale with a context** appends at that context's resident end.
- **The bound** is two contexts per session, fixed in code: the load's and one more. A
  third distinct scale refuses `ScaleCacheBound`, and no context is dropped to make
  room. Two undeclared scales at once need a declaration whose scale is one of them.
- **Room.** An adapted load is admitted for both contexts (section 3).
- **Readouts per context.** Each context is made with the session's residual-readout
  and probability-field elections (sections 7 and 7.5).
- **Each context's opening is reported when it opens**, as the `context` intermediate
  sent before the generation's stream, whatever the generation that made it does next,
  and the coordinator loop records it as a `model.context` event (section 6).
- **One generation in flight per residency** stays: two contexts do not let two
  generations run at once.
- **Release** of the residency closes every context before the adapter and the model
  (LORA-5).
- **A save point holds none of this.** KV caches are not state, and a restore is a
  reload, so no context survives one.

**A context's making fails typed, and the session stands.** `new_context` failing is
`ScaleCacheFailed` at stage `create`. The attach call returns 0 at both pins, so
attaching cannot fail there, and the wrapper's error arm maps to `ScaleCacheFailed` at
stage `attach`, so a later pin that can fail is typed. The identity prefix's decode into
a new context failing is `ScaleCacheFailed` at stage `prefix`. On any of these the
half-made context is closed, and the other contexts, their resident tokens and the
session stay as they were. A failure on the load's context, at Open or later, and a
failure of a generation's own decode after its context stood, are decode-engine
failures, as before.

**The session's capacity carries a `Disposition` and is elected as the
generation ceiling is.** It is frozen with its value compiled in, or
operator-tunable and supplied in `decoder.tunable_values` under the name
`context-capacity`. The mechanism is section 8's and is not restated here beyond
naming what it governs.

**An earlier wording of this clause put the capacity on argv as a deployment
fact, and that was wrong.** The ground offered was that what a device holds at a
quantization is a deployment's knowledge rather than a declaration's, and it did
not account for `Disposition::OperatorTunable`, which already names the agent's
configuration as the route for a parameter a builder elects to leave movable.
The capacity is an agent's fact: it is this model's ceiling under this
quantization, two agents on one host differ in it, and a developer changing a
model wants it changed by reloading rather than by rebuilding. **The headroom
term keeps the deployment standing** and section 4.1 is unchanged, room to leave
spare on a device being a property of the host that two agents cannot
disagree about.

**The per-turn generation ceiling carries one too, and gains a clause here for
the first time.** It is the stop condition's backstop for a model that never
emits a stop token, so it is a safety bound rather than a preference, and it is
an agent's fact for the same reason the capacity is: what a turn should be
allowed to spend is a property of the agent that spends it. It is frozen with
its value compiled in, or operator-tunable under the name `max-tokens-per-turn`.
The constant has stood in the composition root since the decode act with no
document naming it, which is the absence this paragraph closes rather than a
decision it reverses.

**The ceiling is the session's room, and each generation carries its own bound
under it** (section 8, the operator's ruling of 2026-11-11). The ceiling stays an
admit-time session parameter. Open states it as `generation_limit` (SPU-OPEN), and
the coordinator loop plans room against it. A generation's `max_tokens` above it
refuses. The loop's default bound is the ceiling as Open states it.

```graph
node: spu-session-parameters-carry-dispositions
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-spu
to: spu-session-parameters-carry-dispositions
```

**Overflow refuses and sheds nothing.** A delta that would exceed the
session's capacity is refused with the overflow named and the session's own
account of itself, the operator's loop deciding what a full context means. This crate
evicts and compacts nothing, per the charter, because either would be this
crate deciding which part of the agent's context matters. Review's by
non-purchase, an overflowing delta being a fixture the family libraries can
produce with no device present. **It grounds in apex section 5.5.** What a full
context means is a question about the turn, which is the operator's loop's domain, and
an organ that evicted to make room would be reasoning about a domain that is
not its own, which that invariant names as what a hub carrying traffic alone
invites. The refusal carrying the session's own account is what lets the loop
decide with the fact rather than without it, so the claim is this crate handing
a decision back rather than withholding one.

```graph
node: spu-overflow-refuses-sheds-nothing
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-overflow-refuses-sheds-nothing

edge: grounds
from: spu-overflow-refuses-sheds-nothing
to: axiom-harness-integrates-by-the-loop
```

**The turn terminator is made resident before the answer returns, on every path.** The
archived tree's own hard-won correctness note: a generation that stops at the
end-of-generation marker without decoding it leaves the terminator absent, and the next
turn's framing is then malformed at a boundary nobody looks at. This crate decodes the
terminator after the generation loop, **on the clean path and the cancelled path
alike**, which is what makes the cancel of charter section 13.5 leave a well-framed
session. **The resident count the generation reports includes it, as `weaver-types-Spec`
section 4.4 has defined the member since 2026-08-19, and this is why.** Section 6's
closing count is taken after the terminator lands, so the count as a generation closed
exceeds the count as it opened by the turn's delta, the drawn tokens, and the
terminator, and the terminator is one token by the shape the resolved entry's renderer
declares, a single identifier the request's box names as `terminator`. A reader deriving
the position of a generation's first draw from the closing count therefore subtracts the
drawn tokens and one, and a reader adding the delta to the previous closing count is
exact from the second generation and wrong on the first by the identity prefix, which
the open made resident and no delta carries. Confirmed on 2026-09-05 against the
positions `model.field` reports across three records, nine generations, two precisions,
and two finish kinds, per issue #461, which found the floor's definition unread rather
than absent.

```graph
node: spu-closing-count-includes-the-terminator
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-closing-count-includes-the-terminator
```

```graph
node: spu-terminator-on-every-path
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-terminator-on-every-path
```

### 4.3 The turn, and the cancel

**Append and generate is one call with a token-boundary check.** The delta is rendered
by that renderer, decoded at the resident end of the context the generation's scale
names (section 4.2), and the generation loop samples until the
stop condition of the renderer the resolved entry names, the coordinator loop's cancel,
or the session's capacity. The cancel is checked between sampled tokens, per charter
section 13.5, which bounds the stop by one token's decode rather than by a kernel's
completion.

```graph
node: spu-cancel-bounded-by-one-token
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-cancel-bounded-by-one-token
```

**The cancel arrives on the same socket and is read without blocking the
loop.** The decode socket is the one carrier, so the loop polls it between
tokens rather than waiting on it, which is why the check is a boundary check
rather than a signal handler: nothing asynchronous is needed to make a
token-boundary stop, and nothing asynchronous is introduced. The bound this
buys is section 10's test and the carrier election beneath it is review's by
non-purchase, the two being separate claims about one loop. **The carrier election
grounds in apex section 5.1,** which is why a signal is not the alternative it looks
like: a cancel is the coordinator loop asking this process to stop, so it is a seam, and
that invariant admits no seam across a process line that is not a socket. Remove it and
a signal handler becomes a shape a builder could reach for on latency grounds alone.

```graph
node: spu-cancel-polled-not-signalled
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-cancel-polled-not-signalled

edge: grounds
from: spu-cancel-polled-not-signalled
to: axiom-floor-is-vocabulary-behavior-is-socket
```

**A cancelled generation answers with what it produced, marked stopped, after
the terminator lands.** The partial output, its measurement for the tokens
that were produced, and the stopped marking, in that one answer, so the
coordinator loop closes the turn with the reason and the record holds what the model
said before it was stopped.

### 4.4 The flush

**The outcome is the ask's kept length and the mechanism is per resolved entry**,
because two architectures of one lineage can flush differently, as qwen2 and qwen35 do
below. After a flush the session's first kept tokens are resident and everything beyond
them is gone, per charter section 13.9 as amended 2026-08-19: the ask names the cut,
bounded below by the identity prefix's recorded length and above by the resident count,
the bound applied as arithmetic and the confirmation's counts carrying what held. Where
the resolved entry's flush permits truncation to a position the outcome is reached by
truncating to the kept length. Where it cannot roll back, the outcome is reached by
re-establishing the session and decoding the kept slice again, which is expensive and
correct where the cheap path is silently wrong. **The session retains its resident token
sequence** for exactly this reach: the re-establishing mechanism needs the tokens it
re-decodes, the identity prefix alone stopped sufficing when the cut became the ask's,
and the retention is bounded by the capacity the load resolved. **A flush that cuts
nothing**, its kept length the resident count, does nothing under either mechanism.
**The registry entry the artifact resolves to declares which it is** and the decode path
reads that entry's declaration rather than inferring it from a version string, so two
architectures in one lineage can flush differently, as qwen2 and qwen35 do. Review's by
non-purchase, an entry declaring each way being two fixtures and one assertion about the
resident length after the flush.

**A flush cuts one context, named by its scale** (the adapter scale amendment, SCL-2
and SCL-3). `Flush` carries `scale`, `null` naming the declared scale's context, and a
flush at a scale with no context refuses `NoScaleContext` and cuts nothing. The
confirmation names the resolved scale. **A re-fill keeps its context's scale**: a flush
on an entry that cannot roll back clears the context and re-fills the kept tokens on
the same context (`flush` in `decoder/session.rs`, through `reestablish` and
`decode_at`), the attachment and its scale standing, and no context is made again. A
re-fill that fails on the load's context closes the session, as before. One that fails
on another context refuses `ScaleCacheFailed` at stage `refill`, naming the scale, and
closes that context: its history is gone, and the load's context and the session stand.
Where a later cache operation recreates a context, as the LoRA amendment allows
(LORA-4), the new context is attached at the scale the old one had, and the old one is
closed first, so the bound is never exceeded. A recreation is the same scale's context
carried on: it writes no `model.context`. No operation at either pin recreates a
context.

```graph
node: spu-flush-mechanism-from-declaration
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-flush-mechanism-from-declaration
```

### 4.5 The elision

**The outcome is the concatenation and the mechanism is one, narrower than the charter
permits.** After an elision the resident sequence is what preceded the span followed by
what followed it, every surviving position in the order it held, per charter section
13.13: the coordinator loop names a half-open span of resident positions, this crate
makes it absent, and the confirmation carries the resident counts either side, taken
around the call. The charter permits a rollback to the span's start where the resolved
entry's flush allows one - `resident[..from]` is a prefix of what stood, so an entry
whose flush truncates could truncate to the span's start and re-decode the tail alone, a
primitive the backend seam already supplies - and this Spec elects the one path anyway:
**the session re-establishes and decodes the kept sequence whole whatever the resolved
entry's flush mechanism declares.** One path, one instrument, and no per-entry
divergence to keep honest, which is the divergence the recurrent-architecture failure
the survey records punishes. The cost is therefore a full re-decode of every survivor,
and it is stated as the ceiling it is: the unelected rollback path would bound the
refill by what follows the span for the entries that can roll back, per section 12, and
until that election the figure a loop's elision policy prices against is a prefill of
what remains, so a loop consolidates its spans rather than eliding per turn. The
discipline of section 4.2 holds here unweakened - the interior outcome is reached
through the re-establish path and never through a scoped clear on the backend.

**The bounds refuse rather than clamp, which is the flush's rule reversed
and deliberately.** Four spans describe no removable region, per the decode
contract as amended 2026-08-22: overlapping the identity prefix, running
past the resident count, ending before it starts, and empty. Each answers
the typed refusal and the session stands as the ask found it, where the
flush's over-large `keep` bounds as arithmetic, because a `keep` past the
resident count has a smaller true version and an unremovable span has
none. **The empty span is the case worth asserting hardest**: eliding
nothing succeeds trivially and would confirm a state change that did not
happen. Watched under the guard narrowed to `to < from`, the empty span
then passing it and answering with equal counts, an elision authored over
nothing. A full drop of the bound fails earlier, on the inverted span, and
never reaches this case.

```graph
node: spu-elision-refuses-an-unremovable-span
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-elision-refuses-an-unremovable-span
```

**The removal is exact and resequences nothing.** What remains is the
sequence it was, shorter, membership and order asserted on the tokens
themselves, because the confirmation's counts cannot catch a lost survivor
or a reversed tail - a kept vector built from the tail alone answers the
same arithmetic. Watched under both removals.

```graph
node: spu-elision-removes-its-span-in-order
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-elision-removes-its-span-in-order
```

**A failure partway poisons the session, on the flush's rule and for its
reason.** A re-establish that succeeded before a re-prefill that failed is
an empty backend under a long resident account, the
position-error-far-from-cause failure the append-only discipline exists to
prevent, so the session closes rather than carrying the disagreement. **On a context
other than the load's, the failure closes that context alone** (the adapter scale
amendment, SCL-3): the elision refuses `ScaleCacheFailed` at stage `refill`, naming the
scale, as a flush's re-fill does (section 4.4). `Elide` carries `scale` as `Flush`
does, an elision at a scale with no context refuses `NoScaleContext`, and the re-fill
keeps the context's attachment and its scale. The
confirmation arrives only after the shortened state holds, per the decode
contract's ordering. **The span is state and never the record**: what the
span removes is the resident sequence, and no operation in this program
removes anything from a trace. The record keeps the elided material and
gains the `elision` event, which carries the bounds the loop named beside
the resident counts the seam returned, authored by the coordinator loop from its own
ask.

### 4.6 The re-feed drive

**Represented on the paths the generation already walks**, per charter section 13.14 and
the decode contract's sixth exchange, added 2026-08-31. The drive is the append's
machinery with the draw's destination changed and the renderer bypassed: the rendered
contribution tokenizes and appends verbatim, no renderer on the way per the ruling of
2026-08-12 and its markers read as stated below, the per-position loop runs the derived
seed of section 8.5 and the sampling values the re-feed carries (section 8) through the
sampler exactly as a generation runs them, and where a generation emits the drawn token
and streams its piece, the drive records the draw's identifier into the measurement's
output slots and appends the recorded token instead, streaming nothing. The penalty
window follows the appended
tokens, so it holds the recorded path and not the draws (section 8.5). The field and the
column intermediates cross where their elections stand, on the same sites the generation
crosses them. The completed answer wraps the generation shape under the floor's own
`ReFed` arm. The variant keeps a supplied path out of a sampled path's clothes. The
permission is judged where every admitted member is judged, and the one-arm registry is
the charter's, cited rather than restated. **The watches are the building act's**, per
the pattern section 7's unasked vector set: the drive is unbuilt, its instruments cannot
exist before it, and the act that builds it buys them in the same motion or their tags
stand as the lie 13.7 refuses. The building act bought them, four watches below, each
seen red under the perturbation it names before its tag landed.

**A matching cancel returns RefeedInterrupted after a coherent prefix.** The drive
polls cancellation at the same token boundaries as generation. It checks the turn
against the active ReFeed before accepting the cancel. A foreign-turn cancel answers
OutOfOrder and does not end that drive. Once a cancel is accepted, the drive stops
before the next recorded token, appends the family's terminator exactly once, and
sends RefeedInterrupted with the original turn, consumed equal to the number of
recorded path tokens appended, and the actual resident and capacity counts. consumed
excludes the input prefill and terminator. It may be zero and is strictly less than
path.len(). The cancel then answers AtRest. Field and column intermediates already sent
are retained, but no ReFed, emission parse or completed-path measurement is invented.

If the whole recorded path completed before the cancel was polled, the normal ReFed
stands and the cancel is handled at rest. There is no second terminal for the re-feed.
A refused re-feed starts no drive, so a cancel that crosses the refusal is likewise
handled at rest and answers AtRest. The refusal is the re-feed's terminal.
A prefill, token or terminator failure, a malformed seam or a failed intermediate send
remains a fault and cannot become RefeedInterrupted. Token-boundary polling makes no
wall-time promise about a stuck prefill or kernel. Once cancellation is accepted, the
coordinator loop's section 6.2 interval bounds its cancellation wait and uses ordinary
failed-organ cleanup when the SPU cannot settle. It is not a graceful-drain deadline.

The seam instruments cancel before the first path token and after an interior prefix,
require the exact resident prefix and terminator, retain earlier field/column frames,
and require the two terminal answers in order. Separate cases cover a completed answer
crossing Cancel, a foreign turn, a failed terminator and a failed intermediate send.
Removing any count, framing, correlation, order or failure check must fail its case.

**The recorded input identifiers say which spelled markers were plain text**, on the
operator's approval of 2026-12-24. The record holds a render's string and not the spans
section 5 tokenizes by, so the string alone does not say how a marker spelled in it was
read. The re-feed therefore carries the `input_tokens` the generation's
`model.measurement` recorded, beside the string.

**Where a token of the replay is not the record's, the answer spells the first pair**
(`difference`, `weaver-types-Spec` section 4.4): the recorded token's text and the
recomputed one's, each token decoded alone. The input is searched before the draws, by
the floor's `first_difference`, which the coordinator loop closes the replay by. A side
is absent where its list had ended, or where the token's bytes alone are not UTF-8, a
part of a character and no text. It is judged by nothing and changes nothing of the
re-feed.

**The SPU appends its own tokenizer's answer and never the carried list.** It takes
these steps:

1. It tokenizes the string whole. Where that equals the carried identifiers, it appends
   it. A record whose outside text spells no marker takes this step, and so does a
   record made by a build from before section 5's rule. A record from between that rule
   and its reach over a rebuilt call's text holds both readings, and step 2 finds them.
2. Otherwise it walks the string from marker to marker. At each one it tries the marker
   as the marker, then as plain text cut where section 5 cuts it, and keeps the reading
   whose tokens the list holds next.
3. It tokenizes the pieces those cuts leave. Where their tokens equal the carried
   identifiers in full, it appends them.
4. Where no reading is found, it appends the whole string's tokens. The coordinator
   loop's comparison of the input tokens then reports the divergence at the first
   position that differs. An empty list ends here, and so does a list the string cannot
   give.

So a certified input is one this tokenizer produced from the recorded string, and a
changed tokenizer still diverges. A carried identifier is compared and never looked up,
so one outside the vocabulary reaches no engine call. The list adds no refusal.

**A replay that passes does not show that the run followed section 5's rule.** It passes
where any reading of the string's markers gives the recorded identifiers, so a run whose
renderer wrote outside text as its own is certified as well: the model was fed those
tokens, and that is what a replay certifies. Section 5's own watches hold the rule.

**The walk's work is bounded.** It hands the tokenizer at most eight bytes for each byte
of the string and makes at most four calls for each carried identifier, over a floor of
65,536 bytes and 1,024 calls. One call for each distinct marker stands beside that.
Past either bound it stops, and step 4 answers. The GGUF engine's time in one call grows
with the square of the markers in it, so on this path a text is handed to it in
stretches of 1,024 markers, each opening at a marker that no other spelling overlaps,
which changes no token. The runs of white space that some vocabularies declare as
special tokens are not counted, and cost on this path what they cost the generation.

**One reading can be missed.** Where a vocabulary declares a marker that overlaps itself,
as `::` does in `:::`, a long run of it has more readings than the bound allows. Such a
record diverges though a reading exists. It is never certified wrongly.

**A known limit: some structure can still be forged from outside text.** A tag that the
vocabulary declares no token for is ordinary text wherever it stands, so no tokenizer can
tell one the framing wrote from one the content spells. These are granite's `<function=`
and `<parameter=`, the role names, and `<tool_response>` under the first Qwen2
vocabulary, which declares no such token. In a run and in its re-feed alike, the model
can read such a tag in a tool's result as structure. Section 5 states the rule this
limits.

**The session appends the recorded token whatever the draw said**, the
drawn identifiers landing in the answer's output slots and one measurement
taken per recorded position. Perturbation: append the draw instead of the
recorded token and the watch fails, the decode log carrying the draws
where the path belongs.

```graph
node: spu-refeed-appends-the-recorded-path
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-refeed-appends-the-recorded-path
```

**The permission is judged first across the seam**: an instruction without
the admitted permission meets the registry's one arm before the session
is touched. Perturbation: remove the permission check from the dispatch
arm and the drive runs against a serving instruction.

```graph
node: spu-refeed-permission-judged-first
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-refeed-permission-judged-first
```

**A generation that drew nothing re-feeds with an empty path**, on the planning seat's
answer of 2026-12-28. The input and the terminator are appended, which is what that
generation appended whatever ended it, and nothing is drawn, so no field and no column
crosses. A generation whose first draw was the end mark gave a column for that draw, and
its re-feed gives none, the stop token being in no recorded path. Watched by one test
over the three endings, each generation beside its re-feed at the session, and by the null
re-feed's own test on a device, which sends an empty path across the seam. Perturbation:
refuse an empty path in the session and the first fails, in the dispatch arm and the
second does.

**The null re-feed recomputes the recorded draws exactly**, across two
processes of the real engine against the real weights: the source process
generates and its answer is the record, the replay process re-feeds the
recorded rendered form along the recorded path, and the recomputed
identifiers equal the recorded ones integer for integer, the derived seed
of section 8.5 meeting the same turn key and the same key of the rule the
record names, its tag and round under the second rule or its ordinal under
the first. Perturbation: derive the seed at the wrong round, or the wrong
ordinal, in the dispatch arm and the recomputed path diverges.

```graph
node: spu-refeed-recomputes-the-recorded-draws
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-refeed-recomputes-the-recorded-draws
```

## 5. The family libraries

**One module per family, holding everything that family defines.** Per charter section
14, a family is a template lineage, the models that share one format family whatever
their vendor, held in one module with the orchestration quirks the shared kernels are
driven by, a decode lineage rendering that format through one or two renderers and a
classify lineage rendering nothing and serving its entries from the classify table.
Nothing family-specific lives outside its module, and the kernels beneath are shared,
which is the archived tree's share-kernels-own-orchestration rule promoted to structure.
Review's by non-purchase, the placement of a family's code being as readable to a
module-boundary test as to a reader and neither being bought here. The registry in
`family/mod.rs` is where entries are declared, `qwen2::renderer` serves six entries,
SmolLM2's `llama` among them, and where
one architecture string carries two formats the module holds both entries and the
artifact's own chat form selects between them, by the list below: phi holds two `phi3`
entries with disjoint templates and renderers. **The code keeps the older name for the
key:** `Declaration::family`, the header's `FamilyName` and the `UnknownFamily` refusal
name the architecture string, not the lineage.

**Four things own a lineage's facts, per charter section 14, and this table says which
owns each and where it is read.** A sentence in this document naming a fact's owner
agrees with the table or is a defect.

| Fact | Module, the lineage | Renderer, the format | Entry, the architecture | Artifact | Read at |
|---|---|---|---|---|---|
| placement, one module per lineage | x | | | | `family/<name>.rs`, declared in `family/mod.rs` |
| the shared orchestration quirks | x | | | | the lineage's module |
| the renderers a lineage holds, one or two for a decode lineage and none for a classify lineage | x | | | | `qwen2::renderer`, `phi::tag_renderer` and `phi::sep_renderer`, and none in `modernbert`, whose entries sit in `modernbert::CLASSIFY_FAMILIES` |
| rendering an identity prefix and a turn's delta | | x | | | `Family::render_identity`, `Family::render_delta` |
| the fold where the template names no system turn | | x | | | `Family::fold_for_template` |
| the fold where the template writes adjacent tool results as one turn | | x | | | `Family::fold_for_template`, in `granite` and `nemotron`, per sections 5.1 and 5.2 |
| the marker vocabulary | | x | | | the module's markers, `qwen2::RENDERED_MARKERS` |
| the parse of an emission | | x | | | `Family::parse` |
| the stop conditions and the turn terminator | | x | | | `Family::stop_conditions` |
| the architecture string, and the tensor layout it names | | | x | | `Declaration::family` |
| the configuration shape | | | x | | the native path's per-architecture `Config`, `decoder/native.rs` |
| the template identity | | | x | | `Declaration::template` |
| the generation opener | | | x | | `Declaration::generation_opener` |
| which renderer | | | x | | `Declaration::renderer` |
| the chat forms it serves, by its row's name | | | x | | `Declaration::row`, `weaver_types::chat_forms::CHAT_FORMS`, `select` |
| the markers it is told from its siblings by, an instrument | | | x | | `Declaration::selecting_markers`, `tests/markers.rs` |
| the flush, and rollback derived from it | | | x | | `Declaration::flush`, `Declaration::permits_truncation` |
| the readout tap, and the column | | | x | | `Declaration::taps_readout`, `Declaration::taps_column` |
| the shard widths | | | x | | `Declaration::shard_widths`, `Declaration::shards_across` |
| the operation served, by the table the entry sits in | | | x | | `REGISTRY` for decode, `modernbert::CLASSIFY_FAMILIES` for classify |
| the tokenizer | | | | x | `tokenizer.json` beside the weights, or the GGUF vocabulary |
| the chat template, the selector | | | | x | the header's `tokenizer.chat_template`, or a safetensors export's two files, read by `select` |
| the weights | | | | x | the container |

**A seated `System` prefix folds where the resolved entry's template names no system
turn, within the render call it arrives in.** The canonical role of an identity prefix
is `System`, per `weaver-types-Spec` section 2, and the parse refuses any other. Two
renderers in the registry, gemma's and mistral's, serve published templates with no
system turn, and both refused the role at `render_identity`, which after that parse rule
left them no usable prefix at all: `user` refused above, `system` refused here. **The
role is the floor's vocabulary and the shape is the family's**, so those families render
the role rather than refusing it, folding **every** `System` message into the user turn
that follows it, within the `render_each` call the message arrives in. A `System`
message with no user turn after it in that call becomes a user turn of its own, a prefix
that rendered as nothing being a prefix the record cannot account for.

**The merge is within one render call and does not span the prefix and the
delta**, which are two: the prefix renders at the open and the delta at the
append. A seated identity therefore folds to one user turn and the first delta
folds to a second immediately after it, adjacent with no assistant between.
That adjacency is not something the fold can close - the prefix is tokenized
and resident before any delta exists, and seating it later would retire the
ruling of 2026-08-20 that the prefix is processed at load as the functionality
test. What the fold removes is the adjacency within each call, which on a
`role: user` declaration was three turns rather than two. The limit is stated
here and asserted by a test rather than left for a reader to discover.

**Every position and not only the first**, which is a decision rather than a
detail. A renderer that renders system content as user content has no position
at which the role stops being renderable, so refusing a mid-prefix `System`
while folding a leading one would be a distinction with nothing behind it. An
earlier form of this clause said "leading" while the code folded all of them,
which is the disagreement that settles here in the code's favour.

**That is the template authority followed and not a shape invented**, which is
the distinction `mistral3` already drew when it declined to mint a system
wrapper. Both lineages' published templates carry system content into the
first user turn, so folding is what those authorities name. A `[SYSTEM]`
block of this program's own devising would be the invention. A `System`
message with no user turn after it becomes a user turn of its own, a prefix
that rendered as nothing being a prefix the record cannot account for, and a
prefix carrying no `System` role renders exactly as before.

```graph
node: spu-system-folds-where-the-template-has-no-system-turn
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-system-folds-where-the-template-has-no-system-turn
```

```graph
node: spu-share-kernels-own-orchestration
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-share-kernels-own-orchestration
```

**The surface a renderer implements is small and named.** Render an identity prefix from
canonical messages, render a turn's delta, fold messages into the turns its template
writes, parse an emission into canonical content with its markers recognized,
declare the stop conditions, and hand over a declaration. **A renderer's facts are read
from the renderer the resolved entry names, and an entry's from the entry itself, never
from a module by its name.** The entry is the one admission resolved for the artifact,
by `select` against the architecture its header declares and the artifact's own chat
template, and that entry is retained for the session. `lookup`, which reads the
architecture alone, is no admission door and refuses one with several entries, and the
trait's `declaration()` answers for the entry its module is named after, so neither is
where a per-artifact fact is read. The entry's declaration carries the capabilities
admission judges against, per charter section 14, which are the readout tap and **the
device counts the backend can shard a model across**. That last is a set of widths
rather than a maximum, because a backend that serves one device and a pair is not
thereby serving three, and a maximum would imply it does. **The entry's declaration also
names its flush mechanism, per section 4.4, and whether the session's state permits
truncation is derived from that entry rather than declared beside it.** Truncation is
permitted exactly where the flush truncates, so a second declaration of it on the trait
was one fact in two places, and it left the trait on 2026-08-17. The surface's
membership is the `Family` trait's and takes no record. The declaration's shape does,
being this document's own and what section 3 judges against, and section 10 buys the
test: a declared set with a pair in it and a binding naming three devices is arithmetic
that runs with no device present. **The fixture the test uses declares a non-contiguous
set on purpose,** because the set reading and the maximum reading answer alike on every
contiguous declaration, so a fixture declaring one and two would leave the perturbation
that matters unwatchable while the test went on passing. **The declaration's field is a
set type and that half is pinned, per the operator's election of 2026-08-04:** a doctest
reads a declaration carrying a non-contiguous set literal, so a maximum can no longer be
declared, only read wrongly, and the perturbation keeps the judgment honest where the
type cannot reach. The two are two records for that reason, per the division rule of
Document Format section 3.

```graph
node: spu-shard-widths-are-a-set
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-shard-widths-are-a-set

node: spu-widths-set-pinned-by-doctest
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-spu
to: spu-widths-set-pinned-by-doctest
```

**A registry entry is an architecture and a template together, because the first does
not determine the second.** `general.architecture` describes the tensor layout, how the
weights are shaped and how they shard, and says nothing about how a turn is marked up: a
builder may train any layout against any chat format, and builders do. Measured on this
workshop 2026-08-17, three artifacts declaring `llama` render three different formats,
ChatML for SmolLM2, `[INST]` for Mistral Small, and Llama 3's own headers for a Llama
artifact, so a table keyed on architecture alone hands two of the three a template they
were never trained against.

**The header already carries the answer and this crate now reads it.** The
artifact declares `tokenizer.chat_template` beside its architecture, which is
the format its builder trained it on, so the fact was present and unread rather
than absent. Reading it keeps the key what the artifact's header declares,
which is what the clause below has always said, and widens what is read from
one field to two.

**The chat form decides, for every architecture** (the template identity amendment,
TID-2 to TID-4). The SHA-256 of the artifact's chat template, byte for byte as the file
carries it, is looked up under its architecture in one list,
`weaver_types::chat_forms::CHAT_FORMS`. Each line of the list is one form: the kind, the
registry row that writes it, the sum, how far it was tested and where it was read.

| The word | What it says | Served |
| --- | --- | --- |
| `OnACard` | the row writes the form's own characters, and a model of the form has answered on a card | yes |
| `Compared` | the row writes the form's own characters, and no model of the form has run | yes |
| `Differs` | the row writes other characters than the form | no |

A form that is not listed, or that is listed as differing, refuses `ChatFormUntested`,
naming the architecture and the sum. A kind that was served in the wrong form is refused
until its row is mended, on the operator's approval of 2026-12-30. A file with no form
refuses with `absent` in the sum's place, and one with two that differ with `conflict`.
An architecture no entry carries refuses first, before its form is read. An entry no
line names admits nothing, Llama 3's at present. The list stands on the floor because
admin's `check-model` reads it too (`weaver-admin-Spec` section 4) and admin links no
organ.

**A served form is held to a rendering of its own.** `tests/fixtures/chat_forms/` holds
each served form's text and what Jinja2 writes from it, set as Transformers sets it, for
a system prompt with a message and for a longer talk, and
`every_served_form_is_written_in_its_own_characters` holds the row to it. A new form is
one line and its text. **Two kinds of turn are not compared, and both are named
limits.** A tool call and its result: Qwen's rows write the call's two members in
another order than the form does. Granite's row and Nemotron's are compared with calls
too. And an earlier answer that holds a thought: the forms of Qwen 3, Granite and
Nemotron drop the thought when the user speaks again, while the live cache keeps what
the model drew and a rebuilt turn repeats the cache. All three open with an empty
thought, so a model of them seldom meets this.

**Qwen 3 runs with thinking off** (#1068, the operator's approval of 2027-01-01). The
opener is the registry row's, and where the chat form is one of Qwen 3's four,
`family::opener` opens the turn with the empty thought that the form writes for
`enable_thinking=false`. It goes by the form and not by the kind, since `qwen3moe`
carries Qwen3-Coder's form too, which has no thoughts and opens bare. **A named limit
stays:** these forms drop the empty thought from an earlier answer, as a rebuilt turn
does, while the live cache keeps it. Nothing was run on a card.

**The weights hash judges the chat form in the very bytes that it hashes**: a GGUF's
header, and the two files beside a safetensors export, must say what the header read
said, or the load refuses `ArtifactUnreadable`. **The header is then read a second
time**, and any other fact that changed refuses so too. So the record never names a form
the selection did not see. A binding that names a safetensors file, and not its
directory, reads no chat form from beside it, since its hash names that file alone. It
refuses `ChatFormUntested` with `absent`, and standard error says to declare the
directory.

**The pair of an architecture and a marker set is unique, and the build is what
says so.** Two entries sharing both would make the table's order the selector,
which is a silent substitution wearing a different coat: the same artifact would
resolve differently after a reordering that changed no declaration. The
uniqueness is a compile-time property of the table for the reason the widths set
is, so a duplicate stops the build rather than reaching an admit.

**And a sum names one row at most, which the build also says.** A sum stands once under
one architecture, every line names exactly one row, and no two rows of an architecture
share a name, so order decides nothing. One sum may stand under two architectures.

**The markers are an instrument and select nothing.** `tests/markers.rs` renders a
frozen probe conversation through `llama_chat_apply_template` and matches an entry's
markers against the output. That call evaluates no template: it matches the text
against a table of families by substring and emits its own rendering of the one it
settled on, so every `<|im_start|>` form reads alike to it and Gemma 4's reads as
nothing. That is why it left admission, where a sum is compared instead.

**Whole forms are compared, whitespace included.** Two forms that differ by one line
feed are two lines of the list, each held to its own rendering. That costs a line for
each text a publisher ships and refuses a form nobody has compared, which is the point:
a model given a shape it was not trained on answers badly, and nothing in the record
says why.

**The registry is compile-time and admission consults it.** A table of the architecture
entries this binary carries, keyed by what the artifact's header declares, with no
default and no fallback: an artifact whose architecture this binary does not carry is a
refused admit naming that architecture, which is the archived tree's own
no-silent-substitution ruling carried forward from its encoder registry. Section 10 buys
the test, an artifact header naming an architecture the binary does not carry being a
fixture and the refusal arriving before any device call, and what the test reads is the
architecture the refusal names rather than the load's outcome, so a refusal arriving on
some other ground does not satisfy it.

```graph
node: spu-family-is-architecture-and-template
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-family-is-architecture-and-template

node: spu-architecture-and-markers-are-unique
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-spu
to: spu-architecture-and-markers-are-unique
```

```graph
node: spu-registry-no-silent-substitution
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-registry-no-silent-substitution
```

**The key is compared folded, so the two containers' spellings of one architecture
select one entry.** GGUF writes `general.architecture` and a safetensors export writes
`config.json`'s `model_type`, and the two do not spell several architectures alike:
`qwen35moe` against `qwen3_5_moe`, `qwen3moe` against `qwen3_moe`, `gpt-oss` against
`gpt_oss`, per #212's finding of 2026-08-21. A table keyed on the verbatim string
carries an architecture for one container and refuses it at admission for the other
while reading as carried for both, which is a declared capability nothing implements. So
the comparison, and only the comparison, folds both spellings to one key: ASCII letters
fold to lower case, the separators `_`, `-`, and `.` are dropped, and every other byte
stands as written, the key the entry declares and the key the artifact carries both
passing through the same fold before they meet. The registry's spelling is unchanged,
each entry keeping the spelling it was declared with, and the refusal still names the
spelling the artifact's header declared. Two entries spelled differently may not fold to
one key, and the build says so beside the marker-set uniqueness above: entries sharing a
key are told apart by the forms the list names them for. **A spelling difference that is
a different architecture is not the fold's to bridge.** Safetensors `mistral` and the
registry's `mistral3` are two names for two things and stay two keys, and an
architecture the registry spells otherwise than a container does is a registry question,
answered by a row and never by widening the fold.

**Both directions of the template requirement bind here, per the charter, and both are
bought.** Inbound, the reference test shape is the archived tree's marker promotion:
every control marker a renderer emits tokenizes to exactly one token under the
artifact's tokenizer, because a marker that degrades to subword text is structure the
model reads as prose. Outbound, the parsers are the recorded bridge from the verbatim
emission to the canonical form, and a parse that recognizes no call where the emission
attempted one is its own reported fact rather than a clean turn, which is the archived
tree's distinction between a call that could not be rendered and a call whose name could
not be recovered. **The two directions are two records and each carries its own bullet
in section 10,** the two being separate behaviours of one module rather than the halves
of one claim: a marker that tokenizes cleanly says nothing about what the parser does
with an emission it cannot recover. The outbound bullet lands in the act that closed
issue 37, an emission attempting a call the parser cannot recover being a fixture rather
than a device. An earlier wording of this clause said both directions are tested here
while the suite bought only one, and the assertion pass demoted the outbound half to
review rather than naming a test, which is the position this act closes from the other
end.

```graph
node: spu-marker-promotion
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-marker-promotion

node: spu-parse-reports-unrecovered-call
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-parse-reports-unrecovered-call
```

**Text from outside the model is tokenized as plain text, never as a marker**, in every
family, on the operator's approval of 2026-12-24. Marker promotion above is a claim
about the text the renderer writes. The same spelling inside a tool result is content,
and a tool result that could write a marker could end its own turn and open another.

| Text in a rendered input | Whose it is | A marker spelled in it |
| --- | --- | --- |
| The template's framing, the role names and the generation opener | The renderer's | Is a marker |
| A tool result's content | Outside | Is plain text |
| A `User` turn's text: the gate's input, and what a loop puts in one | Outside | Is plain text |
| A `System` message's text in a delta: a loop's framing, and the state rows it carries | Outside | Is plain text |
| The granted tool schemas | Outside | Is plain text |
| A recovered call rebuilt in an `Assistant` turn: its argument values' text, its argument names and its name | The model's, written as characters | Is plain text |
| The rest of an `Assistant` turn: its text, its thought markers and its `UnrecoveredCall` fragment | The model's | Is a marker, as before |
| The seated identity prefix | The operator's | Is a marker, as before |

- **The renderer says which bytes are outside text, and the text does not change.** A
  render is one string and the spans of it that are outside text. `model.request`
  records the string. Nothing in it is escaped, dropped or added.
- **A rebuilt call's text is held to the same rule**, on the planning seat's answer of
  2026-12-24, and counts as outside text in this Spec. The parse recovered those
  characters from inside the call, so a rebuild keeps them characters: a value copied
  from a tool's output must not become a marker when its call is written back. The names
  are held to it as well as the values, because the parse takes any string there. The
  spans are the strings of the call's JSON at every depth, as escaped in the render. The
  wrapper around the call and the JSON's punctuation, numbers and literals are the
  renderer's. Granite's form is no JSON, and there a value's whole text is one span, per
  section 5.1. The message does not say whether the model drew a special token inside a
  string, so a rebuild writes that one as characters too.
- **The markers are the vocabulary's.** They are the text of every token the loaded
  artifact declares as a control, a user-defined or an unknown token, and on the Native
  container every added token. No list is held in code. A text of one character, or of
  white space alone, is not one: ordinary prose holds both.
- **A vocabulary that can make a marker by normalizing is refused at load.** The cut
  below finds a marker's declared spelling. The Native container's tokenizer may carry a
  normalizer, which runs after the cut and can turn another spelling, in other case or in
  wide characters, into the declared one. So that path refuses with `LoadFailed`, naming
  the marker, a `tokenizer.json` that has a normalizer and a marker its file calls
  `normalized`, or one its model also holds as a word. Qwen's has a normalizer and
  neither, and loads. The GGUF engine looks for its special tokens in the text as it
  stands, before it changes any of it, so that path has no such case.
- **A marker that an outside byte is part of is broken for the tokenizer.** The string
  is tokenized in two pieces that meet inside the spelling, so its tokens are ordinary
  ones that spell the same characters. The tokenizer's own switch for special tokens
  does not do this, because it still reads a user-defined token as one.
- **Where no outside text spells a marker, the string is tokenized whole, in one call.**
  An ordinary conversation's tokens are the ones it always had, the joins between the
  framing and the content included.
- **A text that cannot be broken faults.** A sentencepiece vocabulary puts a space
  before each text it is given, and a piece whose added space does not come away ends
  the exchange as a decode fault. No altered text reaches the model.
- **The system prompt keeps its markers** because it is the operator's own text and it
  is where a call's form is taught. The prefix is tokenized whole, whatever the role of
  a message in it, and the coordinator loop seats nothing there but the prompt the state
  member holds. The text of the model's own turn keeps them because the message does not
  say which of them the model drew as markers, and its thought markers are among them.

**Two limits stand.** A family's textual structure that its vocabulary does not declare
is ordinary text on both sides, so no tokenizer can tell the framing's from the
content's: granite's `<function=` and `<parameter=`, a role name, and `<tool_response>`
under a vocabulary that declares no such token. And an `Assistant` turn whose text, or
whose `UnrecoveredCall` fragment, quotes a marker in ordinary tokens reads as the marker
when it is rebuilt from its message. A recovered call's names and values do not.

**The unrecovered call crosses the decode seam as data, with its reason and the grammar
that judged it**, on the operator's ruling of 2026-10-13 on #31, which retires the
report on this binary's standard error alone: that report reached no record, so a
reader could not tell a parse defect from a model defect, and the coordinator loop could
not act on what it was never told. The parse answers three things. **Its content**, in
emission order, text as `Text`, every recovered call as a `ToolCall`, and every
unrecovered one as an `UnrecoveredCall` block holding the fragment, per
`weaver-traits-Spec` section 3, so an assistant turn whose only content was a malformed
call is a turn holding that call rather than a turn holding nothing. **Its report**, one
entry per unrecovered block and in the same order, the fragment beside the reason and
the grammar, which crosses as `Generation`'s `unrecovered` member, per
`weaver-types-Spec` section 4.4, and which the coordinator loop authors as the
`model.unrecovered_call` event. **And nothing on the operator channel**, the report
having one home, the record, under the decode contract's dataflow rule.

**The fragment is the span as written**: from the family's opening marker through the
closing marker that matches it, or to the end of the emission where that marker never
came or the family closes nothing, markers included, so the block and the report carry
the same bytes and rendering the block back is a copy. **The reason is the scan kernel's
closed set and the family's recovery is a `Result`.** The kernel owns no marker and no
grammar, as it owns neither now, and it produces one of two cases: `unclosed`, where it
met the opening marker and the closing marker that matches it never came, which it
judges before the family is asked, and `unparsed`, where the family's own recovery
refused the fragment, carrying the family's `detail`, its parser's error as it rendered
it. A family's recovery returns the recovered call or that detail, never a bare absence,
so an `unparsed` case always says what the grammar refused.
**A closing marker that is the stop that ended the generation is met at the end of the
emission**, on the Planner's rulings of 2026-10-13 under #31, as narrowed on #141's
review: a stop token is drawn as the stop and not retained, so its absence from the
emission is the closer having come only where that stop is the one that ended the
generation, named byte for byte, as in llama, whose closer is a stop, and gpt-oss, whose
calls close on one. A closer that is merely one of the family's stops, with the
generation ended by the length limit, a cancel or another stop, never came, and the call
is `unclosed`. The stop is one closing marker and closes one level, so a call that holds
another one still open at that stop is `unclosed`. A re-feed, holding no terminator of
the source's, infers no closer, and its parse may read `unclosed` what the source
recovered, until the directive carries the source's terminator (#144).
**The grammar is the family's name and the markers the kernel scanned with**, the
closing marker absent for a family whose calls run to the end of the emission, read from
the family's module and never from the artifact, since the module is what judged.

**Call markers are matched by depth, and no call that starts inside another call's span
runs**, in every family, on the operator's ruling of 2026-12-25. An opening marker
outside any call begins a call at depth one. Inside it, each opening marker adds one to
the depth and each closing marker takes one away. The call's span ends with the closing
marker that brings the depth to zero, and the scan goes on after it.

| The emission holds | What the parse answers |
|---|---|
| A call whose depth comes back to zero | The whole span between its own two markers, every inner marker included, goes once to the family's recovery: one call, or one `unparsed` entry |
| A call whose depth is above zero where the emission ends | One `unclosed` entry, from the call's opening marker to the end of the emission |
| A call after a span that ended, recovered or not | It is read on its own |
| A closing marker outside any call | Text |

**This reverses one part of the ruling of 2026-10-13 on #31, and the rest of that ruling
stands.** Under that part a second opening marker ended the open call, and the scan
resumed there, so a whole call after a broken one still recovered. A broken call now
takes the rest of the emission, and a whole call after it does not run. The cost was
measured on recorded emissions: 8 of the 1,399 calls recovered before are no longer
recovered, 7 of 1,306 in served emissions and 1 of 93 in scored ones. In 5 of those 7
the first call was whole but for a wrong closing marker, so the second one had run
without it.

**What each family opens and closes, and what comes of a call that holds another:**

| Family | Opens | Closes | A closed call that holds another |
|---|---|---|---|
| qwen2 | `<tool_call>` | `</tool_call>` | Recovers where the inner one is the text of a JSON string, which the argument then holds. Any other is no JSON and is `unparsed` |
| llama | `<\|python_tag\|>` | `<\|eom_id\|>` | As qwen2. The closing marker is a stop, so a live generation ends at the first one drawn, and a call that holds another is then `unclosed` |
| granite, nemotron | `<tool_call>` | `</tool_call>` | `unparsed` where the inner one has a parameter, and recovers where it has none, per section 5.1 |
| gemma4 | `<\|tool_call>` | `<tool_call\|>` | Recovers where the inner one stands inside a string and the brace that opens the arguments closes at their end, a brace inside a string not counted. The arguments are the text from that brace as written. `unparsed` otherwise |
| gpt-oss | `<\|call\|>` | `<\|end\|>` | Recovers where the text after the first message marker, which is the arguments, is one JSON value. `unparsed` otherwise. The closing marker is a stop, as llama's is. It also ends a message, and inside a call the scan counts it whatever it ended. The channel marker is no call marker |
| mistral3 | `[TOOL_CALLS]` | Nothing | There is no depth. The first opening marker takes the rest of the emission, and a later one is text inside that call |
| phi | Nothing | Nothing | It has no call form, and every emission is text |

**A recovery takes nothing of its own call from an inner one.** The name, and the marker
that begins the arguments, stand before the first inner opening marker, or the recovery
refuses the span. gemma4 and gpt-oss search for both and so check this. They also refuse
a span whose arguments are not whole around the inner call, as the table states, because
a call that lost its closing marker can share a span with the call after it. qwen2,
llama and granite read their whole span by its form and need no such check.

**The fragment has no bound of its own, and it is bounded by the emission.** One span
never overlaps another, so an emission's fragments together are never longer than the
emission, which the generation's token limit ends. The answer carries the emission once
and each fragment twice, in the content and in the report. One call left open at the
start of an emission always cost that much, so the longest answer is what it was, and
`DECODE_MESSAGE_BOUND` of `weaver-types-Spec` section 4.4 is what holds it. The scan
passes over the emission once for each marker, whatever the number of openings.

**A call outside any other call is read wherever it stands, and a call that is read
runs.** The scan reads markers and not the text around them. **So a marker alone in a
value counts, and an opening one costs its own call and every call after it**, in every
family: a whole call that searches a file for the marker's text stays open to the end of
the emission. That call did not recover before this ruling either, and the calls after
it did. Two texts that ask for nothing are still calls:

- a call quoted in the answer, in prose or in a code block, even where the answer says
  that it will not make it;
- a call shown inside another call's value after a closing marker that stands alone in
  that value, because that marker ends the outer span.

Each is recovered where the family's own recovery reads it, and the coordinator loop
then runs it where the enter grants its tool, per `weaver-coordinator-Spec` section 6.
**What bounds such a call is the tools the agent elects and each tool's own containment,
never the parse.** A rule that a call followed by text does not run is held for Granite
alone until a first live run shows what it writes after a call. The scan reads a marker
by its spelling, and keying it on the marker's token identifier is not built. Tests pin
these limits.

**The family renders an `UnrecoveredCall` block back as written**, the fragment's bytes
unchanged and no marker added or dropped, so a context the coordinator loop rebuilds
from the message kinds, at a re-entry after a flush or a recall, gives the model what it
emitted. A renderer that dropped the block would rebuild a turn the model never had, and
one that rendered it as text would hand the model a call disguised as prose. **A
re-feed's answer carries the parse as a generation's does**, its content and its report,
the diagnostic loop replaying a recorded path and regenerating nothing.

**Modules become member crates when a second operation type consumes them,
and not before,** per charter section 14. A directory move is what that
promotion costs, which is the reversibility test paying out.

### 5.1 Granite's tool bracket

**The grammar is the pinned template's own, read and not remembered.** Every form in
this subsection is read from one text: the `chat_template.jinja` sidecar of the Granite
4.2 30B tokenizer at Hugging Face revision `9e668ce1c538387ef24d3644e9b0606647762636`,
SHA-256 `f0ba43f79b3cabca5e5a7584c77aec92f49feae45cdf7779c87d9fc54cd90258`, which
`family/granite.rs` pins as `SOURCE_REVISION` and `TEMPLATE_SHA256`. The sidecar is the
source and the `chat_template` key of `tokenizer_config.json` is not, the two being
able to disagree, per the template identity amendment's TID-4. The template states the
call form twice, in the instruction it gives the model and in its own rendering of a
past call, and the two agree. `granite/goldens.json` holds the template's renderings,
made by `granite/regenerate.py` with the reference engine, and the tests read every
form below against them.

**No live emission stands behind the grammar yet.** A recorded Granite run of
2026-12-23 offered no tools, and its replies hold no call. The first live run that
offers tools is the measurement, and a call it emits that this grammar refuses arrives
as an `unparsed` entry, which is the record saying so.

**The call form.** White space is any run of white space characters, the empty run
included.

| Part | Form | Rule |
|---|---|---|
| The call | `<tool_call>` body `</tool_call>` | The kernel's scan of section 5, with these two markers |
| The body | `<function=` name `>`, then the parameters, then `</function>` | One function. White space alone stands before, between and after the parts |
| A parameter | `<parameter=` name `>` value `</parameter>` | The value ends at the first `</parameter>` and holds no `<parameter=` |
| A name | The text up to the first `>` | Not empty, and it holds no white space and no `<` |
| A value | Any text | One line ending after the tag and one before the closer are the form's and are dropped, each a line feed or a carriage return and a line feed. Every other byte is the value's |

**The recovered call is the name and one JSON object, every value a string.** The
call's name is the function's name as written. Its arguments are one JSON object
holding one member for each parameter, in the order the model wrote them, the member's
name the parameter's name and its value the parameter's value as a JSON string. A
function with no parameter recovers with the empty object. **No value is typed, and
that is a known limit.** The form writes every value as text and the parse sees no
schema, so a parse that read `5` as a number or `true` as a boolean would be guessing
at a type only the offered schema states. The shell reads its `command` as a string,
and a command spelled `true` must reach it as one. shell-con's two tools take strings
too. A tool that takes a number receives that number's text. llama.cpp at the pinned
revision types a tagged value by the offered tool's schema
(`common/chat-peg-parser.cpp`), which needs the schemas at the parse. This surface
does not carry them there, and typing by schema is a later act, entered when a tool
needs a value that is not a string (section 12).

**The parse judges the form and never the tool.** A name no tool carries recovers as a
call like any other. What answers it is the coordinator loop, which opens no exchange
for a tool the enter did not grant, per `weaver-coordinator-Spec` section 6.

**A malformed call is the unrecovered call of section 5, and nothing is added to it
here.** Each row below keeps the fragment as written in the turn's content, reports it
with its reason and this family's grammar, and dispatches nothing. No retry is made
here: what follows a malformed call is the loop's, per `weaver-coordinator-Spec` section
6.1.

| The emission holds | Reason | Judged by |
|---|---|---|
| `<tool_call>` and no `</tool_call>` that matches it, the generation having met its token limit or a cancel inside the call, or a second `<tool_call>` having taken the one that came | `unclosed`, the fragment running to the end of the emission | The kernel, before the family is asked |
| A body that does not open with `<function=`, a JSON body included | `unparsed` | The family's recovery, which names what it met |
| A function or parameter tag with no `>`, or a name the name rule refuses | `unparsed` | The family's recovery |
| A parameter with no `</parameter>`, or one holding `<parameter=` before it | `unparsed` | The family's recovery |
| A parameter name given twice | `unparsed` | The family's recovery |
| No `</function>`, or text between the parts or after `</function>`, a second function included | `unparsed` | The family's recovery |

**The cost is accepted and stated, as the kernel's is.** A value cannot hold
`</parameter>` or `<parameter=`. It can hold call markers that match each other. One
that stands alone breaks the call: a `<tool_call>` leaves it `unclosed`, and a
`</tool_call>` ends it early.

**A call shown inside another call never runs, and one quoted in the answer does where
its tool is elected**, as section 5 states for every family. This form escapes nothing
inside a value, so the parameter rules above decide what comes of the outer call:

| The emission holds | What is recovered |
|---|---|
| A whole call inside the value of a call that never closed | Nothing. One `unclosed` entry holds both, to the end of the emission |
| A `write_file` whose content shows a call with a parameter | Nothing. The value holds `<parameter=`, so one `unparsed` entry holds the whole span. The file is not written |
| A `write_file` whose content shows a call with no parameter | The `write_file`, its content the shown call as written |
| An answer that quotes a call, in prose or in a code block, and says it will not make it | The quoted call is a call, and the answer around it is text |

**A recovered call renders back in the same form, and a turn's blocks are joined with
nothing between them.** An assistant turn's body is the opener's empty thought, then
each block in order: text as written, an unrecovered call as written, and a recovered
call as `<tool_call>`, a line feed, `<function=` name `>`, a line feed, then for each
member `<parameter=` name `>`, a line feed, the value, a line feed, `</parameter>`, a
line feed, then `</function>`, a line feed and `</tool_call>`. No line feed is added
before a call or after it, because the parse keeps the text around a call as text: the
line feeds the template writes after the thought, between calls and before the turn's
close arrive in the emission and are carried by the message. So the turn the template
writes for a call is recovered into a message that renders back as the template's
bytes, which is the golden evidence. **A recovered call keeps its name and its values
and not its spacing, and that is a named limit**: the common call holds no fragment,
so a call the model wrote in other white space than the template's, which the recovery
accepts, is rebuilt in the template's, and the rebuilt turn differs from the emission
by that white space alone. **A value that ends in a carriage return is not stable across
a rebuild**: the rebuilt turn writes the form's line feed after it, and a reader of that
turn takes the pair as one line ending. A member whose value is a JSON string renders as
the string's text, and any other JSON value as its compact JSON text, an object's names
sorted. The template writes those values in other text: an object or an array with a
space after each comma and each colon and the names in their own order, and a number, a
boolean and a null as Python spells them. The parse produces none of them, so only a
call from another producer meets the difference.

**A rebuilt call's name, its parameter names and its values are plain text to the
tokenizer**, on the ruling of 2026-12-25, and count as outside text in section 5. The
message holds them as characters, so a rebuild writes them as characters: a value into
which the model copied a tool's `<|im_end|>` in ordinary tokens does not become that
marker when its call is written back. The whole text of a value is plain, the JSON text
of a value that is no string included. The call's markers, its function and parameter
tags and its line feeds are the renderer's. The rendered text is the same text, and what
the form refuses, below, it still refuses. A name holds no angle bracket, so the markers
it can spell are those written without one. **One limit follows**: the message does not
say whether the model drew a special token inside a value, so a rebuild writes that one
as characters too.

**A call the form cannot carry refuses `MalformedForFamily`**: a call in any role but
the assistant's, arguments that are not one JSON object, a name the name rule refuses, a
member given twice, a value holding `</parameter>` or `<parameter=`, and values whose
call markers leave the rendered call anything but one span of section 5. Each would
render a call the parse reads back as another call. Every call the parse recovers
renders. **A call marker in a value counts here though the tokenizer reads it as plain
text**: the parse reads a marker by its spelling, per section 5, and the record holds
the spelling alone. So a matched pair renders, as plain text, and one marker alone
refuses.

**A tool result renders as the template's user turn.** The turn is a `user` turn whose
body holds, for each result, `<tool_response>`, a line feed, the result's content, a
line feed, `</tool_response>` and a line feed. **Adjacent tool results are one turn**,
as the template writes them: the renderer's fold joins a run of tool-result messages
into one message before rendering, and the coordinator loop sends a round's results as
one delta. The join is within one render call and does not span two, as the system fold
above does not. A tool-result message holding no result, or any block that is not a
result, refuses `MalformedForFamily`. **A result's content is written as it stands and
tokenized as plain text**: the brackets around it are the renderer's and the content is
outside text, per section 5, so a turn marker or a `</tool_response>` that a tool's
output spells ends neither the turn nor the response.

**The offered schemas are not rendered where the template puts them, and the seated
prompt carries the template's instruction instead.** The template writes offered tools
into its system turn: a `# Tools` preamble, one line of JSON for each tool between
`<tools>` and `</tools>`, and the instruction that states the call form. Under
SPU-RENDER (the placement measurement amendment, section 1) the schemas an append
carries are rendered for every family as one trailing user message, and the system turn
is the identity prefix, resident before any delta. No family-side wrapping is built, and
SPU-RENDER stands. **The coordinator loop's appends carry no schema today**, its engine
sending canonical messages alone, so the seated prompt is the one place the model reads
which tools it has. An operator who seats a Granite agent that calls tools puts the
template's own words in the system prompt, after the prompt's own text and a blank line.
The words are those of the revision and digest this subsection opens with, and they are
ASCII, as the whole template is:

```text
# Tools

You have access to the following functions:

<tools>
{"name": "sh", "description": "...", "parameters": {...}}
</tools>

If you choose to call a function ONLY reply in the following format with NO suffix:

<tool_call>
<function=example_function_name>
<parameter=example_parameter_1>
value_1
</parameter>
<parameter=example_parameter_2>
This is the value for the second parameter
that can span
multiple lines
</parameter>
</function>
</tool_call>

<IMPORTANT>
Reminder:
- Function calls MUST follow the specified format: an inner <function=...></function> block must be nested within <tool_call></tool_call> XML tags
- Required parameters MUST be specified
- You may provide optional reasoning for your function call in natural language BEFORE the function call, but NOT after
- If there is no function call available, answer the question like normal with your current knowledge and do not tell the user about function calls
</IMPORTANT>
```

The line between `<tools>` and `</tools>` stands for one line of JSON for each offered
tool, the tool's name, description and parameters as its schema states them. Every other
line is the template's, byte for byte, and a test reads this block against the
template's rendering. **The seated prompt ends at `</IMPORTANT>`, with no line feed
after it.** The template writes `<|im_end|>` directly after that tag, and the renderer
writes the prompt as it stands and trims nothing. A text editor ends a file with a line
feed and `weaver-admin-operator-contract` section 8.12 accepts one, so nothing refuses
it: whoever writes the prompt leaves it off.
**Whether a Granite model calls in this grammar under a prompt-carried instruction is
not measured**, and neither is how it writes several lines of code in one value. The
first live run takes both.

**The bracket's tags are of two kinds in the Granite vocabulary**, read on 2026-12-24
from the metadata of the published Granite 4.2 30B GGUF. `<tool_call>`, `</tool_call>`,
`<tool_response>` and `</tool_response>` are one user-defined token each.
`<function=`, `</function>`, `<parameter=` and `</parameter>` are no token and read as
ordinary text, which is the limit section 5 names. The renderer writes all of them as
the template's text and none is in the rendered marker set section 10 tokenizes, so
the instrument below reads them apart.

| Behaviour | Test, in `family/granite/tests.rs` | Perturbation that fails it |
|---|---|---|
| A well-formed call recovers | `a_well_formed_call_recovers_as_its_name_and_string_arguments` | Keep the form's two line feeds in the value |
| Several calls recover in order | `several_calls_recover_in_emission_order` | Declare no closing marker |
| Text around a call stays text, and text holding no call is text alone | `text_around_a_call_stays_text`, `an_emission_with_no_call_is_text_alone` | Scan from `<function=` |
| No value is typed, and quotes, nested JSON and non-ASCII text arrive whole | `values_are_strings_whatever_they_hold` | Read a value as JSON where it parses, or write it unescaped |
| The members keep the model's order, recovered and rendered | `parameters_keep_the_models_order` | Render from a sorted map |
| A call cut by the token limit is `unclosed` | `a_call_cut_short_is_unclosed` | Declare no closing marker |
| A call inside an unclosed call does not run, with text after it and without, and one entry holds both | `a_call_inside_an_unclosed_call_does_not_run` | End the open call at the second opening marker |
| A call shown inside a value does not run. The call that holds it is `unparsed` where the shown one has a parameter, and is recovered and rendered back where it has none | `a_call_shown_inside_a_value_does_not_run` | End the open call at the second opening marker, end the span at the first closing marker, or refuse a value that holds a call marker |
| Named limit: a call quoted in the answer is recovered | `limit_a_call_quoted_in_the_answer_is_recovered` | Read a call after a code fence as text |
| Each malformed body is `unparsed` with its detail | `a_malformed_body_is_unparsed_with_its_detail` | Remove the row's refusal |
| A name no tool carries recovers | `an_unknown_tool_name_recovers_as_a_call` | Refuse a name outside a list |
| The template's own call turns recover, and render back as its bytes | `the_templates_call_turns_recover_and_render_back` | Add a line feed before a rendered call, or drop the one after `</tool_response>` |
| A live-shaped turn renders back as the cache held it | `a_recovered_call_renders_back_as_the_model_wrote_it` | Add a line feed before a rendered call |
| A tool result is the template's user turn, and adjacent results are one | `a_tool_result_renders_as_the_templates_user_turn`, `adjacent_tool_results_fold_into_one_turn` | Render an empty result message, or remove the fold |
| A value's line ending may carry a carriage return | `a_values_line_ending_may_carry_a_carriage_return` | Drop a bare line feed alone |
| Named limit: a call's own white space is not kept | `limit_a_calls_own_white_space_is_not_kept` | Refuse white space the template does not write |
| Named limit: a value that ends in a carriage return loses it in a rebuilt turn | `limit_a_value_that_ends_in_a_carriage_return_loses_it` | Drop a bare line feed alone |
| A call the form cannot carry refuses, and a value that is no string is compact JSON | `a_call_the_form_cannot_carry_refuses` | Remove the refusal |
| A seated prompt that ends at `</IMPORTANT>` is the template's system turn, and a line feed after it is kept | `a_seated_prompt_ends_where_the_templates_system_turn_does` | Trim a system message's text |
| The instruction above is the template's words, and a call made under it recovers | `the_seated_instruction_is_the_templates_own_words`, `a_call_made_under_the_seated_instruction_recovers` | Change a word of the block, or of the function tag |

A rebuilt call's plain text is read by three tests. Each fails when the name, a
parameter's name or a value is pushed as the renderer's own:

| Behaviour | Test |
|---|---|
| The spans are the name, each parameter's name and each value whole, and the text is unchanged | `a_rebuilt_calls_name_and_parameters_are_plain_text`, in `family/granite/tests.rs` |
| On a synthetic vocabulary of every family's markers, the call's tags are markers and nothing spelled inside is | `a_marker_spelled_in_a_rebuilt_granite_call_is_plain_text`, in `family/rendered/tests.rs` |
| The same on each real vocabulary a run can reach, read as token identifiers | `a_marker_spelled_in_a_rebuilt_granite_call_reaches_the_model_as_plain_text`, in `tests/markers.rs` |

Three more need the Granite vocabulary and no model. They are explicit instruments in
`tests/markers.rs`, run with `--ignored`, and each fails by name where
`WEAVER_VOCAB_GRANITE` names no file:

| Behaviour | Test, in `tests/markers.rs` | Perturbation that fails it |
|---|---|---|
| A tool result that spells every special token the vocabulary declares is plain text, one result and two in one turn | `a_marker_spelled_in_a_granite_tool_result_reaches_the_model_as_plain_text` | Push the result's content as the renderer's own, or tokenize the render whole |
| An ordinary conversation of a call, its results and the answer tokenizes as its whole render does | `an_ordinary_granite_tool_conversation_tokenizes_as_the_whole_render_does` | Cut at every span's bounds, or push the recovered call as outside text |
| The call and response markers are one token each, and the function and parameter tags are none | `granite_declares_its_bracket_markers_and_not_its_function_tags` | Move a tag from one list to the other |

### 5.2 Nemotron's form

**The `nemotron` module holds its own copy of all that it renders with**, per TID-1, and
its row serves three texts: NVIDIA's own for Nemotron 3 Nano 30B, Unsloth's mended one,
and that of a cascade in 8 bits. With thinking off, the three write what Granite's form
writes for every conversation that begins with a system message, calls and results
included. So section 5.1 states the call, the result, what refuses and what is plain
text for this family too, and `family/nemotron/tests.rs` holds the module to it. The two
modules share no code, and either may change alone.

**The model's turn opens with an empty thought**, `<think></think>`, and every earlier
answer carries it, as the form writes for `enable_thinking=false`. The form's default
opens `<think>` and a line feed. It then drops the thought from the talk when the user
speaks again, while the live cache keeps what the model drew, so from the second turn on
the model would stand on characters its form never writes. With thinking off the live
turn and the form agree at every turn.

**No member of the declaration says whether the model thinks aloud**, for this family or
any other: the opener is the registry row's. Neither can the system prompt ask for it,
since this form reads no word of it. A person who wants the thought has no way to it
today, and a setting for it is the operator's to rule.

**Known limits.** A talk with no system message gains an empty system turn in the form
and none here, and an agent always seats one. Offered tools go into the seated prompt,
as section 5.1 states, and this form's `# Tools` block spells each tool in tags of its
own where Granite's writes one line of JSON. No model of this form has run here.

## 6. Measurement production

**The signals are computed where the distribution is, before the sampler.**
Entropy over the logits at each step and the surprisal of the token that was
drawn, both in bits, computed inside the generation loop because the
distribution exists there and nowhere else. **The math is log-sum-exp stable
and the reason is arithmetic rather than taste:** a naive exponential overflows
`f32` above a logit around eighty-eight, which the archived tree records as
happening routinely on production vocabularies, so the stable form is the only
correct one at the scale this runs at. **The placement and the arithmetic are
two claims and two records,** neither the periphery of the other, and section 10
buys the first alone. The second is review's by non-purchase rather than by
reach: a logit vector carrying a value above that threshold is a literal, and
what it should produce is a finite number.

```graph
node: spu-signals-pre-sampler
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-signals-pre-sampler

node: spu-log-sum-exp-stable
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-log-sum-exp-stable
```

**The surprisal vector renders where its election stands and the
perplexity carries no election**, per charter section 13.12. Unelected and
with a distribution read, the measurement carries `perplexity` and no
`surprisals` member, and the absence is the same absence every unproduced
reading takes: no member rather than an empty vector, on the rule stated
just below. Elected, both
render, and a consumer that finds them disagreeing has found a defect
rather than two readings.

**`perplexity` carries no election and is absent on the one ground the
entropies are absent on**, which is that nothing was measured. A mean needs
terms, and a backend serving no distribution supplies none, so a generation
that measured nothing renders no perplexity and no entropies together. An
earlier form of this clause called it a plain number that always renders,
which was wrong about the same case the entropies already document and
would have obliged this crate to render a mean of nothing.

**The accumulator behind it holds no vector.** The mean is carried forward
per position and the terms are discarded as they are used, which is what
makes the unelected posture a smaller computation rather than a withheld
reading, per the charter's own line on where the election is honest.

**The reduction renders its own shape.** The residual reductions cross as one
number per layer per forward, in order, and the layer count and the forward
count render beside them. The layer count is what the tap folded per forward
and the forward count is how many times it did, so their product is the
array's length and a reader checks rather than assumes.

**The figures crossed alone until 2026-08-24, and the shape was arithmetic.**
A reader recovered the layer count by dividing the array's length by the token
count plus one, which no document stated and which held only while every
forward tapped every layer.

**That is why the counts are recorded rather than derivable.** Layer election
is named as an economy the readout may take, and under the old form the day it
landed the division would have returned a wrong layer count rather than an
error, while every reading taken before that day became retrospectively
ambiguous with nothing in any record marking which side of the change it fell
on. A record whose decomposition depends on a fact outside it is a record that
cannot be read alone, which is the property the trace exists to have. A future
election that taps a subset now says so in the record it produces rather than
in a document a reader must already have found.

```graph
node: spu-reduction-renders-its-shape
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-reduction-renders-its-shape
```

**Which readings turn on an election and which do not, and why absence is
still one rule.** The surprisals and the residual reductions are produced
where their elections stand. The entropies and the perplexity carry no
election and are produced wherever the distribution is there to read.
**That is not the same as always.** A backend serving no distribution
measures nothing and the generation still answers, per the signals' own
rule that an absent observability is a reported absence rather than a
fault, so an unelected reading is absent exactly when nothing was measured
and an elected one is absent when either its election did not stand or
nothing was measured. The absence rule below covers every reading on the
same terms, and what an election adds is a second reason a member may be
missing rather than a second kind of absence.

**A consumer cannot tell those two reasons apart from the measurement, and
does not have to.** The `load` event's elections say which readings were
asked for, per `weaver-trace-Spec` section 3, so an absent surprisal beside
a standing election is a reading that was not measured, and the same
absence beside a declined election is a reading that was not asked for.
The record carries the pair rather than the measurement carrying a reason.

**The vectors are positionally paired with the token identifiers and absent
when not produced,** per charter section 13.6 and `weaver-trace-PRD` section
3.2. This crate produces no empty vector to mean nothing was measured: it
renders no member for an unproduced reading, so the measurement blob it splices
carries the absence to the record directly. As of the model-events splice act
of 2026-08-11 the measurement is this crate's rendering the coordinator loop carries
opaque, so the omission is this crate's to produce rather than the trace's to
serialize: the earlier reading assigned it to `weaver-trace-Spec`'s
`skip_serializing_if`, and that election retired with the typed measurement
struct, this crate now owning both the production and the omission as one
obligation. **The
absence takes a type instead of a fixture, per the operator's election of
2026-08-04:** the vectors travel as an option of a non-empty vector, head and
tail, so an empty vector meaning nothing was measured is unrepresentable rather
than unproduced, and the earlier non-purchase ruling priced a fixture the shape
now retires. The pairing itself stays review's, positional correspondence being
a semantics no field type carries. The two are two records for that reason, per
the division rule of Document Format section 3, and the pin's doctest reads the
field's type at section 10's bullet.

```graph
node: spu-absent-not-empty-vector
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-absent-not-empty-vector

node: spu-absent-shape-pinned-by-doctest
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-spu
to: spu-absent-shape-pinned-by-doctest
```

**The token identifiers in and out are the turn's, and neither is the session's.** The
input identifiers are the turn's delta as the resolved entry's renderer rendered it, the
span the partition labels `turn-delta`, and the identity prefix the open made resident
per section 4 is outside them on every turn, the first included, so their count is not
the resident length at the generation's first draw and a reader that takes it for one is
wrong by the prefix. The output identifiers are the tokens the generation drew, paired
one for one with the two signal vectors, and the turn terminator the generation makes
resident after them per section 4 is outside them, so their count is not the
generation's contribution to the resident count either. The session's own figure is the
closing count below, and the two members are defined here because they travelled without
a definition from the seam act to 2026-09-05 and a contract read the input count as the
resident length, per issue #461.

**`output_token_bytes` says how many bytes of the recorded text each drawn token
wrote**, on the operator's approval of 2026-12-29, so that a reader of the trace can say
which letters an entropy belongs to and no text is written twice. One number stands for
each of `output_tokens`, in order, and **their sum is the length in bytes of the text
that `model.output` records**. They are bytes and not characters: a character split
across tokens counts its bytes at each. A token that writes nothing there counts 0. A
U+FFFD that the conversion put in counts its three bytes at the token that holds the
first byte it replaced. **Where the tokens rendered one by one are not the text, the
member is absent**, and nothing is guessed: on the Native container a tokenizer can
render half a character alone as a U+FFFD. It is absent too where no token was drawn. A
replay renders it and does not compare it. A replay counts on the recorded tokens, so
where one of its draws is another token, the member is absent.

**What travels with a generation.** The token identifiers in and out, the bytes each
drawn token wrote, the two signal vectors, the timings the charter's row names, the model identity and its weights hash
from section 3, the adapter identity beside them (`adapter`: `null` for a base-only
load, or `artifact`, `sha256` and `scale` of the resident adapter, the scale written as
the f32 itself and never through a generic JSON value, per the adapter binding amendment
ADP-3, which puts the same member in the Open measurement, where `scale` is the
declared scale, while a generation's `scale` is its own, the scale of the context it ran
in, per the adapter scale amendment SCL-4), the engine and device blocks
of section 3.1, the prompt-block partition, the residual reductions when elected, the
session's resident token count and its capacity as the generation closed - the
generation's own typed members beside the two spliced boxes, never measurement members,
per issue #221's arc and `weaver-types-Spec` section 4.4 - and beside the measurement
the model.request content whole, per the custody act of 2026-08-11: the turn's delta as
the resolved entry's renderer rendered it, per the ruling of 2026-08-12, the template
identity, and the sampling values the generation carried, rendered by this crate because
the template and the sampler are this crate's, and spliced into the record's request box
as the measurement splices into its own. **The request carries `adapter` too**, per the
adapter scale amendment SCL-4: `null` for a base-only load, or `artifact`, `sha256` and
`scale`, where `scale` is the scale that generation ran at, so a replay re-feeds at it.
**The template identity is the request's member
and not the measurement's**, per the ruling of 2026-08-17 on #129: it is an input-side
fact, what was asked rather than what was read off the answer, which is the sampling
values' own ground for sitting where they sit, and the earlier text listing it in both
boxes was one fact in two places with no authority named, the defect G5 files. The code
and `weaver-trace-PRD` section 3 already carried it this way, and this clause catches up
to them. The coordinator loop carries both opaque, neither assembled from members it
would parse the splice to read. **The generation's bound renders in the request's box
beside the sampling values**, per charter section 13.6's clause of this date. It is a
`stop` object carrying `max_tokens`, the bound the generation carried (section 8),
`stop_tokens`, the identifier set in force, and `terminator`, the turn ender of the
renderer the resolved entry names. The box is the request's rather than the
measurement's on the rule the template identity settles just above: a bound is an
input-side fact, what the generation was told, and the `finish` it explains is what was
read off the answer.

**Two names in the request's box are reserved for batching, `sequence` and `batch`**
(the adapter scale amendment SCL-4). Neither is rendered today, and no other member
takes either name. `sequence` will name the sequence a generation decoded on, and
`batch` the generations that shared its forward passes and how those passes were formed.
Their absence means what section 4.1 holds: sequence 0, alone in every forward pass.
The amendment that lifts that rule settles their shapes.

**Each context's opening travels as the `context` intermediate**, sent before the
stream of the generation that made it, per the adapter scale amendment SCL-3 and SCL-4:
the scale it was attached at, the f32 itself, `0` for the base model, the identity
prefix's token identifiers and the capture window's records for that context (section
3). The coordinator loop adds the adapter's identity, `artifact` and `sha256`, from the
Open answer. The coordinator loop writes it as the record's
`model.context` event before that answer's own events. The load's context is reported
by the Open answer it already validates, and its event carries the scale and the
adapter's identity alone. **Every answer names the scale it ran at**: each generation's
answer, and the flush, elision and delta-measurement answers, carry the resolved
number, or `null` for a base-only load. A refusal carries a scale only where its case
is the scale's own (`ScaleCacheBound`, `ScaleCacheFailed`, `NoScaleContext`), and the
record names a refused ask's scale from the ask. A scale is written `0`, never `-0`.

**The engine and device blocks travel in the measurement, and the Open answer carries
them too**, per section 3.1 on the operator's ruling of 2026-11-11. They are the
measurement's members `engine` and `device`, after `adapter`. This crate renders them, as
it renders `model` and `weights_hash`. The coordinator loop carries them opaque, and the
trace crate learns no member name. They are rendered once where a session opens, after
its context is made (`decoder::gguf::render_blocks`), and the session holds the bytes.
So every generation of a session carries the same two blocks byte for byte, and so does
its Open answer's measurement, per SPU-OPEN ([amendment][open-facts]). On the flow path
they land once in the boot placement. A backend that renders no blocks yet writes both
as `null` (3.1.5), and the coordinator loop checks each as an object or `null`
(HARNESS-OPEN). The legacy path checks the Opened answer and drops its evidence, so
there a generation's measurement is the only record of them. **The `load` event cannot
carry them**, because the coordinator loop authors `load` before it starts the SPU.
Admit stays free of payload, per `weaver-coordinator-spu-contract` section 2, and no
event kind is added.

**The blocks cost about 2 KB a generation, and the shape after the cutover is the
operator's choice.** The blocks the GGUF session rendered on 2026-11-12 measure 2016
bytes on one card (1661 for `engine` and 355 for `device`) and 2273 on a pair (1841 and
432), in compact JSON. 1043 bytes of each are the five library entries, whose length
follows the paths the box maps. Every generation repeats those bytes. After the
foundation cutover, the Open answer carries the blocks once per residency on every path.
A generation could then carry only a digest of the two blocks' canonical bytes, beside
the residency's whole blocks in the boot placement. This document renders the whole
blocks in both places. The digest shape is proposed and not built. The operator chooses
between the two after the cutover, and only the shape chosen is built.

**The values are the ones the generation ran under.** The `sampling` block and
`max_tokens` render what the generation carried, which section 8's checks admitted
unchanged, so the carrier and the record agree member for member. A re-feed carries
no bound, its length being its recorded path's, so its `max_tokens` renders the
session's ceiling. **The stop object is absent from no
generation**, because unlike an unproduced reading there is no state in
which a generation ran under no bound, so a missing `stop` is a defect
rather than an absence with a meaning.

**The emission is the replaced decode of the drawn tokens, and an invalid span
is marked rather than faulted**, per the operator's ruling of 2026-11-08 on
#493. The emission's text is the pieces of the output identifiers, concatenated
as bytes and converted once. Each maximal subpart that is not UTF-8 (the unit of
the Unicode standard's substitution practice, so `ff fe` is two) is replaced by
U+FFFD, the conversion `String::from_utf8_lossy` makes, which is also the text
the training side's reference decode (the transformers tokenizer) produces, so a
held-out comparison reads the same text on both sides. Where any replacement was
made, the generation carries `invalid_utf8`: one entry per replaced sequence, in
emission order, each naming `at`, the byte offset of its U+FFFD in the emission
text, and `bytes`, the replaced bytes in lowercase hexadecimal. The member is
absent where the bytes were UTF-8. Putting each entry's bytes back at its offset
restores the model's bytes exactly, so the text loses nothing the record does
not hold. The output identifiers stay the record of what was drawn. The member
is the generation's own typed member, beside resident and capacity, and the
coordinator loop carries it into `model.output` unread. **On the Native container the
tokenizer replaces before this crate sees bytes**, so there the emission is the
tokenizer's text and carries no mark: the model's bytes are not recoverable on
that container, and the mark would claim what was not measured. An unmarked
U+FFFD in a Native emission may therefore be the tokenizer's rather than the
model's, and the measurement's `model` names the artifact the container is read
from. The re-feed's completed path takes the same conversion and the same
member.

**The stream's pending buffer holds bytes, and it is told apart from an engine
fault.** Each drawn token's piece is appended and the longest decided prefix
crosses, per the decode contract's section 2: a complete character as itself, a
sequence no later byte can complete as U+FFFD, and a tail a later token may
still complete waits. A piece the engine cannot render is a decode fault and
ends the phase as one, the generation stopping at its next cancel poll rather
than decoding on to its bound. A tail still undecided when the generation closes
is in the emission, replaced and marked, and never crosses as a piece: the
emission is the authority and the stream is its rhythm. On the Native container
each piece is the tokenizer's rendering of one token, already replaced, so a
character split across tokens streams there as replaced halves while the
emission, decoded whole, holds it. Both conversions are assertions by host test,
a model reaching the serve path on no host.

The partition comes from the tokenizer's offsets, which is the salvaged
`tokenize_with_offsets` mechanic with its invariant intact: the last offset
equals the rendered text's length, so a partition covers the prompt exactly
and a consumer joining text to tokens has no gap to guess at. The row's
membership is the charter's and takes no record. The offsets invariant does,
and it is review's by non-purchase, an assertion over one rendered prompt
needing no device.

**The partition's spans are labelled, and this crate declares the labels, per
the operator's ruling of 2026-08-10.** The organ originates the service, so the
organ declares the vocabulary, and the trace's block takes what the organ
declares with the coordinator loop converting nothing and inventing nothing. The names
are functionally descriptive, saying what a span does in the render, and the
declared set is `turn-delta`, one span per appended turn in append order,
and `identity-prefix`, one span covering the complete Open identity render.
The latter applies at the [foundation cutover][open-cutover] through
[SPU-OPEN][open-facts], whose separate Open measurement has no output or
generation readings. Before that coupled cutover, Open retains its previous
contract and emits no measurement. **The binding property is consistency
rather than the set:** the same span kind
carries the same label in every measurement this seam ever emits, and a new
span kind arrives with the act that renders it, named in this list in the same
act, so a label appearing in a measurement and absent here is a defect in one
of them. The declaration rides the partition's existing record: what the
labels are is stated here, and that the partition they label covers exactly is
the assertion above.

[open-cutover]:
../state-management/state-management-foundation-Spec.md#1-applicability-and-the-serving-cutover
[open-facts]:
../state-management/weaver-spu-Spec-amendment.md

```graph
node: spu-prompt-partition-covers-exactly
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-prompt-partition-covers-exactly
```

**Nothing is retained after the answer.** Produced, reported, gone, per
charter section 3's no-state rule, which is what keeps a measurement from
becoming a second account this crate holds. This is the crate's face of the
program's statelessness and it is review's by non-purchase, which is the least
comfortable of this Spec's review tags: two identical generations answering
identically, with nothing of the first reachable from the second, is a
behaviour a suite can watch, and section 10 buys no watch for it.

```graph
node: spu-nothing-retained-after-the-answer
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-nothing-retained-after-the-answer
```

## 7. Residual readout

**The election arrives at admit and no tap runs without it.** The SPU
instruction carries the readout election beside the binding, per charter
section 13.7 and `weaver-types-Spec` section 2, and an admit whose election
the backend cannot honor refuses at admit rather than failing at the first
turn, which is the charter's fail-cheap-or-lie-expensive rule.

```graph
node: spu-readout-refused-at-admit
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-readout-refused-at-admit
```

**Two backends, two taps, one shape returned.** The native path uses the
candle fork's `forward_with_intermediates`, which returns the per-layer
tensors and is the readout's working ancestor per the survey. The GGUF path
uses the ggml scheduler's eval callback the llama-cpp fork exposes, pinned by
the archived tree and never driven, and standing it up is code this program
writes rather than salvage it inherits.

**The GGUF tap stands as of 2026-08-22, and these are its mechanics.** The
callback is installed on the context at creation, on every context the session makes:
each context is made with the session's readout election, its eval callback installed
as on the first and its own tap state, so a generation at any scale carries the
readouts its election names and its graph is computed as the first context's is (the
adapter scale amendment, SCL-3). **The member it sets is
upstream and the setter that reaches it is not**: `llama_context_params`
carries `cb_eval` and `cb_eval_user_data` in unmodified upstream llama.cpp,
and what the fork adds is the Rust setter `with_eval_callback` that writes
them. Nothing upstream of the fork exposes that setter, which is the whole
of what section 10's pin holds open. Every decoder-only body in the fork
ends its layer with the tensor named `l_out-<il>`, formatted by the
context's own graph callback and shaped `[n_embd, n_tokens]` at every layer
but the last, and that is the post-residual-add value the readout reduces.

**Three facts a reader would otherwise learn by breaking something.** The
callback fires per **ubatch** rather than per decode call, so a prefill
crosses it many times where a single-token decode crosses it once. The final
layer gathers its rows to the output positions before the residual add, so
what the callback sees there is `[n_embd, n_outputs]`: **the first dimension
is the others' and the second is not**, which is the reverse of what a
reader told only that the shape differs would look for. The gather keeps the
batch order of the positions it retains, so the final column carries the
last position in both shapes and one rule reads both. And the copy is that
column alone, `n_embd` values contiguous at `f32` - the figure the artifact's
own width sets, kibibytes a layer against the gigabytes per prefill that
copying whole tensors at a full batch would move.

**The refusal narrows to the flag.** `readout::judge` refused an elected GGUF load on
the container, because the tap did not exist. With the tap standing the container is no
longer a ground and the resolved entry's declaration is: an entry that does not declare
its native tap still refuses, at admit, per charter section 13.7's rule that a load
granting an election it cannot honor fails at its cheapest moment.

**The deployed artifact serves the election as of 2026-08-23, and the run that bought it
is named.** The registry's `qwen35moe` declared `taps_readout: false` while the claim
was unmeasured, because flipping that flag is a claim about the architecture rather than
a line in a table: that this tap reads that architecture's residual correctly and
changes no token doing it. Both halves were measured against
`Qwen-AgentWorld-35B-A3B-Q8_0` on one card, forty layers and two hundred fifty-six
experts of which eight fire per token. Sixty-four tokens drawn under one declaration are
identical with the election on and off, at each of two seeds, and the elected run folded
one figure per layer per forward. **Two seeds rather than one, because the comparison
has to be known to discriminate**: an equality that held for every input would pass
whatever the tap did, and the two sequences differing is what says it would not. The
flag stands on that measurement.

**The qwen3 entry declares both taps as of 2026-09-02, and the run that bought them is
named.** The registry's `qwen3` declared `taps_readout: false` while the claim was
unmeasured, which is the same posture `qwen35moe` held before its own act. Both halves
were measured against `Qwen3-8B-BF16` on one A6000: sixty-four tokens drawn under one
declaration are identical with the election on and off at each of two seeds, the elected
run folding 2,340 figures over sixty-five forwards at thirty-six layers, and the column
stream crossing one message per sampled position at thirty-six layers by four thousand
and ninety-six. **The instruments moved to take it**: the neutrality demonstration and
the column watch each named their artifact's layer count and width rather than deriving
them, on the rule the demonstration already carried, so a run against another
architecture buys that architecture and not this one. **The sibling keys are
untouched**: `qwen3moe` and `qwen35` declare their own architectures and each owes its
own measurement, which is what per-entry means.

**The bar is a run and the run is kept.** Charter section 13.7 has an
elected readout change no token, shown per tap rather than once for the
election, and section 10's non-purchase rule would leave this to a reading
if the reading could reach it. It cannot: the hazard is that installing the
callback turns one compute into a walk of windows and unapplies a fusion
candidate straddling a boundary, and no host run touches a fused kernel.
The measurement is therefore an instrument in the tree rather than a note
in this document, and it is watched failing under a one-seed perturbation,
which is what tags it: Document Format section 5 fixes an assertion's
instrument to five names and apex section 11's third device makes a
behavioral test perturbation-verified by obligation, whatever the section
that argues it calls the run.

```graph
node: spu-elected-readout-changes-no-token
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-elected-readout-changes-no-token
```

**The bar this tap must clear is why the mechanics above matter.** Installing
an eval callback changes how the scheduler computes the graph, not only what
is read from it: one compute over a split becomes a walk of windows with a
synchronize after each, and a fusion candidate straddling a window boundary
is not applied. A fused kernel and its unfused equivalent are not guaranteed
bit-identical in floating point, and `l_out-<il>` sits next to a normalise
that is a fusion candidate. **So no reading of the source settles whether
this tap is observational**, which is why charter section 13.7's
demonstration is a measurement against the real artifact on the real device
pair rather than an argument, and why the run recorded above is the thing
that answers it. The one-shape claim is review's by
non-purchase, the pin section 10 buys on this seam being the fork's callback
and not the shape either tap returns.

```graph
node: spu-two-taps-one-shape
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-two-taps-one-shape
```

**The reduction happens in place, at the tap, and under the serving binding
nothing else leaves the device.** Apex section 3 step 6 has the activations
reduced in place and the reduction returning by the same path as the
generation, so no per-layer tensor crosses the seam and the volume the seam
carries is the reduction's. **The clause is the serving binding's**, per the
operator's ruling of 2026-08-30 and charter section 13.7, and the two
paragraphs below carry what the diagnostic binding may ask instead. Review's
by non-purchase, a capture of the decode seam under an elected readout being
the watch and section 12's open encoding being what it waits on.

```graph
node: spu-reduction-in-place-at-the-tap
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-reduction-in-place-at-the-tap
```

**The diagnostic binding asks past the fold, and the column is already in hand.**
Charter section 13.7 as amended holds the three elections and this section represents
them. Representation follows the two fold paths this section already distinguishes. On
the GGUF path the fold's input is a host-side copy of one layer's final column, `n_embd`
values contiguous at `f32` - the figure the artifact's own width sets - taken per layer
per forward and dropped once its norm is folded: the diagnostic answer is that column
continuing instead of dropping, and no second capture exists. On the native path
`fold_norm` is the stronger in-place reading, one scalar crossing and no column held, so
whether an entry's tap holds a column to answer is a member of its declaration per
charter section 14, spelled `taps_column` beside `taps_readout` and held to the same
bar: an entry declares it only where the answer has been shown on the engine that would
serve it, so qwen2 declares it on the GGUF answer shown first and every other entry
declares `false` until its own act. **The answer covers every sampled position**: each
decode forward, and each append's prefill final position, a turn holding one append per
generation so a tool round adds its own. Nothing else of the prompt crosses, and the
bound's ground is the tap's one-column copy per 13.7, not the engine's gather, which at
every layer but the last sees every prompt position.

**The permission is admin's, the ask is the coordinator loop's, and this crate judges
the pair.** `column_permission` arrives at admit inside the instruction, set from the
binding's kind by admin per 13.7, so this crate still never learns the kind itself.
`column_ask` crosses once, at session open, per the same clause's cadence election. An
open carrying the ask refuses typed at the open on the three arms of 13.7's registry -
no permission, no readout election, no column in the resolved entry's declaration -
cited whole rather than restated in part, that clause holding the registry so no
document decides a share. **The no-column arm fires at the open rather than at admit on
purpose**: admission cannot know an ask will come, the ask being the open's member, and
a diagnostic replay that elects the readout for norms alone against an entry whose tap
holds no column is a working configuration - the native tap's own shape - that an
admit-time refusal would refuse. The open is the cheapest moment that knows the ask,
which is 13.7's rule pointed at the right fact. An asked column that does not arrive at
a sampled position is charter 13.10's fault, owned there since this act: the draw site
faults the session loudly where the armed take answers nothing - the native tap's own
shape meeting an ask its resolved entry's declaration let past - because the silent
absence is what the fault rule forbids. Perturbation: restore the silent skip at the
draw site and an armed generation completes with no column and no fault. Watched under
exactly that restoration.

```graph
node: spu-asked-column-arrives-or-faults
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-asked-column-arrives-or-faults
```
 The efficient framing of the column message joins section
12's open token-seam encoding election, the provisional form being
`weaver-types-Spec` section 4.4's bare JSON like every crossing.

```graph
node: spu-no-vector-unasked
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-no-vector-unasked
```

Bought by the building act of 2026-09-01, as this clause required: an open carrying no
ask under a permission-granting instruction generates against the real engine and no
`Column` message crosses the whole stream, watched red under the arming made
unconditional. Beside it the act buys the registry's watch - three arms in the clause's
own order, the third judged at the unit because no small artifact here carries an entry
with a tap and no column - and the crossing's own: where the ask stands, one column
message per sampled position, the layer count and the width the model's own, watched red
under the take removed.

```graph
node: spu-column-registry-three-arms
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-column-registry-three-arms
```

```graph
node: spu-column-crosses-where-asked
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-column-crosses-where-asked
```

**One forward per prompt when readout is elected, never a batch.** Batching
prompts changes what the attention sees, so residuals taken from a batched
forward are not the residuals of the prompt in isolation, which the archived
tree's probe records as the reason it clears the cache between prompts. The
same fact means the readout's cost is not amortizable, and that cost is the
operator's to elect per load. Review's by non-purchase, and this one wants a
device: the property is a count of forwards under a real backend.

```graph
node: spu-one-forward-per-prompt
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-one-forward-per-prompt
```

**The tap's failure while elected is a fault, not an absence.** Per charter
section 13.10, because an elected observability that silently stopped
observing is a record that reads as a run without readout rather than a run
whose readout broke. Review's by non-purchase, a tap made to fail under an
election being reachable wherever the tap itself is.

```graph
node: spu-tap-failure-is-a-fault
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-tap-failure-is-a-fault
```

## 7.5 The probability field

**It is produced at the signals' own site and from the same read**, per
charter section 13.11, in whichever context the generation runs: each context is made
with the session's field election (the adapter scale amendment, SCL-3). Section 6
already takes the distribution before the
sampler and already holds the logits as a host-side vector to compute the
entropy and the surprisal, so the field costs no additional read and no
additional copy: it is a ranking of a vector this crate is already
holding. Producing it anywhere else would either read a state the draw has
moved past or pay for the vector twice.

**The ranking is a partial selection and not a sort**, the depth being
small against a vocabulary in the hundreds of thousands. What is reported
is the depth's worth of candidates in descending probability with the
realized rank beside them, probabilities rather than logits because the
consumer's axis is probability and a consumer re-normalising per position
would be doing the same arithmetic this crate already did.

**The depth refuses below the sampling cutoff, before any device work it would
waste.** Charter section 13.11 rules the floor and the mechanism is this
section's. The cutoff is the `top_k` each generation carries (section 8), so this
crate judges it at each generation, before any append. A `top_k` above the depth
refuses as `FieldBelowCutoff`, which carries both numbers. A `top_k` of zero
refuses the same way, because zero keeps every candidate and its cutoff is the
whole vocabulary. Under a serving binding the coordinator loop judges the declaration's
default against the depth at load (`weaver-coordinator-Spec` section 6.1), before the
admit's device work. Under a diagnostic binding the replay's input identity judges
each recorded `top_k` before any re-feed (`diagnostic-replay-loop` section 3).
Refusing at the first turn instead would spend that work to learn what a
comparison of two integers answers, which is the fail-cheap-or-lie-expensive rule
again.

```graph
node: spu-field-depth-refused-below-the-cutoff
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-field-depth-refused-below-the-cutoff
```

**The field is observational and that is a test rather than a claim.**
Charter section 13.11 obliges an elected field to change no token, and
section 10 buys it: one declaration, one seed, the same turn run with the
election standing and without it, the token sequences compared whole. The
watch is what makes the split-run technique legitimate - two agents
carrying two elections and their records joined at token position - which
is otherwise a joint over sequences nothing proved identical.

```graph
node: spu-field-changes-no-token
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-field-changes-no-token
```

**Absent where unelected, and the absence has no shape.** No empty vector
crosses per position and no member sits null on the intermediate: the
message is not sent. A consumer counts what was produced rather than
filtering what was not, per the decode contract's section 2, and why the
election did not stand is the load event's to say rather than this seam's.

## 8. Sampling, and the carrier

**Every generation carries the values it samples with**, per the operator's ruling of
2026-11-11. The sampler's mechanism is theta: it is locked at load, and the engine block
names it (section 3.1.3). Its values ride with the turn. The declaration supplies the
defaults, the coordinator loop sends them with every generation, and the record states
the values each generation ran under.

**The carried set is six sampling values and one bound.** `AppendAndGenerate` carries
`sampling`, which holds `temperature`, `top_k`, `top_p`, `repetition_penalty`,
`repetition_window` and `seed`, and beside it `max_tokens`, the generation's token bound
(`weaver-types-Spec` section 4.4). Every member is required, and this crate defaults
none: a directive that lacks one does not parse. The names are the ones the request's
`sampling` block and `stop` object already use (section 6). The types are the ones those
members already render: `f32` for `temperature`, `top_p` and `repetition_penalty`, `u32`
for `top_k` and `repetition_window`, and `u64` for `seed` and `max_tokens`. So what a
generation carried and what its request records compare member for member, and the
rendered bytes do not move.

**Both engines build the whole sampler from the carried values at each generation**: the
mode, the filters and the penalty, as well as the stream (section 8.5). The penalty
window is still restored from the resident tail, at the carried `repetition_window`. An
earlier form of this section sent the values once, in the declaration at admit, because
the engine built its sampler once at session open. Section 8.5's per-generation build
had already made that ground false for the stream. Both engines still took the values
once, at open, and rebuilt each generation's sampler from them. The carrier hands each
generation its own.

**Each value is judged before the generation touches the session.** A value outside its
range refuses the directive with `SamplingOutOfRange`, which names the member. The
refusal comes before any append, and the session stays as the directive found it. The
ask the coordinator loop records carries the whole set (`weaver-types-Spec` section
4.4), so the refused value is in the record.

| Member | Range | Why |
|---|---|---|
| `temperature` | finite, 0 or more | Zero is the argmax draw on both engines. |
| `top_k` | a count below 2^31 | The GGUF engine takes it as a signed 32-bit integer. Zero keeps every candidate on both engines. Where a field is elected, a `top_k` above the field's depth refuses as `FieldBelowCutoff`, and so does zero, whose cutoff is the whole vocabulary (section 7.5). |
| `top_p` | finite, more than 0 and at most 1 | One keeps every candidate. |
| `repetition_penalty` | finite, more than 0 | One leaves the logits as they are. |
| `repetition_window` | a count below 2^31 | The GGUF engine takes it as a signed 32-bit integer. Zero holds no window. |
| `seed` | any `u64` | No value is refused. |
| `max_tokens` | at most the session's ceiling | Section 4.2. A zero bound is not refused, because the grammar refuses no zero ceiling (SPU-OPEN reports one unchanged). The generation it bounds reaches its limit before its first draw. |

**The adapter's scale is judged with them**, on the operator's approval of 2026-12-15
(the adapter scale amendment, SCL-2). `AppendAndGenerate` carries `scale` beside
`sampling`, outside it, and so do `ReFeed`, `MeasureDelta`, `Flush` and `Elide`:
`null`, the declared scale, or a finite f32 at least 0. A number below 0, or one that
is not finite on this crate's read, refuses `SamplingOutOfRange` naming `Scale`, before
any append. JSON spells no infinity and no NaN, and a non-finite f32 serializes as
`null`, which here means the declared scale, so every writer refuses a non-finite
scale before it serializes one. This crate's refusal meets only a number that narrows
to infinity on its read, as `1e39` does. A number with no adapter resident, `0`
included, refuses `ScaleWithoutAdapter`, so a base-only load and the native decoder
refuse every number. A scale names a context and not a sampler value: it is not in the
request's `sampling` block, and the request's `adapter` records it (section 6).

**The field's depth is judged at each generation now.** Until the carrier it was judged
at admit, against the frozen `top_k`. Under a serving binding the coordinator loop's
reader also judges the declaration's default at load (`weaver-coordinator-Spec` section
6.1), so a declaration that every generation would refuse still fails before any device
work. Under a diagnostic binding the values arrive with the replay, after admit, so the
replay's input identity judges each recorded `top_k` against the depth before any
re-feed (`diagnostic-replay-loop` section 3).

**The bound is the generation's, and the ceiling is the session's.** This is the
operator's ruling of 2026-11-11 and not a departure from it. The value that rides with
the turn is the generation's bound, per turn as the ruling lists it. The ceiling is the
room the session was placed with. Section 4.2 keeps it an admit-time session parameter,
stated at Open as `generation_limit` (SPU-OPEN), and the coordinator loop plans room
against it. A generation that asks for more than the room is refused, not served short.
The declaration's `max-tokens-per-turn` sets the ceiling. The loop's default bound is
that ceiling as Open states it, so a binary that freezes the ceiling cannot leave the
loop a default that every generation would refuse. The key's name is the grammar's, and
the bound is per generation: each generation of a turn, tool rounds included, is bounded
by its own `max_tokens`. How a turn's budget splits across its tool rounds is the loop's
question, and section 12 lists it.

**Retiring the ceiling was considered and left out.** The coordinator loop could plan
room against the bound it will send, with no `generation_limit` at Open. That would move
SPU-OPEN, the shared Open corpus, OPEN-FACTS in `state-management-spec-06` and the
coordinator loop's placement fit, for nothing this act reads.

**The dispositions retire for the carried set, and that is open for the operator's
ruling.** Until this act each sampling knob carried a `Disposition`: `Frozen` with its
value compiled in, or `OperatorTunable` and read from `decoder.tunable_values` at admit.
The seed alone was tunable, on the operator's ruling of 2026-08-20, because a
distribution gathered while temperature or the filters varied would report the sampler
rather than the task. The carrier makes that the loop's and the operator's choice, not
the binary's, and the record states every value of every generation either way. This is
the Planner's default on the operator's words of 2026-11-11, and the operator rules on
it.

**A production lock is an addition and not a redesign, if the operator asks for one.**
It would be a value the composition root compiles for a member, held by two refusals
that name the member. The SPU refuses a generation that carries a different value. At
admit, the SPU refuses an instruction whose default for the member differs, so a
declaration that every generation would refuse fails at load. For that check alone, the
lock's act adds the locked members' defaults to what the coordinator loop forwards at
admit. The carrier, the record and the loop's reader do not move.

**The session parameters keep their dispositions.** The context capacity and the
generation ceiling are elected at the worker's composition root (section 4.2):

```rust
pub enum Disposition<T> {
    Frozen(T),
    OperatorTunable,
}
```

A parameter is `Frozen` with its value compiled into the binary, or `OperatorTunable`
and routed from the agent's configuration at load. The machinery beneath takes a plain
value and never learns which side supplied it, so the two dispositions cost the same,
and a change between them is one line and a recompile. A parameter left without an
election does not compile: the type carries no third case and no default, which is the
claim section 10 sorts under the compiler.

```graph
node: spu-disposition-compels-election
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-spu
to: spu-disposition-compels-election
```

**The carried set's membership is a struct literal that a doctest reads.** It names
every member of `weaver-types`' `Sampling`, the seed among them, so a member added or
dropped stops the build. The seed is a member for the first time in this code's lineage:
the archived tree carried it as a hardcoded default and a determinism test, and never
made it configurable.

```graph
node: spu-knob-set-includes-the-seed
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-spu
to: spu-knob-set-includes-the-seed
```

**No sampling value reaches this crate at admit.** The coordinator loop takes the six
sampling names out of the map before it forwards the instruction
(`weaver-coordinator-spu-contract` section 2). An instruction that names one refuses at
admit as `ConfigInvalid` on `tunable-values.<name>`, so no value arrives by two routes.

**Every generation of a turn carries the same set.** The loop reads the defaults once at
load and sends them with every generation of every turn, the seeding and the tool rounds
included. So two generations of one decode differ only in their `generation_seed` and
their `round` (section 8.5).

**A re-feed carries its recorded generation's values, never the declaration's of the
day.** `ReFeed` carries `sampling`: the six members that the recorded `model.request`'s
`sampling` block holds. Where that block names `seed_rule` 2, it also carries `draw`,
the block's `tag` and `round`, and where the block names no `seed_rule`, it carries none
and derives under the first rule (section 8.5). `generation_seed` stays the check
(section 8.5). A recorded block that lacks a member fails input identity before any
re-feed, as any record missing what its claim requires does (`diagnostic-replay-loop`
section 3), and so does a block naming `seed_rule` 2 without its `tag` or `round`. A
re-feed carries no bound. It draws no token of its own and runs the length of its
recorded path, so its request's `max_tokens` renders the session's ceiling, as it did
before the carrier. A diagnostic binding therefore reads no sampling default. The six
are not required in its declaration, and the coordinator loop takes out any it names and
uses none of them, so WeaverAnalysis's derived declaration does not move.

**The carrier is the seam that later acts feed.** In this act the loop sends the
declaration's defaults. A value the world sends with a turn through the gate
(`weaver-gate-world-contract`) and a value a loop builder chooses are later acts. Each
feeds this carrier, and neither brings its own.

**What this buys is the iteration loop the disposition mechanism was for, without the
recompile.** A developer moves a default in the agent's declaration and reloads, and the
next generation samples with it. The record names the values of every generation, so two
runs under different defaults are told apart from the record alone.

**The effective values are what the record holds.** This crate renders the values each
generation sampled with into `model.request`'s payload, per `weaver-trace-PRD` section
3.2: the six in its `sampling` block and the bound in its `stop` object. A replay reads
them there and nowhere else. The claim is review's by non-purchase. It is the near twin
of section 10's capture, read the other way: the capture holds the carried set against
the recorded block, and this clause asserts what the record holds.

```graph
node: spu-effective-values-recorded
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-effective-values-recorded
```

**The carrier's acceptance is an identity, and the code act reads it before any other
test.** Set the declaration's defaults to the constants the composition root froze
before the carrier: `temperature` 0.7, `top-k` 40, `top-p` 0.95, `repetition-penalty`
1.1 and `repetition-window` 64, with the declaration's own `seed` and
`max-tokens-per-turn`. For the same artifact, context, seed and turn reference, the
record is then byte-identical to the record before the carrier, with three exceptions:
- The bytes that differ between any two runs today may differ, and no others: the
  envelope's `session`, `run`, `wall_ms` and `monotonic_ns`, and the measurement's
  `timings`.
- The `admin.act` events either record holds after its `load` are set aside whole,
  both records holding the same number of them, as the replay identity requires
  (`weaver-coordinator-loop-contract` section 6, step 1).
- The carrier adds two members to the record, and only on a refused append: the
  `refusal` event's ask carries the set and the bound the directive was sent
  (`weaver-types-Spec` section 4.4). A run with no refused append writes no byte that
  the carrier changed.

The request's `sampling` block and `stop` object keep their members, their order and
their value types. The `load` event carries no sampling value, and the Open answer does
not move. The code act reads the identity with the request-identity device instrument
(`tests/request_identity.rs`) on one card and on the pair. The request box is rendered
in the binary, so the instrument drives the binary through one admit, one open and one
generation, and it speaks the wire as raw JSON so that one file runs in the tree before
the carrier and in the tree after it. It compares, byte for byte, every token frame and
the closing answer's request box, emission, finish and content, and the measurement
less its `timings`, which holds the tokens and the entropy and surprisal values.
Both runs load one build of the engine libraries, because two builds of one engine
source can differ in their library digests, which the measurement's engine block
records.

## 8.5 The seed's derivation

**The declared seed is the `seed` the generation carries** (section 8): the
declaration's default, which the loop sends with every generation, or, for a
re-feed, the recorded generation's value. The name stays because the records
already use it, and the derivation below does not change.

**Two rules, each one function, stated here so two readers cannot differ.**
The derived seed of a generation is `splitmix64` applied to the declared seed
mixed with the turn and with which generation this is. **The second rule keys
the generation to the loop's ask**, on the operator's ruling of 2026-12-09:
"Key the number to the loop's own identity for each ask instead, so the seed
is a function of declared material and the loop's request alone." It mixes
the decode ask's `tag` and the generation's `round` within that decode, which
the directive carries as `draw` (`weaver-types-Spec` section 4.4). **The
first rule keyed the generation to its ordinal within the turn**, counted by
this crate in the order the generations reached it, and that order is timing
once a pass holds asks outstanding together. Every generation from the act
that lands the second rule draws under it. **Until that act lands, the code
derives under the first rule alone**, so a build from before it is not
deployed as drawing under the second, and no record it makes names
`seed_rule`. The first rule stays stated for the records drawn under it, so
that a re-feed of such a record derives what it drew:

```rust
pub fn derived_seed(declared: u64, turn: &TurnKey, tag: u64, round: u64) -> u64
pub fn derived_seed_rule_1(declared: u64, turn: &TurnKey, generation: u64) -> u64
```

**It is stated to the bit, because two implementations that differ by one
constant produce runs that cannot be compared and nothing says so.** All
arithmetic is on `u64` and wraps. The turn enters as a hash rather than as
itself, the reference being a string admin minted and this crate needing a
number from it without caring what it spells.

    fnv1a(bytes):                       the reference's UTF-8 bytes
      h = 0xcbf29ce484222325
      for each byte b:  h = (h XOR b) * 0x100000001b3
      answer h

    finalize(x):                        splitmix64's finalizer
      z = x + 0x9e3779b97f4a7c15
      z = (z XOR (z >> 30)) * 0xbf58476d1ce4e5b9
      z = (z XOR (z >> 27)) * 0x94d049bb133111eb
      answer z XOR (z >> 31)

    derived_seed(declared, turn, tag, round):          the second rule
      state = finalize(declared XOR fnv1a(turn))
      state = finalize(state XOR tag)
      answer  finalize(state XOR round)

    derived_seed_rule_1(declared, turn, generation):   the first rule
      state = finalize(declared XOR fnv1a(turn))
      answer  finalize(state XOR generation)

**The round is zero-based**, so a decode's first generation is round zero
and each tool round after it one more, and the base case below pins it.
**The tag is the loop's**, an integer the loop chooses and keeps unique
within its pass (`weaver-coordinator-loop-contract` section 2.1), so two
decodes of one pass draw distinct streams. A tag used twice in one pass is
a break that runs no second decode (`weaver-coordinator-loop-contract` section
4). **Loop 0's wind-down carries no tag**, being asked by no loop, and
derives with `tag` 0. It is the one decode of its own turn
(`weaver-coordinator-Spec` section 6), so no generation of that turn can share
its key. The first rule's ordinal was zero-based too. `splitmix64`'s
finalizer is chosen for being short enough to state in full, standard
enough to be recognised, and well distributed on sequential inputs, the
last mattering because the ordinal is sequential and adjacent turns must
not draw adjacent streams. Measured on the first rule's vectors, adjacent
ordinals differ in 33 of 64 bits and adjacent turns in 31. Under the
second rule, averaged over a thousand adjacent pairs, adjacent rounds
differ in 31.9 of 64 bits and adjacent tags in 32.0.

**Test vectors, which an implementation checks itself against.** They are
the specification's, computed independently of any implementation, and a
build that disagrees with one has a defect rather than a variation.

The second rule:

    declared              turn   tag                   round   effective
    0                     t-1    0                     0       0x45052b929ed00806
    11                    t-1    0                     0       0xf693181fca77981c
    11                    t-1    0                     1       0x6e471b22d2f46d64
    11                    t-1    1                     0       0x07b25ba37937c7cd
    11                    t-2    0                     0       0xd6375335dbcff857
    2814393375            t-2    7                     3       0x087344c83ab0195f
    18446744073709551615  t-1    18446744073709551615  0       0x6fbb79241c3f874c

The first rule:

    declared              turn   generation   effective
    0                     t-1    0            0x458763dd2277adcc
    11                    t-1    0            0x6025a13ad2f4a430
    11                    t-1    1            0x5144c61d6c67c975
    11                    t-2    0            0x25f1b675aac3c47d
    2814393375            t-2    3            0xcf4ad3d2e2e14630
    18446744073709551615  t-1    0            0x007be97cffceca04

    fnv1a("t-1") = 0x5627091943b2a601
    fnv1a("t-2") = 0x5627061943b2a0e8

**The round counts within its decode, and the tag names the decode.** A
decode runs as many generations as its tool rounds, up to the coordinator loop's
bound, and two of them sharing a seed would draw one stream twice: the
model would answer its own tool result with the same run of luck that
produced the call. Keying to the turn, the tag and the round rather than to
anything counted across the residency is what keeps the derivation free of
history. **It is free of the coordinator loop's and this crate's timing too**: a pass
that holds several decodes outstanding draws the same seeds whichever reaches
this crate first. What is left is the loop's choice of tag. A loop that
names its tags from its request samples alike when it runs twice over the
same declared material. The board client numbers its tags in the order it
sends them (`weaver-coordinator-loop-contract` section 7), which follows the
wire file's program and the order its returns arrive in. Returns carry no
ordering promise across tags, so a loop whose sends wait on several
outstanding returns can carry their order into its tags. This
crate counts no generation under the second rule. Under the first it counted
each turn's generations as they reached it, and it still does so only to
re-feed a record drawn under that rule.

**Nothing about the count is carried between residencies**, so a second
run of the same turn under the same declared seed derives the same value.
That is the property the whole ruling exists for, and what it takes to use
it is worth stating exactly, since a reader who supplies the wrong member
gets an answer rather than a refusal.

**Re-entering a recorded generation supplies the whole sampling block and
checks one member of it.** The declared seed, read from `seed`. The rest
of that block's values beside it, temperature and the truncating filters
and the penalty pair, because the stream those inputs fix is read through
them and a different filter answers differently. The turn, as its
reference. The rule, read from `seed_rule`, with its key: under the second
rule the `tag` and `round` the block records, which a re-feed carries as
its `draw`, and under the first, a block with no `seed_rule`, the
generation's index within its turn, zero-based, which this crate counts
as the re-feeds reach it. And the same resident context and weights
standing behind all of it, since the derivation governs the stream and
never the distribution it is read against.

The block is the record's own, one place holding every value the sampler
ran with, so a re-entry reads it rather than assembling the surface from
a declaration that may have moved since. A re-feed carries exactly that
(section 8).

**`generation_seed` is not among what is supplied.** It is the recorded value a
correct re-entry reproduces, which makes it the check rather than an
input, and nothing in this crate accepts a seed by that route: the sampler
is built from the rule's function of the inputs above and from nothing else.
Supplying it in place of them is not a shortcut but a different operation
this program does not offer.

```graph
node: spu-seed-derives-per-generation
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-seed-derives-per-generation
```

**The sampler is built per generation and holds nothing between them.**
Both engines construct their sampler from the derived seed at the start
of each generation, so no stream survives a generation boundary and no
generation's draws depend on another's. The penalty window is restored
from the resident tail rather than accumulated across generations, the
window's length being a knob and the tail being where the tokens are: the
native path already read the tail directly and the GGUF chain accumulated
its own copy, so reading one source makes the two agree by construction
rather than by two implementations staying in step.

**A seed's stream is the engine's, so one seed draws one path only under
one engine.**
- At llama.cpp v1.1.1 (`1579b0254`), the GGUF chain's `dist` sampler takes
  one value from its generator when a single candidate is left. `top_p`
  often leaves one. At `e21cdc11` it took none.
- From the first such position on, every later draw takes a different
  value. A moved draw can still select the same token, as it does wherever
  one candidate is left, so the tokens part only where a moved draw selects
  another token. So one seed under one chain can answer different tokens on
  the two engines.
- The record names the engine. The `engine` block carries
  `build.ggml_version` and `build.ggml_commit` (section 3.1.1).
- The replay's input identity (`diagnostic-replay-loop` section 3, step 1) judges the
  engine by its name, version and commit at the first re-fed answer. A record drawn
  under another engine is abandoned there, naming both, and is no divergence. A re-feed
  certifies only under the engine its record names. A record that names none is not
  judged on it.

**Each token that becomes resident enters the window once, in every
drive.** A window of `repetition_window` tokens holds that many resident
positions. The tail the reseed hands over enters one token per position,
and each token decoded since enters once. In a generation that token is the
draw. In a re-feed (section 4.6) it is the recorded token, and the draw at
the same position enters nothing, so a draw that departs from the record
does not move the window the next draw sees. The native path reads the
window from its resident tail at each draw. On GGUF the decode accepts the
tokens it made resident into the chain, and the crate draws through the
chain without the engine's own sample, because that sample accepts the
token it draws before it answers it. A second accept would count each
token twice and halve the positions the window covers.

**The watches probe the window at the engine seam with crafted logits**, so
the model's distribution does not decide the reading. The knobs are a
two-slot window, a penalty that sinks any token in it and a top-k of one.
A draw is decoded and the window is probed: counted once, it holds the
reseed tail's token and the draw, and counted twice, the tail's token has
left it. In a re-feed, a recorded token that differs from the draw is
decoded and the window is probed: it holds the recorded token and not the
draw. A third watch holds the crate's draw to the engine's own: one seed
and one prompt drive the crate's draw on one context and the engine's
sample on a twin, and the two answer the same token and the same
distribution at every position, for longer than the window, with the
penalty on and with it off. The second declaration is the one that reads
the array's sorted flag, because a penalty that acts marks the array
unsorted after it.

**This retires the flush's coupling to sampling rather than repairing
it.** The GGUF chain's reset cleared the penalty window and reseeded the
draw together, because llama.cpp's chain reset reaches every sampler in
it. With the window read from the resident tail there is nothing to clear:
after a truncation the tail is the truncated tail, and after a
re-establishment it is what was re-established. The reset is not called
and the accident it carried cannot recur.

**The watch is a flush standing between two generations**, which is the
case the retired coupling lived in: two generations of one turn with a
flush between them, each round zero of its own decode under its own tag,
draw the streams their keys name, and the second's
stream is what it would have been had no flush happened. Watched under the
reset's restoration, which reseeds the second generation to the declared
value and fails the comparison.

```graph
node: spu-sampler-holds-nothing-between-generations
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-sampler-holds-nothing-between-generations
```

**The request records both seeds, under these two names, and the rule
with its key.** The rendered sampling block of the `model.request` carries
them:

    seed              the declared seed, as the generation carried it, u64
    generation_seed   the derived value this generation drew from, u64
    seed_rule         2, the rule it was drawn under
    tag               the decode ask's tag, u64, or null for loop 0's wind-down
    round             the generation's round within its decode, u64

**A block with no `seed_rule` was drawn under the first rule**, on the
trace's rule that growth is by addition and the act adding a member says
what its absence means (`weaver-trace-Spec` section 3). Every block written
before this act lacks the three, and it derives under the first rule, so
the 2026-08-20 corpus keeps its meaning. Without the rule's number, a
re-feed of an older record would fail its `generation_seed` check under the
new function.

**`seed` keeps the meaning it already had**, which is the reason for the
naming rather than a preference between words. Every record written before
this act carries `seed` as the value the sampler was built from, and that
value was the declared one because the two were the same number. Reusing
the name for the derived value would silently reinterpret every earlier
record, and the 2026-08-20 corpus is the one this program's first findings
rest on. The new member takes the new name.

**Neither is called effective**, and this section's prose does not use the
word for them either: this crate already spends it on the values a
generation ran under, and `seed` is one of those. A member named for the
derivation says what it is without borrowing a word that already means
something one layer up.

Both are recorded because either alone is a half-answer. The declared seed
does not say what a generation drew from, and the derived seed does not
say what to declare in order to re-enter it. Section 10's capture of the
sampling block reads both members and their values, the same instrument
that holds the carried set against the recorded block.

This crate renders the block, so the pair reaches the record without the
trace crate learning either name.

## 9. The failure vocabulary

```rust
pub enum ChannelFault {
    Truncated { bound: usize },
    Undecodable,
    Closed,
}
```

**Refusals are the floor's and faults are below the exchange layer,** the same
split `weaver-coordinator-Spec` section 7 and `weaver-gate-Spec` section 5 make.
Every refusal this crate issues is a `lifecycle-refusal` on the residency seam
or a `token-refusal` on the decode seam, drawn from the floor and never
twinned. A fault the worker survives is a `fault-report`, also the floor's,
carried on whichever seam the exchange belongs to, per charter section 13.10.
**The split itself is `weaver-coordinator-Spec` section 7's and the record here is
this crate's side of it.** That Spec argues the principle and `weaver-gate-Spec`
section 5 adopts it with a record of its own, so one node with three edges would
say the wrong thing: what each crate asserts is which floor type its own seams
carry, and this crate is the only one of the three holding two seams and two
refusal types. The principle is cited and the mapping is recorded. Review's by
non-purchase, a refusal raised on each seam being reachable without a device. **It
grounds in apex section 5.3.** A contract names the errors each party can return, so
a crate that twinned a local error type beside the floor's would answer with a case
its own contract does not describe, and the completeness that invariant claims would
hold for the document and not for the code.

```graph
node: spu-fault-below-the-exchange-layer
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-fault-below-the-exchange-layer

edge: grounds
from: spu-fault-below-the-exchange-layer
to: axiom-contract-is-a-complete-interface
```

**An emission that is not UTF-8 is not a decode fault**, per the operator's
ruling of 2026-11-08 on #493. The model drew those tokens, the signals were
computed and the identifiers are the record, so a turn that faulted on them
would lose a generation that happened, which is the trace's own loss. The bytes
are kept as section 6 rules, and the turn answers as any other. Only the
engine's failure to render a token's piece faults at the text step.

**A directive out of order for its seam's state answers `OutOfOrder` and is not
queued, on both seams.** `weaver-types-Spec` section 5 owes the refusal to each
organ and enforces it nowhere, and section 3 of `weaver-coordinator-spu-contract` and
section 3 of `weaver-coordinator-spu-decode-contract` each bind it here against a
state of their own, so this document states it twice rather than once in the
abstract. **The order is judged against the channel's recorded position before
the directive reaches residency or the session,** which is what makes not-queued
mean anything at all, a refusal that had already run the work being a refusal
about nothing, and it is what puts every position inside a test with no artifact
resolved and no device taken.

**The residency seam has three positions and the last is terminal,** per that
contract's section 3: before-admit, admitted, released. Admit is first and
happens exactly once, so a second admit answers `OutOfOrder` whatever the first
answered, this crate admitting once and dying per section 3 rather than matching
a prior residency against a later request. A release with no completed admit
before it is refused and not queued, there being no residency for it to end, and
a directive of any kind arriving after a release answers the same.

**The decode seam holds the richer state and the decode contract rules all of
it.** Open is first, happens once, and is valid only after the residency it
serves is confirmed, so an open before residency answers `OutOfOrder`. One
generation is in flight at a time, so a second append-and-generate while one is
outstanding answers the same, one turn behind one intent. The generation rule is
per residency, on the operator's ruling of 2026-12-09, "Serial rules are per
residency." Flush is valid only
between turns, so a flush arriving mid-generation answers the same, the cancel of
section 4.3 being what that case has instead. The elision is valid on the flush's
ground and for its reason, per the decode contract's ordering: a span named
against a sequence still growing names positions that will have moved by the
time it lands. **Cancel is the one directive whose window is the session
rather than the generation,** and a cancel at rest answers at rest rather
than refusing, which is the contract's own reading and not a fourth position
this document adds.

**The adapter's scale adds four refusals and two directives**, on the operator's
approval of 2026-12-15 (the adapter scale amendment, SCL-2 and SCL-3), each answered
before any append and each the floor's `token-refusal` (`weaver-types-Spec` section
4.4):

- `ScaleWithoutAdapter`: a number with no adapter resident, `0` included.
- `ScaleCacheBound`: a scale that needs a context beyond the bound of two per session,
  on a generation and on a `MeasureDelta` alike.
- `ScaleCacheFailed`, naming the stage: a context the engine cannot make (`create`),
  attach (`attach`) or fill with the identity prefix (`prefix`), or a cut's re-fill on
  a context other than the load's (`refill`). The context is closed and the session
  stands (section 4.2).
- `NoScaleContext`: a `Flush` or `Elide`, a `ReFeed` in the replay, or a `CloseScale`,
  at a scale with no context, cutting nothing.

`OpenScale` and `CloseScale` are the replay's alone. `OpenScale` at a scale that has a
context, and either directive at the declared scale, answers `OutOfOrder`. A failure on
the load's context, at Open or later, and a failure of a generation's own decode after
its context stood, stay decode-engine failures.

**Each seam carries its own refusal type and neither carries a twin of the
other's,** per the split above: the residency seam answers a `lifecycle-refusal`
and the decode seam a `token-refusal`, both drawn from the floor with the
`OutOfOrder` case the floor already holds. **The two are two records,** because
the two seams hold two different ordered states watched by two different
fixtures, and one record would report a single instrument for behaviours that
fail independently. Section 10 buys both, which discharges this crate's side of
the owing on both seams, the way `weaver-gate-Spec` section 6 discharged the
gate's on its one. **Both ground in apex section 5.3,** whose completeness reaches
the ordering guarantees a party relies on and provides: an interface that names its
vocabulary and its errors and leaves what happens outside its ordered state to the
implementation has a hole in it, and a queue is what fills that hole silently.
**Both also ground in apex section 5.5, and that is a second reason rather than the
first one restated.** A directive out of order arrived in an order this crate did
not choose, the coordinator loop driving both seams and no organ ordering its own
traffic, so the mis-ordering is a timing failure between domains and that invariant
makes the loop answerable for it. Queueing would be this crate reconciling that failure
inside its own domain, which is the reconciliation 5.5 assigns to the loop by
construction, and the refusal is what returns the failure to the party answerable for
it. The decode seam carries the sharper case, an open being valid only after the
residency it serves is confirmed, which is one contract's ordering read against the
other's.

```graph
node: spu-out-of-order-refused-on-residency
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-out-of-order-refused-on-residency

edge: grounds
from: spu-out-of-order-refused-on-residency
to: axiom-contract-is-a-complete-interface

edge: grounds
from: spu-out-of-order-refused-on-residency
to: axiom-harness-integrates-by-the-loop

node: spu-out-of-order-refused-on-decode
kind: assertion
tag: perturbation

edge: asserts
from: weaver-spu
to: spu-out-of-order-refused-on-decode

edge: grounds
from: spu-out-of-order-refused-on-decode
to: axiom-contract-is-a-complete-interface

edge: grounds
from: spu-out-of-order-refused-on-decode
to: axiom-harness-integrates-by-the-loop
```

**The admit refusal cases are the charter's enumeration and this Spec adds
none.** Charter section 10 holds the set open with a candidate list and names
the decode workflow's measurements as what closes it, and the cases the
merged floor already carries, the artifact unresolvable or unreadable, the
device unable to admit, are what this crate maps its failures onto.

## 10. What is enforced, and by which instrument

Per apex section 11, the threat walks first.

**The first walk: this process holds a handle it should not.** The adversary
is a fork discipline that failed upstream, leaving this process holding the
trace descriptor or the coordination channel to admin, which would put a
writable handle to the agent's own record inside the agent's model server. The
mechanism is the coordinator loop's close-on-exec discipline at the fork, per
`weaver-coordinator-spu-contract` section 1, and this crate's own count check at
entry, per section 2. The test starts the binary with a deliberately leaked
extra descriptor and confirms it refuses to serve, watched to fail when the
count check is removed.

**The second walk: a same-uid process attaches.** The adversary is an elected
tool running as the agent uid, the attack a `ptrace` or `/proc/[pid]/fd` reach
into the process holding the weights and both channels. The mechanism is the
dumpable flag cleared at entry, a set and not a check. The test confirms the
flag is clear after entry, watched to fail when the set is removed.

**The third walk: the agent alters the artifact it runs on.** The adversary is
the agent's tool surface writing to the model artifact, which would change what
the record's weights hash describes. The mechanism is the operator's
provisioning, the artifact owned by a principal that is not the agent and
readable into it, per charter section 7, and this crate's contribution is the
hash computed at admit from the bytes it loaded rather than from a
manifest handed to it. The test alters an artifact between two admits and
confirms the recorded hash differs, watched to fail when the hash is cached
across the change.

**Enforced by the compiler.**

- The fork seam is a compile-fail pin, per the archived tree's own device and
  this Spec's inheritance of it: a doctest calling the eval-callback setter
  fails to compile against the upstream crate and compiles against the fork, so
  reverting the pin breaks the build rather than silently removing the readout
  capability. This is the pin the survey names as the one thing standing
  between the fork and a quiet loss. **Its record is tagged for the mechanism
  this bullet names rather than for the heading it sits under,** which is a
  doctest that must fail to compile, and it sits at the end of this section
  because the argument for it is nowhere else.
- The floor's wire enums are exhaustive, so every case added later reaches this
  crate's matches loudly. `weaver-types-Spec` section 4.2 argues that property
  and declares its record, and this crate consumes it.
- Descriptors are owned types end to end.
- `Disposition<T>` makes a session parameter without an election a compile error,
  so a builder cannot leave one unstated.
- The carried set is a struct literal a doctest reads (`weaver-types`' `Sampling`),
  every member named and the seed among them, so section 8's set is membership the
  build checks rather than a list a builder consults.
- The signal vectors' field is an option of a non-empty vector, its doctest
  reading the field's type, so the empty vector section 6 forbids is
  unrepresentable and the pairing is what remains for review there.
- The width declaration's field is a set type, its doctest reading a
  non-contiguous set literal, so a maximum cannot be declared, and the admission
  judgment against it is what remains for the perturbation below to watch.

**Enforced by compile-fail tests, because the property is an absence.**

- No path-taking model loader beyond the binding's own resolution: doctests
  constructing a loader from a bare `&str` and a `PathBuf` outside the
  admission path fail to compile. Two named shapes rather than a claim about
  all possible shapes, **with the general prohibition staying review's,** per
  the split the floor Specs make. **The split is two assertions rather than
  one,** the pinned shapes and the prohibition itself, both sitting at the end
  of this section because this bullet is the only clause that argues either: a
  single record tagged for the mechanical half would claim the doctests for the
  whole, which is the overclaim this corpus refuses in prose and has no reason
  to admit in a graph.
- No scoped-clear over a resident range: the session type exposes no method
  that reduces `resident_len` except the flush and the elision, and the elision
  reaches its interior outcome by re-establishing and re-decoding the survivors
  rather than by the range-clear the pin forbids, per section 4.5. Both
  reducers are recorded, so a rewind stays unrepresentable rather than
  forbidden, which is the append-only discipline made structural. Its record
  sits at the section 4.2 clause that argues the absence, beside the
  behavioural record the perturbation bullet below carries, the two being two
  claims about one property rather than one claim twice.

**Enforced by the manifest.** The internal dependencies are exactly
`weaver-types` without its `config` feature and `weaver-traits`, read against
the graph's two floor links under gate H2, the second landing with the charter
correction of section 1.1. No async runtime, no logging crate, and no HTTP
client in the resolved tree, by the build-time `cargo tree` assertion the floor
Specs share. Both fork pins resolve to their pinned revisions and
`llama-cpp-sys-2` resolves to the same source as `llama-cpp-2`, checked in the
same assertion, because the two-sys-crates failure is a resolution fact rather
than a code fact.

**Requiring a perturbation-verified test.**

- The native path judges the architecture before the shapes: a config declaring an
  architecture it does not serve refuses naming that architecture, and one
  declaring none reaches the shapes as before. Watched by judging after the parse
  instead, where a stock Qwen3 export refuses on a null `sliding_window` and names
  a config line that is correct, which is the state issue #507 met.

- A `System` message renders on every renderer that serves a conversation, and
  folds into the user turn that follows it where the template names no system
  turn. **These are two claims with two watches, and an earlier form of this
  entry named one outcome for both.**

  The rendering is confirmed by watching gemma or mistral answer
  `MalformedForFamily` when the role is removed from a delta path, which is
  the state that broke every turn of a dev-loop run against those families
  while the declaration's prefix rendered perfectly.

  The folding is confirmed differently, because once the role renders, an
  unfolded message no longer refuses - it renders as its own turn. So the
  watch is the merged text: replace `render_each`'s `fold_for_template` call
  with the messages unchanged and the two texts arrive in separate turn
  wrappers rather than one.

  **Both watches cover the delta path and not only the prefix**, the control
  loop's own voice travelling as a delta, and `weaver-coordinator` taking no
  dependency on this crate, so no workspace build compiles the loop's roles
  against the families that must render them.
- Truncation is a fault: an envelope over the 64 kibibyte bound on the lifecycle
  channel produces `Truncated` and no directive, confirmed by watching a silently
  shortened directive decode when the `MSG_TRUNC` check is removed. This is the
  watch `weaver-coordinator-Spec` section 8, `weaver-admin-Spec` section 10, and
  `weaver-gate-Spec` section 6 each buy, and until issue 37 closed this crate was
  the only one of the four receiving crates carrying the obligation on prose
  alone.
- A lifecycle directive out of order is refused and not queued: a release before
  any admit answers `OutOfOrder`, a second admit answers the same whatever the
  first answered, and any directive after a release answers the same, the
  released position being terminal. Confirmed by watching the second admit reach
  the resolution step when the admitted position is allowed to accept one, and by
  watching a held release run at the next directive when the refusal is replaced
  by a queue. The positions are driven against the channel's recorded state, per
  section 9, so the fixture resolves no artifact and takes no device. **The
  second-admit arm watches the refusal and not the idempotence claim beside it,**
  section 3's no-matching rule being about what a completed residency would be
  compared against, which this fixture never produces.
- A decode directive out of order is refused and not queued: an open before the
  residency it serves is confirmed answers `OutOfOrder`, a second
  append-and-generate while one is in flight answers the same, and a flush
  arriving mid-generation answers the same. Confirmed by watching the second
  generation reach the session when the in-flight position is dropped, and by
  watching the flush reach the session's truncation path when the between-turns
  condition is removed. What each arm reads is whether the directive was
  dispatched or refused, which is what not-queued means and what the recorded
  state puts within reach of a fixture holding no residency. **The flush arm is
  the one worth having,** its perturbation corrupting a session rather than
  answering wrong, which the next turn's framing reports and the flush's own
  answer does not.
- The elision's two watches, both at section 4.5's records: an unremovable
  span refuses and the session stands as the ask found it, watched under the
  guard narrowed to `to < from`, where eliding nothing answers with equal
  counts, an elision authored over nothing. The second: the removal is exact and
  ordered, asserted on the tokens themselves and watched under a kept vector
  built from the tail alone, because the confirmation's counts cannot catch a
  lost survivor or a reversed tail.
- The cheap refusals precede the device judgment: against a fixture entry declaring the
  widths one and two, with a binding naming three devices, a binding whose artifact
  resolves to nothing answers the resolution refusal rather than the width refusal, and
  an artifact whose header cannot be read answers on the header rather than on the
  devices. Confirmed by watching both fixtures answer on the width when the resolve and
  header steps move below the judgment. **The three-device set is what makes the watch a
  watch,** since it fixes what the reordered path would answer, so the two arms differ
  by the ordering alone and neither reaches a device under either arrangement.
- The session never rewinds: a multi-turn session's resident length moves only
  by appends and by the two recorded reducers, the flush and the elision, and
  each turn's prompt tokens are the delta's alone, confirmed by watching the
  count return to the full history when the append path is replaced by a
  re-prefill. This is the archived tree's own session test carried over, and
  it is the one that proved the recurrent-architecture failure. The elision's own
  re-decode runs through the re-establish path the flush already takes and is
  not the rewind this bullet forbids, being recorded and being a return to no
  state that ever stood.
- The terminator lands on both paths: a cancelled turn leaves a session that
  accepts the next delta cleanly, confirmed by watching the next turn's framing
  break when the terminator step is skipped on the cancelled path.
- The stop is bounded: a cancel lands within one token's decode, confirmed by
  watching the bound fail when the check moves outside the loop.
- Marker promotion, per renderer: every control marker tokenizes to exactly one
  token, confirmed by watching a marker degrade to subword text when the
  special-token path is bypassed. **This is the inbound direction of section 5
  and only that,** the outbound direction taking the bullet below, which is why
  that clause reads as two records.
- Outside text is plain, per renderer (section 5): a delta whose tool result, user
  turn, system message and schemas spell every marker holds the special tokens of the
  same delta spelling none. Read against each vocabulary a run can reach, and for every
  registry entry against a synthetic vocabulary holding every family's markers.
  Confirmed by watching the special tokens multiply when the render is tokenized whole,
  and when the outside spans are tokenized with the engine's special-token switch off
  instead of being broken.
- A rebuilt call's text is plain, per renderer that renders a call (section 5): a call
  whose name, argument names and values at every depth spell every marker holds the
  special tokens of the same call spelling none, the wrapper's among them. Read against
  the same vocabularies. Confirmed by watching the special tokens multiply when the
  values, or the names, are pushed as the renderer's own.
- Ordinary text tokenizes as the whole render does (section 5): over a corpus with line
  feeds, spaces and punctuation at both ends of the content, and over calls holding
  code, quotes, line feeds and characters outside ASCII. Confirmed by watching the
  tokens differ when the render is cut at every span's bounds.
- A recorded render gives its recorded tokens again (section 4.6): over renders whose
  outside text spells every marker, against each vocabulary a run can reach, and over
  mixtures of both kinds of text against a synthetic one. A call whose value spells them
  is read back both ways, as a record made before section 5 covered it and as one made
  after. Confirmed by watching the whole string's tokens answer where the walk is taken
  out.
- Identifiers no reading gives are never appended (section 4.6): a list with a foreign
  identifier, a short one and an empty one each answer the whole string's tokens, and
  the walk stays inside its bounds. Confirmed by watching the carried list answer where
  the comparison of the pieces is taken out.
- The parse reports an unrecovered call: an emission opening a renderer's call marker
  and naming nothing the parser can recover answers with that fact rather than with a
  clean turn's content, an `UnrecoveredCall` block in its content and a report naming
  the fragment, the reason, and the grammar, confirmed by watching the fragment arrive
  as ordinary assistant text when the unrecovered case collapses into the text path, and
  by watching an unclosed fixture report `unparsed` when the kernel's closing-marker
  check is skipped. The fixture is a rendered string against a family module, so the
  watch reads the parse's own answer and reaches neither a model nor a device.
- The report crosses on the answer: a generation whose parse met an unrecovered call
  answers with the entry in `Generation`'s `unrecovered`, confirmed by watching the
  member arrive empty when the report is printed to the operator channel instead, as
  it was before the ruling of 2026-10-13.
- An `UnrecoveredCall` block renders back as written: a fixture fragment renders to the
  same bytes the emission carried, confirmed by watching the render differ when the
  renderer emits the block's fragment without its markers.
- Granite's tool bracket: each row of section 5.1's tables of behaviours, tests and
  perturbations. Every fixture is a rendered string against the family module, a
  rendering of the pinned template by its reference engine, or the Granite vocabulary,
  so the watch reaches neither a model nor a device.
- A closer that is the stop that ended the generation is met at the end of the emission:
  a well-formed llama call ended by `<|eom_id|>` and a well-formed gpt-oss call ended by
  `<|end|>`, each without its closer as a live emission carries it, recover rather than
  reading `unclosed`, confirmed by watching both read `unclosed` when the kernel treats
  the closer as never met, the shape it reported before the ruling.
- A closer that did not end the generation never came: a llama call cut by the length
  limit and a gpt-oss call ended by `<|return|>`, where `<|end|>` closes calls, both
  read `unclosed`, confirmed by watching both recover when the kernel meets the closer
  whatever ended the generation.
- The drawn stop names its condition: a generation ended by a stop records the token
  drawn, and a generation the length limit cut records none, confirmed by watching the
  limit record a stop when every path records one, and the condition named is the one
  drawn, confirmed by watching the first condition named whatever was drawn.
- No call inside another call's span runs (section 5), over the five families that close
  a call. A call left open that holds a whole one, with text after it and without, is
  one `unclosed` entry to the end of the emission, and so is a whole call after a broken
  one, confirmed by watching the inner call recover when a second opening marker ends
  the open call. Three levels close in one span, and a call after a closed span
  recovers, confirmed by watching the span end early when the depth stops at two.
- A closed call that holds another goes whole to its family's recovery (section 5), each
  family answering as its row states, confirmed by watching the span end at the first
  closing marker. An outer call with no name of its own refuses where the inner one has
  one, and a second call that shares a span with the first is not taken into its
  arguments, confirmed by watching gemma4 and gpt-oss answer the inner name when the
  search runs over the whole span, and the first call when the arguments go unchecked.
- The stop closes one level (section 5): a llama call and a gpt-oss call that hold
  another and end at their closing stop are `unclosed`, confirmed by watching the span
  go to the recovery when the stop closes every level.
- The scan's work is linear and its fragments are bounded (section 5): over an emission
  of opening markers alone, and one of whole calls, the bytes searched are at most
  twice the emission's, and the fragments together are no longer than the emission.
  Confirmed by watching the count pass that when each opening marker searches for the
  closing one again. The watch counts bytes and reads no clock.
- A call outside any other is read wherever it stands (section 5, a named limit): a call
  inside a code block of the answer, and a call shown in a value after a closing marker
  alone, each recovered. Confirmed by watching the quoted one go when the scan reads a
  call after a code fence as text, and the shown one go when a closing marker does not
  end a span. An opening marker alone in a value leaves its call and the next one
  `unclosed`, confirmed by watching the next one recover when an opening marker ends the
  open call.
- The registry substitutes nothing: an artifact whose header names an architecture this
  binary does not carry refuses at admit naming that architecture, confirmed by watching
  the admit proceed on a carried architecture's module when the table gains a
  nearest-match fallback. The watch reads the architecture the refusal names rather than
  the fact of a refusal, so a refusal arriving on some other ground does not pass it.
- The width condition refuses against the declared set: a fixture entry declaring the
  widths one, two, and four refuses a binding naming three devices, and the refusal
  names the width. Confirmed twice, by watching the binding pass the condition when the
  width test is dropped from the judgment, and by watching it pass when the declaration
  is read as a maximum. **The non-contiguous fixture is what makes the second watch able
  to fail,** a declaration of one and two answering alike under both readings, so a
  contiguous fixture would leave that perturbation unwatchable while the test still
  passed. The width is judged before either driver query, per section 3, which is what
  keeps the whole test on a machine with no device.
- Signals are pre-sampler: the entropy of a step matches the distribution
  before sampling, confirmed by watching it collapse when the computation moves
  after the sampler.
- The carrier's acceptance is section 8's identity, read first, on one card and
  on the pair. It is confirmed by watching it fail when a default differs from
  the constant it replaces.
- Every generation samples with what it carried: a capture of the token seam holds
  each `AppendAndGenerate`'s `sampling` and `max_tokens` beside the `model.request`
  the generation answered, and each member matches. Confirmed by watching it fail
  when this crate renders a value it held from admit in place of the carried one.
- No sampling value reaches this crate at admit: an instruction whose map names
  one of the six refuses, naming it. Confirmed by watching the admit succeed when
  the refusal is dropped.
- Each range refuses by name before any append, the session unchanged. Confirmed,
  member by member, by watching the out-of-range value served when its check is
  dropped.
- Where a field is elected, a `top_k` above its depth, or zero, refuses as
  `FieldBelowCutoff` with both numbers, before any append. Confirmed by watching the
  generation served when the check is dropped, and served at zero when zero is
  compared as a count.
- Two generations of one turn carry the same set: a turn with a tool round records
  two requests whose `sampling` blocks differ only in `generation_seed` and `round`
  and whose `max_tokens` match. Confirmed by watching it fail when the loop varies a
  member by the generation's round.
- A re-feed draws under its recorded generation's values: on a recorded run whose
  values differ from the declaration's defaults, the replay's comparison of the
  `sampling` block passes. Confirmed by watching it fail when the replay sends the
  declaration's defaults instead.
- Readout elected but untappable refuses at admit, confirmed by watching the
  load succeed and the first turn fail when the check moves off the admit path.
- The adapter binding amendment's rows (ADP-6) that this crate holds, each watched
  under the perturbation its row names. One path:
  `the_declared_request_is_the_fixtures_request` (`lora_proof.rs`, no device) and
  `the_declared_table_becomes_the_request_member_for_member`. The declaration is the
  caller: `production_admission_carries_the_declared_adapter_into_lora_two`. The
  declaration's claims are checked: `the_declared_claims_are_checked_against_the_pinned_file`
  and `the_adapter_refusal_line_names_the_artifact_and_the_stage`. The capture is
  bounded: `the_serving_capture_keeps_lines_only_inside_the_window` for the window's
  state machine, and on a device
  `the_serving_window_opens_at_the_load_and_closes_at_the_first_session_and_the_release`
  for its three call sites (the load, the first session's context, the release). The
  engine log keeps flowing: `the_serving_capture_forwards_every_line_to_stderr`, but the
  input-tensor lines: `the_serving_capture_keeps_the_input_tensor_lines_off_stderr`.
  The identity is
  recorded: `the_open_measurement_carries_the_adapter_identity_beside_the_base` and
  `every_generation_measurement_leads_with_the_typed_adapter`. The serving binary
  observes, end to end on a device: `the_serving_binary_admits_a_declared_adapter_and_records_it`,
  an explicit accelerator instrument in `lora_proof.rs` that also reads the adapter
  in the Open and generation measurements and the engine's lines on the binary's
  standard error.
- The adapter scale amendment's rows (SCL-6) that this crate holds, each
  perturbation-verified before the code act claims it, the SCL-5 rows guards that name
  the change they would catch. The session's checks: a number with no adapter, `0`
  included, refuses `ScaleWithoutAdapter` on every directive, a number below 0 refuses
  `SamplingOutOfRange` naming `Scale`, `MeasureDelta` reads the named context, makes
  none and refuses past the bound, `Flush` and `Elide` at a scale with no context refuse
  `NoScaleContext`, and `OpenScale` and `CloseScale` open and close a context and refuse
  out of order. One context per scale, with a recording context: two scales make two
  contexts each attached once, scale 0 makes no attach call and -0 reaches the same
  context, a third scale refuses `ScaleCacheBound`, a making that fails at `create`,
  `attach` or `prefix` leaves the load's context generating, an elected column reaches
  a second context, a refill failure closes that context alone, and release closes both
  contexts before the adapter and the model. `null` attaches the declared scale, a test
  that is new, since none asserts the scale that reaches the attach today. Admission of
  an adapted load charges two caches and the headroom twice. A new context's
  capture-window records reach its `model.context`, and nothing judges them. The request
  and the measurement carry the generation's scale, `0` written `0`. On a device: greedy
  output at 0.5 after a generation at the declared scale is bitwise a fresh session's at
  0.5, entropy and surprisal f32 bits included, and a re-feed at the recorded scale
  reproduces its generation bitwise. The guards: every batch `decode_at` builds carries
  sequence 0 alone and the sequence count is set to 1 explicitly, and the two-card run of
  the same binding passes the device test.

**The kernels cross verbatim and their tests cross with them.** The CUDA
kernel set and its build script are carried unchanged, per the operator's
ruling of 2026-08-02 and the carry rule's first door, and the golden fixtures
that compare each kernel against a candle reference come with them, because a
salvaged kernel with its comparison left behind is a kernel this program has
not checked. Their provenance is the survey. **This one is review's by reach
and not by election,** which is the rare case: what the fixtures assert about a
kernel fires when the kernel drifts, and no suite can watch a comparison that
was left behind, a test being unable to detect its own absence. Whether the
comparisons crossed is therefore a fact about the carry that a reader
establishes and a shell-con cannot.

**A carried file may be edited afterwards where the edit is recorded** in
`kernels/PROVENANCE.md`, with its commit, what it changed and the file's hash after it.
The hash at the carry stays beside it.

**Which invariant each claim serves, and why most serve none.** Fourteen `grounds`
edges run from eleven of the eighty-seven: four to
`axiom-contract-is-a-complete-interface`, six to
`axiom-floor-is-vocabulary-behavior-is-socket`, three to
`axiom-harness-integrates-by-the-loop`, and one to `axiom-organ-and-submodule`.
**Three records carry two edges each**, which is the whole of the difference between
the fourteen and the eleven: the two out-of-order refusals, because the contract
states the ordering and the loop is answerable for that ordering holding, and the
floor-link record of section 1.1, which says at its own clause that it carries both
edges. **The test applied is whether the axiom is the reason the claim exists, or
the claim a precondition of the axiom's own stated reason.** Remove the socket
invariant and this crate has no reason to be a process the coordinator loop starts
rather than a library it calls, no reason to carry a truncation obligation attached to a
socket type nobody would have elected, and no reason to refuse a signal-borne
cancel, so those three ground in it. **The two hygiene claims
of section 2 ground in it by the second relation rather than the first**, that invariant
resting possession-as-authentication on no third party reaching a socket with no
address, and a descriptor that crosses an exec or a process that admits an attach each
being such a reach. **The floor-link record is the sixth**, and its edge there is the
plainest of them: the crate links the floor at all because a socket cannot carry
shared vocabulary, which section 1.1 argues where the record sits.
Remove the invariant and the session is still append-only, the registry still
substitutes nothing, and every session parameter still carries a disposition, so those
ground in nothing.
`axiom-join-key-travels-with-the-work` takes nothing from this crate, and the absence is
that invariant's own scope rather than a gap: every directive on the residency seam
belongs to no turn and apex section 5.2 exempts it by name, and on the decode seam,
where the work does belong to a turn, this document asserts nothing about attribution
because that seam's encoding is section 12's open election. The nine claims section 0
names are another Spec's to ground, including the socket election and the envelope bound
the truncation obligation rests on.

**The loop invariant reaches three claims and stops at this crate's interior.** It binds
what crosses between domains and says nothing about what happens inside one, so the
decode submodule's relationship with its own organ, the one service loop over two
channels, and the placement of each family's code are outside it whatever they resemble
one level up. The three claims are on the other side of that line, each being this crate
declining what the coordinator loop orchestrates rather than settling it here, and each
argued at its own clause: the two out-of-order refusals of section 9, where the
mis-ordering is a timing failure the loop is answerable for, and the overflow refusal of
section 4.2, where what a full context means is the operator's loop's to decide. **Two
candidates were weighed and refused.** The envelope's confinement to the lifecycle
channel grounds in the organ axiom, which is the reason it exists, and the loop
invariant adds no second reason to it. The entry check on the descriptor count exists
for the first walk above, a writable handle to the agent's own record sitting inside the
agent's model server, and the discipline it checks is the coordinator loop's at the fork
rather than the loop's at a seam.

**Seventy-eight claims grounding in no invariant is the expected result and not a gap**,
per Document Format section 4, and the ratio is low here for a structural reason
rather than an unfinished one. The bulk of this document is decode mechanics,
sampling, family libraries, kernels, device judgment, residency bookkeeping, and
session monotonicity, and none of that is a question the five invariants ask. Much
of what makes this crate correct is not an invariant question. The one claim a
reader will look for and not find is `spu-nothing-retained-after-the-answer`, this
crate's face of the program's statelessness: the apex states that at section 2, as
what proto-stateful means, and its section 5 declares five invariants that do not
include it. An edge there would point at the nearest heading rather than at a
reason.

**Where the assertion records sit, and which of these bullets another crate
declares.** The records are at the clauses that argue the claims, across
sections 1 through 9 and the classify arm's section 11, rather than gathered
here, per Document Format section 6:
this section sorts by instrument and the arguments are elsewhere, so a block
here would sit apart from the prose that earns it. Four are the exception and
sit at the end of this section, being the claims argued only here: the fork
seam's doctest, the path-taking loader's two pinned shapes, that same claim's
general prohibition, and the kernels' comparisons. Eighty-seven records in
all, the carrier act of 2026-11-12 retiring two that the carried values made
false, the custody act of 2026-09-05 adding the artifact refusal's account and
the definitions act of the same date the closing count's review record,
the elections taking nodes because gate H1 would otherwise leave the largest
decisions in this Spec untraceable. Four of these arrived with the
re-feed act of 2026-08-31 without this count moving, that act's own
oversight, and the column act of 2026-09-01 that recounts here adds three -
the registry, the crossing, and the arrives-or-faults rule the review seat
held it to - and moves one from review to perturbation, the unasked-vector
watch its ground obliged it to buy. **The split this paragraph used to owe, this
section's sorting against the elections outside it, is retired for a count that
needs no reading.** It read thirty-one and twenty-nine against a total of sixty,
was never brought forward, and by 2026-09-15 disagreed with the total three
paragraphs above it: that sixty and the nineteen records it put since sum to
seventy-nine where the crate then carried eighty-nine. It was never recoverable
mechanically either, since which bullet here covers which record is a judgment and
an election is a reading rather than a tag. Where each record is declared is a
fact, and this is the count, each subsection counting to its section: nine in
section 1, seven in section 2, eleven in section 3, eighteen in section 4, nine in
section 5, seven in section 6, ten in section 7, two in section 7.5, three in
section 8, two in section 8.5, three in section 9, four in this section, and two
in section 11. **Sections 0 and 12 declare none and the zero is stated rather
than left out**, section 0 saying what this document is and section 12 holding
the open elections, so those thirteen are every section that declares a record
and the sum is complete rather than right by coincidence.

A divided claim's two halves both count with the sorting, per
Document Format section 3, which is where the absence and width divisions of
the operator's 2026-08-04 election count. Three of that section's are tagged
for review and every other one of them carries a mechanical instrument: the
loader's general prohibition, which is the review half of a split, the pairing
half of section 6's absence claim, divided likewise, and the kernels'
comparisons, which the paragraph above argues. **One bullet
above is a claim another crate argues,** and carries no record here: the floor's
exhaustive wire enums, which `weaver-types-Spec` section 4.2 declares. Eight
more claims this Spec cites and another Spec argues are named where the sections
use them and listed in section 0, and the shape behind all nine is that this
crate holds neither the floor's definitions nor the fork that creates its
channels.

**Thirty-one records carry `review` as of the definitions act of 2026-09-05,
the closing count's record joining the thirty of the column act's recount, and what
has moved off the tag is what needed neither hardware nor seam work, plus
the one watch whose seam arrived.** The five that moved are
the cheap refusals of section 3, the registry's refusal and the width refusal
of section 5, the truncation fault of section 2, and the outbound parse of
section 5, all of them reachable with a fixture and none of them touching a
device. What
remains on prose in the residency half is what reads a driver: the room and reach
conditions of the admission judgment and the release's free-before-answer
ordering. Those reach the driver through a seam a suite could double and this
Spec does not introduce, so they are unbought for the seam rather than for the
watch, and introducing that seam is a larger act than this one. Every `review`
tag in this document states its ground at its own clause, and outside two
cases the ground is that no instrument was bought rather than that none exists.
The two exceptions say so where they sit: the absence of anything laid in for
an operation type that does not exist, and the kernels' comparisons above.
Section 7's unasked-vector watch stood third among them until the column act
built its seam and bought it, as its ground obliged. What tag it carries since
is recorded where that act's changes are, in the paragraph on where the records
sit, and is not restated here.

**The out-of-order refusal is stated and bought on both seams, per section 9,
and this crate's side of the owing is discharged.** `weaver-types-Spec` section
5 owes it to each organ and enforces it nowhere, the gate discharged its one seam
at `weaver-gate-Spec` section 6, and the two bullets above are the residency and
decode seams answering the same demand against two different ordered states. What
made this crate's half the largest of the three is that the gate and the coordinator
loop each state the behaviour and lack only a test, while this document stated it
nowhere, so the act had to write the claim before it could buy one.

```graph
node: spu-eval-callback-pinned-by-doctest
kind: assertion
tag: compile-fail

edge: asserts
from: weaver-spu
to: spu-eval-callback-pinned-by-doctest

node: spu-loader-shapes-pinned-by-doctest
kind: assertion
tag: compile-fail

edge: asserts
from: weaver-spu
to: spu-loader-shapes-pinned-by-doctest

node: spu-no-path-taking-loader
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-no-path-taking-loader

node: spu-kernels-cross-with-their-fixtures
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-kernels-cross-with-their-fixtures
```

## 11. The classify submodule

How charter section 15 is represented: the process, its binary, its channel,
its family, and the exchange's execution. Written against
`weaver-coordinator-spu-classify-contract` and `weaver-types-Spec` sections 2 and
4.5, and everything here restates a charter clause or elects a representation
against one.

**The binary is a second bin target of this crate, `weaver-spu-classify`,
settling charter section 10's cell.** The alternative was one binary under a
role argument, and the named binary wins on the provisioning ground the
worker-binary precedent set: which binary a unit starts is a provisioning
fact stated plainly, and a role flag on the decode binary would let one
mistyped argument stand a decoder where a classifier was meant, refusing
nothing at the point the mistake was made. The bin shares this crate's
library, its family registry, and its admission judgment, which is what
keeps the one-authority claim a fact about the crate rather than about a
process.

**The channel takes the `SOCK_SEQPACKET` election of section 2 unchanged**,
one write one message from the socket type, with the same receive
obligation stated for this seam explicitly: the receive buffer is sized to
the election's 64 kibibyte bound, a read returning with `MSG_TRUNC` set is
a channel fault and never a message, and each side asserts the bound on
its own writes. A frame that would exceed the bound therefore fails at the
send, which on the coordinator loop's side the seat converts into the same absence
every failed ask serves, so the wire bound needs no second refusal name:
the artifact's token bound is judged after tokenization on the process's
side, per the trio's `Oversized`, and the datagram bound before any send
on the asker's. The answer is a label vector whose size is the head's,
nowhere near the bound. The encoding is the
label trio's settled JSON, per `weaver-types-Spec` section 4.5, and unlike
the token seam's it defers nothing: there is no hot path to measure.

**The classify process receives exactly one descriptor, its label seam
end, and section 2's count check holds here at one.** The check stays a
count rather than an identification, per section 2's own reasoning, and a
count above one means the discipline upstream failed and this process is
not the one to continue past it. The decode-carrying process's own count
stays two and this act moves neither.

**The binding rides `spu-instruction` as a `classify` subsection beside `decoder`**, per
`weaver-types-Spec` section 2: the artifact and its device assignment, the same shape at
the smaller size, and the longest text where the operator sets one, handed to the
classify process at its exec per charter section 15.3.
Admission judges the binding against the resolved entry's declared capabilities and the
device's room exactly as the decoder's admission judges its own, the model first per the
charter's ordering, and the readiness emission is the label seam's first message.

**The room is judged before any weight is read onto the card**, by section 3's one
inequality, over the same driver and the same headroom as the decoder's. The need is
three terms:

| Term | Content |
| --- | --- |
| Weights | Every tensor of the file at four bytes an element, since the engine works in 32-bit floats whatever the file holds |
| Rotary tables | Positions times the width of a head, times eight bytes, the two embeddings together |
| Working memory | What one forward pass over the longest text holds at once |

For a text of n tokens the working memory is four bytes times the larger of two sums,
and three masks of n times n are in each. The attention adds five tables of heads times
n times n and twelve rows of n times the hidden width. The feed-forward part adds n
times six hidden widths and five intermediate ones. **It grows with the square of the
text's length**: with 12 heads by 768 it is 0.3 GiB at 1024 tokens, 1.1 GiB at 2048 and
16 GiB at 8192. The number of layers does not enter, since a layer's tables are freed
before the next one's. The count is taken from the pinned engine's code and held to it
by `the_count_covers_the_engines_forward_pass`, which counts the live memory of a pass
on the processor. What a card's allocator adds is not measured, and the headroom stands
for it.

**The longest text is the declaration's `max-tokens`, on the operator's approval of
2026-12-30, and the model's own limit where the declaration has none.** The room is
judged for it, and a longer text answers `Oversized` with it as the bound. A
`max-tokens` above the model's own limit refuses the load, naming both, rather than
being lowered in silence. **Too little room refuses the load**, and the reason names the
device, the length, the bytes needed, the bytes free and the card's whole. It stands on
the record in the classifier's turnless `fault` and in the worker's log. The load's own
answer stays `no_residency` (`weaver-coordinator-Spec` section 6).

**The first classify family is `modernbert`, and it enters a table of its own beside
section 5's registry, `modernbert::CLASSIFY_FAMILIES`, keyed by architecture and
selected by `select_classify`.** Charter section 14 has the operation an entry's models
serve be the table the entry sits in: a decode admission selects among the registry's
entries, by architecture and the marker set as before, and a classify admission selects
among the classify table's, so neither operation's candidates shadow the other's. The
template joins the key only where an entry renders one, per the template-joins-the-key
ruling, and a classify entry renders none, so its key is the architecture and the
operation alone. The decoder's selection behavior does not move. `modernbert` serves
classify and nothing else, renders no template, and reads its head from the artifact's
own declaration, the label names being the artifact's `id2label` in index order, which
is the head defining its labels the charter requires. The scores are the head's softmax,
which the engine's own forward ends in and this crate applies no second time, finite by
construction over finite logits, one per label. Where the logits arrive non-finite the
exchange faults rather than answers, per the trio's finiteness rule. The forward is the
fork's `ModernBertForSequenceClassification`, and the tokenizer walks the same
artifact-sidecar path the native decode path walks.

**Statelessness is structural.** The process holds the admitted artifact
and no session type: each exchange tokenizes, forwards, and answers from
its own stack, nothing written that outlives the answer, which is what the
contract's identical-asks conformance watches from outside.

```graph
node: spu-classify-answer-is-the-head
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-classify-answer-is-the-head

node: spu-classify-stateless
kind: assertion
tag: review

edge: asserts
from: weaver-spu
to: spu-classify-stateless
```

## 12. Open elections

Each names what settles it, and none is this Spec's to settle alone.

- **The token seam's encoding.** The hot-path measurement the charter and both
  floor documents defer to, per `weaver-types-Spec` section 4's boundary rule.
  Taken against real decode traffic, which this crate's own first
  demonstration produces.
- **The diagnostic answer's efficient framing.** Section 7 puts the column
  message on the wire in `weaver-types-Spec` section 4.4's provisional bare
  JSON, and what stays open is the framing worth shipping at the column's
  volume. It is settled by the same act that settles the token seam's
  encoding above, measured against the consumer draining it rather than
  elected blind - the reader being downstream of the sink rather than a party
  to any delivery contract, per `weaver-analysis-PRD` section 3.
- **The headroom figure.** Charter section 9's staged item, a construction
  parameter until a measurement on a real artifact against a real device
  replaces it.
- **The second context's compute and output buffers.** An adapted load's admission
  adds the headroom a second time as their stand-in (section 3), and no compute-buffer
  estimate is made. The stand-in is to be checked against measured numbers in a later
  act.
- **Not open: the adapter scale amendment's cells**, settled by the planning seat on
  2026-12-15 (SCL-8) and written where each applies: the bound of two contexts per
  session, none dropped (section 4.2), the declared scale opening at load as one side,
  0 of either sign as the base model with no adapter attached and a negative scale
  refused, per call and in the declaration (section 8), cuts and fullness by scale
  (sections 4.4 and 4.5), a new context holding the identity prefix alone, the loop's
  choice of scale its own, a save point recording nothing of it, and the interim replay
  refusing no adapted record, every interim outcome on one unjudged on scale.
  WeaverAnalysis's derivation of the new records is outside the amendment, sequenced
  later.
- **The session capacity figure, and the per-turn generation ceiling.** Both
  carry a `Disposition` per section 4.2, so what is open is the compiled value
  a deployment freezes rather than the route. What settles the capacity is a
  measurement of what a device holds at a quantization, which is the cache cost
  per resident token against the room left once the weights are resident, and
  the artifact's declared window bounds the answer without being it. The
  ceiling settles against what a turn is allowed to spend before the backstop
  fires, which is a judgement rather than a measurement.
- **Which session parameters this binary leaves tunable.** The election is the
  builder's per charter section 13.8 and it is a deployment's question rather
  than this Spec's, the way the family set is. What this Spec fixes is that
  every session parameter carries an election and none defaults, not which way
  any deployment casts it.
- **The dispositions' retirement for the carried set, and the ceiling's split.**
  Both are the operator's to rule on (section 8). A production lock, if the
  operator asks for one, takes the shape section 8 states.
- **How a turn's budget splits across its tool rounds.** Each generation is bounded
  by its own `max_tokens` (section 8). A turn-wide budget would be the loop's, and
  nothing is built for it.
- **What a later act that varies the values within a run moves.** In this act every
  generation of a run carries the declaration's defaults, and the bound is the
  ceiling. Two readers rest on that. `weaver-analysis-web-contract` section 2 treats a
  run whose generations disagree on the declared sampling members as a defect.
  `weaver-analysis-Spec` section 3 derives a replay's ceiling from a request's
  `stop.max_tokens`. An act that lets the world or a loop vary a value, or send a
  bound below the ceiling, moves both and reaches every party to them.
- **Whether the artifact's declared shape is verified against its tensor
  data.** Charter section 9's second staged item, priced by what the check
  costs on the admit path.
- **The family set this binary carries.** Which families ship is a
  deployment's question rather than this Spec's, and the registry of section 5
  is what makes the answer a list rather than a rewrite.
- **Typing Granite's parameter values by the offered schema.** Section 5.1 recovers
  every value as a string, the parse seeing no schema. What settles it is a tool that
  takes a value that is not a string, and the act that answers it brings the schemas
  to the parse.
- **Where Granite's offered tools are rendered.** Section 5.1 names the limit: the
  template writes them into its system turn and SPU-RENDER carries them in a trailing
  user turn, so the seated prompt carries the template's instruction. Rendering the
  block where the template puts it changes what the open carries, and is the
  operator's ruling.
- **Shard widths beyond two.** The salvaged path is a two-device
  implementation and the capability declaration is what a wider one would
  change, so an N-way forward and its all-reduce are work this program does
  rather than salvage it inherits, entered when a deployment needs a model
  wider than a pair.
- **The executor.** Deferred with `weaver-traits-Spec` section 6's
  measurement, and this crate is where the latency it would buy or cost is
  measurable.
- **The elision's rollback-assisted path.** Section 4.5 elects the re-establish-whole
  mechanism for entries of either flush and prices the elision at a prefill of the
  survivors. For an entry whose flush truncates the primitive for a cheaper path exists,
  truncate to the span's start and re-decode the tail alone. What settles it is a
  deployment whose elision spans sit late in long sessions, where the tail refill is the
  difference that matters, and the election is priced against the second instrument the
  per-entry divergence would then need.
- **The satellite types.** `Disposition<T>`'s companion accessor shape,
  `ChannelFault`'s spelling against the two identical enums in the Specs of
  the coordinator loop and the gate, the family surface's trait name, and the backend
  seam's. Choices with no cross-crate consequence, listed so what this Spec leaves to a
  builder is complete rather than implied.
