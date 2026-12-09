# Brief: precision is declared with the model, and confirmed

Act of 2026-12-09, one pull request into `main`, documents only, on the operator's rulings
of 2026-12-08 and 2026-12-09.

The operator's word of 2026-12-08, on the ruling of 2026-11-08 that "a quantized base is a
different model":

> "that ruling was about our initial testing to make sure everything works. ... But that
> is an operator concern. It doesn't have anything to do with Weaver Agent or Weaver Tools
> itself. It's just an option we're choosing, and as long as we have reproducible output
> in our system, that's all that really matters."

The operator's rulings of 2026-12-09, points 5 and 6:

> "From here on, precision is declared with the model, the way the model's name already
> states it. An operator may build an agent on any model family WeaverTools supports, at
> any quantization WeaverTools supports."

> "Confirm the quant at pairing. The download checks the file's SHA against Hugging Face
> once, but storage can change after that. When the agent is paired, the confirm step
> should do two checks. It re-hashes the model file against a digest recorded in the
> binding. It also reads the file's general.file_type and compares it with the precision
> the declaration states, refusing the pairing on either mismatch. ... So the binding
> gains a sha256 for the base and an explicit expected file type, so the check compares
> data, not a filename."

The operator's ruling of 2026-12-09 at 05:30 UTC, on where the confirm runs, choosing
among the options the act's first draft left open:

> "admin-con checks at pairing as root, with a new ask, overriding the #456 rule for
> this one check"

And the operator's word of the same night, on the order of the work:

> "for now we keep everything FP16 and once we have that working we will look at creating
> a Q8 version of the same agent."

So no agent moves to another precision in this act. Every declaration example it writes
is at 16 bits.

## What this act makes true

- **The 2026-11-08 line is scoped to the proofs.**
  `weaver-spu-lora-loading-Spec-amendment` section 1 keeps the proofs' bf16 base as
  history. It says that precision is the operator's choice from here on, declared with
  the model, and that the suite's requirement is reproducible output under the precision
  the declaration names. No Spec carries a rule about which precision an operator may
  choose. What an engine can serve stays its capability.
- **The decode binding declares its base.** `ModelBinding` gains two members, required on
  the serving decode binding and optional on the diagnostic one, which WeaverAnalysis
  derives from a record that carries no SHA-256 (`weaver-types-Spec` section 2):
  - `sha256`, the SHA-256 of the artifact's bytes: one digest where the artifact is one
    file, a directory holding one file included, and a list, one per file, where it is
    several, a split or a directory of several files.
  - `file-type`, the precision the operator chose, from a closed list (`bf16`, `f16`,
    `q8_0`), mapped to the GGUF `general.file_type` value. On safetensors, which the
    native engine serves in BF16, `bf16` is the one name.
- **The pairing confirms both, as root.** Admin gains a root line, `check-model`, which
  admin-con reaches by a new version 5 ask, `check_model` (`weaver-admin-operator-contract`
  section 8.13, `weaver-admin-Spec` sections 2 to 4). It reads the declaration, compares
  the declared `file-type` with the precision the header states, then each file's
  SHA-256 with the declared `sha256`. Either mismatch, or a digest of the wrong shape for
  the artifact, refuses `ModelMismatch` naming the check (`weaver-types-Spec` section 4).
  The console asks it at the pairing's confirm, once the model's pull has landed and the
  declaration names it, before the first load. The pairing goes on only on
  `ModelChecked`, and every other answer refuses it.
- **The check is bounded to the artifact.** It answers only while the agent is down, as
  `seed` does, so its minutes-long read never holds the lock against an unload. It takes
  the parse alone, not the inventory. It reads beneath one models root alone, the model
  mount or the stack's `<prefix>/models`, every file and directory opened beneath a
  descriptor held on that root and judged a regular file before any read, so no link and
  no account that writes beneath the root leads the root read off it. It refuses a file
  the agent's own account owns or can write. It selects containers as the SPU's
  resolution does, reads a header to 100,000,000 bytes at most, and refuses its own
  `ModelUnread` where a file cannot be read as root or lies off both roots.
- **The STE100 instruction's binding refuses the members.** Its artifact is a manifest
  file that `model-artifact-sha256` already digests, checked at SPU admission.
- **The override is one check's.** `weaver-admin-PRD` section 4.3 says so, citing the
  ruling over the #456 ruling of 2026-09-05. The rest of #456 stands: the inventory,
  `validate` and the load open no model file, and no other root read is added.
- **The #456 gap is this check's known limit.** A check passed as root does not prove
  that the agent's own account can read the file. No second check closes it, since the
  operator did not choose both. The check also holds at pairing alone, as its reads
  found the artifact: last, every path it resolved (the artifact, each walked directory,
  each file, every shard and link target) resolves again to the object it opened, by
  `st_dev` and `st_ino`, else `ModelUnread`, so the answer is about the objects each
  path named at its final resolution. A writer other than the console can still change a
  path after that, and the check does not see it or close this limit. From the end of
  its pull until the first load the console changes nothing along any path the check
  resolves, by writing, renaming, linking or removing, which keeps the console from
  causing such a change. Bytes rewritten in place after a file's digest leave its entry
  and its inode as they were, so they are past the check as well. The BLAKE3 weights
  hash each load records names the bytes that load hashed, before it reads them through
  the same descriptor. The check records SHA-256 alone, so the record does not by itself
  show a change after the check, and a reader sees one only by comparing the recorded
  hash with one taken over the bytes the check confirmed.
- **The SPU carries the members unjudged**, and admission adds no check
  (`weaver-spu-Spec` section 3, `weaver-harness-spu-contract` section 7). Admin's parse
  judges their shape (`weaver-admin-Spec` section 4).
- **An earlier serving declaration refuses**, on the operator's ruling of 2026-10-08 that
  no old layout is carried forward, and takes the members by `sudoedit`. A load that
  restores a save point reads the current declaration, so the edit serves it too. Only a
  save point that binds its own declaration, as the state-management foundation's format
  does, keeps an earlier one, and its holdings are rebuilt from the trace.

## What this act does not change

- Any agent's precision. The first agent stays at 16 bits.
- The archive of the 16-bit material. It does not run.
- The classify binding. It carries neither member until the classify act decides whether
  it is confirmed the same way.
- The SPU's weights hash, which stays BLAKE3 over the artifact's bytes and stays the
  record's identity.
- `validate` and the load's inventory, which still open no model file.
- The SPU's admission. It adds no check for the two members.
- The code. The parser, admin's `check-model` line and the service's version 5,
  `create-agent.sh`'s sudo rule, the runbooks' declaration examples and the declaration
  fixtures change in the code act that follows, since a runbook that showed members the
  parser refuses today would stop working.
