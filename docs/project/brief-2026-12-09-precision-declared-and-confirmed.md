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
  the declaration names. No Spec carries a precision rule.
- **The decode binding declares its base.** `ModelBinding` gains two members on the
  decode binding: `sha256`, the base file's SHA-256 as Hugging Face publishes it (a list
  in split order where the base is split), and `file-type`, the precision the operator
  chose, from a closed list (`bf16`, `f16`, `q8_0`) mapped to the GGUF
  `general.file_type` value (`weaver-types-Spec` section 2).
- **Every admission confirms both.** The SPU compares the declared `file-type` with the
  header's `general.file_type` at the header read, and the declared `sha256` with each
  file's SHA-256, taken in the pass the weights hash reads, before any device is
  taken (`weaver-spu-Spec` section 3, `weaver-spu-PRD` section 4.1). Either mismatch
  refuses `ArtifactUnreadable`. The confirm runs under the agent's identity, because
  `weaver-admin-PRD` section 4.3 (the operator's ruling of 2026-09-05 on #456) keeps
  every judgment of the model artifact with the SPU and out of admin, whose look runs as
  root. So the confirm holds at the first load after a pairing and at every load after
  it.
- **Admin judges the two members' shape alone** (`weaver-admin-Spec` section 4), and the
  SPU's contract carries them opaque (`weaver-harness-spu-contract`).

## What this act does not change

- Any agent's precision. The first agent stays at 16 bits.
- The archive of the 16-bit material. It does not run.
- The classify binding. It is safetensors on the native engine, with no
  `general.file_type`, so the two members refuse there until the classify act states
  their native spelling.
- The SPU's weights hash, which stays BLAKE3 over the artifact's bytes and stays the
  record's identity.
- `validate`, which still opens no model file. A confirm at pairing that stands no load
  would need the SPU's check run under the agent's identity from `validate`, a process
  `validate` does not start today. That is left to the operator's word.
- The code. The parser, the SPU, `create-agent.sh`, the runbooks' declaration examples
  and the declaration fixtures change in the code act that follows, since a runbook that
  showed members the parser refuses today would stop working.
- The operator contract. No ask is added for the confirm.
