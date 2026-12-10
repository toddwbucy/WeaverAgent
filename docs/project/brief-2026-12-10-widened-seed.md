# Brief: the widened seed, the Spec act (Prepare state)

Act of 2026-12-10, one documents-only pull request into `main`, on the operator's
rulings of 2026-12-10: an agent's path is pairing, then Prepare state, then the loop, and
at 18:53 UTC, on the hub, "fill the store as it is now, with seed widened to carry named
entries", whose design reads "Admin's seed writes each entry as a write event in its one
run and publishes the save point" (hub choice c-mxhwirb2-2, report
2026-12-10-prepare-state-design-draft). The planning seat accepted this act's plan on
2026-12-10 with its four points.

## What this act makes true, in the documents

- **`seed` takes named entries beside the prompt** (`weaver-admin-Spec` section 4). One
  frame on standard input carries the prompt and up to 32 entries, each a key of 1 to
  255 bytes and a JSON value under the loop contract's write grammar, at most 61440
  bytes of spelling, no key named twice, the frame at most 262144 bytes. The prompt is
  required and non-empty and keeps its bound of 32768 bytes escaped. An entry with no
  value, or `null` as its value, refuses the frame.
- **The entries reach the harness in a sealed memfd** (`weaver-admin-harness-contract`
  section 3). The enter carries the prompt as today, and names the entries' digest and
  count. It cannot carry the entries themselves, since it fits one coordination envelope
  of 64 KiB and the prompt takes up to half of it.
- **The `Seeding` run writes each entry as a turnless `state.write`** (`weaver-harness-Spec`
  section 6.1, `weaver-trace-Spec` section 3), after its turnless `message.system` and in
  the entries' order. The harness authors them, and after each it reads the key back
  from the member and requires the value written, which drains the tee's socket between
  writes and confirms each landing before the save point. A miss refuses the enter, and
  the seeding run publishes no save point, though save points a seed from S0d first
  recovered stand. No turn is opened, and no new trace kind is added: a turnless
  `state.write` stands only in a `Seeding` run, which is how the record marks it.
- **A seed replaces all of state.** The `Seeding` run restores no save point, so the next
  load holds the seed's prompt and entries alone. Whatever a loop wrote since the last
  seed is gone from the next load, and stays in the trace. An entry is removed by seeding
  without it.
- **The service speaks version 6** (`weaver-admin-operator-contract` section 8): the ask
  `seed_state`, a verb ask by the same root line `seed <agent>`, so the grants stay
  sixteen. `install_prompt` is unchanged.
- **The answer is `StateSeeded`** (`weaver-types-Spec` section 4): the prompt's sha256 and
  bytes, the save point, and each entry's key, the sha256 of its value's spelling and
  its byte count, in write order.
- **The seed's manifest line names its entries**, `{"count":N,"sha256":"<hex>"}`, on the
  `Seeding` run's line alone (`weaver-admin-Spec` section 6), except where that save point
  is published as recovered: no report names its entries then, and the line carries no
  `entries` member (`weaver-admin-Spec` section 4).

## What this act does not change

- The store's schema, the save point's stamp, and the dormant ADMIN-SEED module, whose
  disagreement with the replace rule #734 still records.
- `install_prompt`, the prompt's bound, and the preload door, which carries a seed's
  write as it carries a loop's.
- The trace's kind count, and the `save_points` answer.
- Any code: the code act follows this one's merge.
