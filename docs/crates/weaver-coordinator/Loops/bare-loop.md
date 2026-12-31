# Bare loop

**Status:** MERGED.

**Version:** 0.1, 2026-12-22
**Document ID:** `bare-loop`
**Parent:** `weaver-coordinator-PRD`
**Wire file:** `loop-runner/library/bare.py`
**Test:** `crates/weaver-coordinator/tests/recorded_loops.rs`,
`the_bare_loop_flushes_to_empty_and_decodes_the_request_once`

## 1. Purpose and limits

**1.01. Purpose.** The bare loop is the agent's own path with nothing added. It uses
the gate, the worker, the loop relay, the decode seam, the model organ and the trace.
It does not use state, recall, tools or a prompt of its own. It gives the baseline that
every other loop is compared against: one request in, one generation out, from the
identity prefix alone, which is empty only where nothing is seated. That its prompt is
a stock server's for the same request is measured for the Granite family alone (2.04),
and is not claimed for any other family.

**1.02. Limits.** The loop reads and writes no state, sends no `recall`, `shape`,
`fullness`, `read`, `write` or `query`, and calls no tool. It sends no sampling, adapter
or scale, so every decode uses the load's sampling and adapter at the declared scale.
It sends one decode per pass and never retries. On an agent whose model has tools, the
tool rounds run inside that decode, unseen by the loop
(`weaver-coordinator-loop-contract`
section 2.3).

**1.03. Where it is laid.** No install lays it. It is in the loop library
(`weaver-coordinator-loop-contract` section 8). An operator lays it as a wire file through
admin's `install-loop` (`weaver-admin-Spec` section 4).

## 2. The pass

**2.01. Order.** Each pass sends these asks, in this order:

1. `seated`.
2. `flush` with `keep` 0 and `scale` `null`.
3. One decode through `board.turn`. The pass then ends with that decode as its reply,
   or with no reply where the decode halted.

**2.02. The flush.** `keep` 0 cuts the context back to its identity prefix, which is
the seated prompt, or nothing where no prompt is seated (`weaver-coordinator-Spec` section
6.1: an agent not yet seeded opens with no prefix). The loop refuses the pass, with
the frame `refuse`, where:

- the flush answers `null` (refused, broken, or the pass halted);
- its `resident_after` is more than its `resident_before`, which no cut gives;
- nothing is seated and `resident_after` is not 0; or
- a prompt is seated and `resident_after` is 0, the prefix gone.

The turn closes stopped by the loop. **One case the loop cannot judge:** under a seated
prompt, a cut that leaves the context as it was looks like a first pass, whose context
holds the prefix alone. A loop holds nothing between passes
(`weaver-coordinator-loop-contract` section 7), so it cannot compare the prefix's length
with an earlier pass's. There the SPU's confirmation is the word, the SPU being the one
authority on both counts (`weaver-coordinator-Spec` section 6, the context ports). With
nothing seated, the check above is complete.

**2.03. The delta.** Each message has one text block.

- Where a prompt is seated: one message, role `user`, its text the turn's text
  unchanged.
- Where nothing is seated: first a message of role `system` with empty text, then the
  `user` message above.

**2.04. Why the empty system message.** The Granite template writes an empty system
turn when the conversation has no system message
(`crates/weaver-spu/src/family/granite.rs`, the departures it names). The model organ's
renderer writes only the turns the messages carry. So for Granite the empty system
message makes the rendered prompt the template's own, and a reply can be compared with
one from a stock server given the same request.
`crates/weaver-spu/tests/granite_codebench.rs` measures that, prompt by prompt, for
a coding baseline's prompts. Where a prompt is seated, its turn is the system turn, and
the loop adds none.

**The loop sends the empty system message for every family, and the match is not
claimed for any other.** Templates differ where no system message is given. Some write
a default system text of their own, some write no system turn, and some fold a system
message into the first user turn. For such a family the bare loop's prompt can differ
from a stock server's, and a comparison with one must first measure the two renderings,
as the Granite render check does.

## 3. What it shows

**3.01. A baseline.** The loop holds every turn to the same start: the identity prefix
alone. Two runs of the same requests on the same load therefore ask the model organ the
same thing, turn by turn, in any order.

**3.02. The record.** Each pass authors `flush`, the decode's events and `turn.closed`,
as `weaver-coordinator-loop-contract` section 2.2 gives them. The flush event's counts show
that each turn started from the identity prefix alone: 0 resident tokens where nothing
is seated, and the prefix's length where a prompt is (`[1200, 340]` in the recorded
pass leaves 340).
