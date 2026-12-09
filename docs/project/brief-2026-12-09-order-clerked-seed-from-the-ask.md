# Brief: the seed comes from the loop's ask, and state clerks its write order

Act of 2026-12-09, one pull request into `main`, documents only, on the operator's ruling
of 2026-12-09, points 3 and 4.

The operator's ruling of 2026-12-09, point 4:

> "Derive the generation number from the loop's ask, not from arrival order. ... That puts
> timing into the seed, so running the same loop twice can sample differently even though
> replay from the trace stays exact. Key the number to the loop's own identity for each
> ask instead, so the seed is a function of declared material and the loop's request
> alone. Under greedy decoding this changes nothing today. It matters as soon as sampling
> returns, and it costs nothing to fix now."

And point 3, its last part:

> "State records the order it admits writes in, as a sequence the trace can replay, even
> while only one writer exists. Whether one task sees another's writes is the loop's
> policy. The primitive only clerks the order that timing produced, the same way the
> trace records batch membership, and replay reads it back instead of rerunning the race."

## What this act makes true

- **A generation's seed is keyed to the loop's ask.** The derived seed becomes a function
  of the declared seed, the turn, the decode ask's `tag` and the generation's `round`
  within that decode (`weaver-spu-Spec` section 8.5, the second rule, with its test
  vectors). Once the code act that follows lands, the SPU stops counting generations in
  the order they reach it, so the harness's and the SPU's timing leave the seed. Until
  then the SPU derives it from its count of the generations in the turn. What remains is the loop's choice of
  tag: the board client numbers its tags in its send order, which follows the wire file
  and the order its returns arrive in, and a board that names a tag from the call is
  left open (`weaver-harness-loop-contract` section 7).
- **The generate directive carries the key.** `AppendAndGenerate` carries `draw`, the tag
  and the round, which the harness sets from the ask it serves (`weaver-types-Spec`
  section 4.4, `weaver-harness-spu-decode-contract`). The decode port takes the ask's tag
  (`Ports::decode(tag, delta, sampling, adapter)`, `weaver-harness-Spec` section 6, the
  loop contract's row 7 and invariant 8). Loop 0's wind-down, which no loop asks, carries
  no tag and derives as tag 0, alone in its own turn. A tag used twice in a pass is
  already a break, so no two decodes of a pass share a key.
- **The sampler's mechanism names move.** `gguf-sampler-3` and `native-sampler-2` name
  the second rule (`weaver-spu-Spec` sections 3.1.3 and 3.1.5).
- **The record names the rule.** The request's `sampling` block carries `seed_rule`,
  `tag` and `round`. A block with no `seed_rule` was drawn under the first rule, the
  ordinal counted by the SPU, so a re-feed of an older record derives as it was drawn.
- **State clerks the order it lands writes in.** The `event` table's `id` is named the
  landing ordinal (`weaver-state-Spec` section 3). Among the rows held at any moment its
  order is landing order. It orders and does not name, since a deleted top row's number
  can be given again and a restore returns to its image's numbers, so a write is named by
  its `run` and `sequence`. The table does not change, so no save point's schema moves.
- **A read names the write it answered.** The `read` answer gains `written`: the run and
  sequence of the chosen `state.write` and its landing ordinal
  (`weaver-harness-state-contract` section 2). The read port carries it up, and the relay
  records it on the read's `loop.ask` (`weaver-trace-Spec` sections 2 and 3) and leaves it
  off the return, so the loop's return does not change (`weaver-harness-loop-contract`
  section 2.2).
- **The analysis-web contract and the analysis Spec exempt the key.** The reader takes
  `tag` and `round`, like the derived seed, as per-generation facts. This repository's
  copies of `weaver-analysis-web-contract` and `weaver-analysis-Spec` are the ones
  changed. WeaverAnalysis's copies and WeaverWeb's reader are not, and are asks of those
  repositories through the Planner.
- **A refused generation's key is recorded.** The refusal record's
  `TokenAsk::AppendAndGenerate` carries `draw`, since a refused generation writes no
  request (`weaver-types-Spec` section 4.4).

## What this act does not change

- Whether one task sees another's writes. That is the loop's policy, and the newest-write
  rule stays as it is.
- The number of writers. One writer remains, and its order is now recorded.
- The loop seam's version. The loop reads the same return.
- The serial discipline inside a residency, any batching text, the lane rule and the
  turn rules.
- The state member's schema.
- The code. The SPU's derivation and its vectors' test, the harness's directive and
  port, the member's answer and the relay's record change in the code act that follows.
