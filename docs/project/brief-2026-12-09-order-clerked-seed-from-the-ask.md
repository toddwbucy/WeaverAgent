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
  vectors). The SPU stops counting generations in the order they reach it.
- **The generate directive carries the key.** `AppendAndGenerate` carries `draw`, the tag
  and the round, which the harness sets from the ask it serves (`weaver-types-Spec`
  section 4.4, `weaver-harness-spu-decode-contract`). Loop 0's wind-down, which no loop
  asks, carries no tag and derives as tag 0, alone in its own turn.
- **The record names the rule.** The request's `sampling` block carries `seed_rule`,
  `tag` and `round`. A block with no `seed_rule` was drawn under the first rule, the
  ordinal counted by the SPU, so a re-feed of an older record derives as it was drawn.
- **State clerks the order it lands writes in.** The `event` table's `id` becomes
  `AUTOINCREMENT`, so the landing ordinal is never given twice, and the image carries its
  high mark across save points (`weaver-state-Spec` section 3).
- **A read names the write it answered.** The `read` answer gains `written`: the run and
  sequence of the chosen `state.write` and its landing ordinal
  (`weaver-harness-state-contract` section 2). The harness records it on the read's
  `loop.ask` (`weaver-trace-Spec` section 3), and the loop's return does not change
  (`weaver-harness-loop-contract` section 2.2).

## What this act does not change

- Whether one task sees another's writes. That is the loop's policy, and the newest-write
  rule stays as it is.
- The number of writers. One writer remains, and its order is now recorded.
- The loop seam's version. The loop reads the same return.
- The serial discipline inside a residency, any batching text, the lane rule and the
  turn rules.
- The code. The SPU's derivation and its vectors' test, the harness's directive, the
  member's schema and the relay's record change in the code act that follows.
