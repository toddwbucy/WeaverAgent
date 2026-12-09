# Brief: the serial rules bind one residency, not the agent

Act of 2026-12-09, one pull request into `main`, documents only, on the operator's ruling
of 2026-12-09:

> "Serial rules are per residency. SPU Spec section 2 ("The service is serial per
> channel ... Nothing here is concurrent in this pass") and the decode contract ("One
> generation in flight, enforced by refusal rather than queueing") should each say they
> apply to one residency, not to the agent. PRD section 8's exclusion of continuous
> batching gets the same scoping. As quoted, these texts read as agent-wide, and that
> reading would forbid an agent with two residencies even when each one runs strictly
> serial. The serial discipline inside a residency stays exactly as it is. Batching
> inside a residency remains a separate later ruling."

The ruling is the first of six the operator gave the same day under one principle:
nothing in a Spec or the application names two copies or any other arrangement, and the
primitives stop assuming one residency, one writer and one stream. This act carries the
first ruling and the wording that states a serial rule as the agent's shape. The other
five arrive in their own acts.

## What this act makes true

- **`weaver-spu-PRD` section 8** scopes its exclusion of throughput machinery to one
  residency. An agent that holds more than one residency, each one strictly serial, is
  not what it excludes.
- **`weaver-spu-Spec` section 2** says that its serial rules bind one residency, not the
  agent. Sections 1.1 and 9 say the same of the service and of the generation rule.
- **`weaver-harness-spu-decode-contract`** sections 3, 4 and 8 say that one generation
  in flight is a rule per residency.
- **`weaver-harness-spu-classify-contract`** section 3,
  **`weaver-spu-lora-loading-Spec-amendment`** section 4 and **`weaver-harness-Spec`**
  section 2.4 say the same of their serial rules.

Each changed passage cites the ruling by its words.

## What this act does not change

- The serial discipline inside a residency. Every edit adds a scoping sentence after a
  rule and removes or alters no word of it.
- Any batching text. Batching inside a residency stays excluded until its own ruling.
- Any wire, record, grammar or lane rule, and any code.
- The rules that serialize turns, which are the gate's and not a residency's.
- Whether a residency holds one decode session or more. That is the open lane rule, and
  the session clauses stay as written.
