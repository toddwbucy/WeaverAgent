# Brief: the widened seed's code act (2026-12-11)

The code for the widened seed, whose text merged in #758 on 2026-12-10 (Prepare state, the
operator's ruling of 2026-12-10, hub choice c-mxhwirb2-2). It builds what #758's Implements
table owes in code. It also builds the state half of #751's code act, the operator's ruling
of 2026-12-09 that "State records the order it admits writes in", because the seed's
read-back requires the member's `written` (`weaver-harness-Spec` section 6.1).

## What this act makes true

- **A seed carries named entries beside the prompt.** `weaver-admin seed <agent>` reads the
  state form, `{"length":N,"sha256":"<hex>","form":"state"}` with `N` up to 262144, whose
  bytes are `{"prompt":...,"entries":[{"key":...,"value":...},...]}`. It judges the object,
  the prompt and every entry before any lock: at most 32 entries, a key of 1 to 255 bytes,
  a value under the loop's write grammar and at most 61440 bytes spelled, no key twice, no
  `null` value. A refusal names `entries` (`weaver-admin-Spec` section 4).
- **The entries cross as a sealed memfd.** Admin writes their canonical form into a memfd,
  seals it against write, growth, shrink and further seals, and hands it as the `Seeding`
  enter's third `SCM_RIGHTS` descriptor. The enter names its digest and count
  (`weaver-admin-harness-contract` section 3).
- **The harness writes each entry and reads it back.** It judges the memfd before `load`.
  After the prompt's turnless `message.system`, it authors one turnless `state.write` per
  entry and reads the key back before the next. The read must answer the value as written,
  and `written` naming this run and that write's sequence. `Ready` comes only after the
  last read (`weaver-harness-Spec` section 6.1, with its state table).
- **The recorder admits a turnless write in a `Seeding` run alone.** `Recorder::receive`
  takes `TurnlessWrites`: `Admitted` under the `Seeding` binding and `Refused` under every
  other (`weaver-trace-Spec` sections 3 and 5).
- **The seed answers `StateSeeded`, and the manifest names the entries.** The answer names
  each entry's key, the sha256 of its value's spelling, and that spelling's bytes. The
  report's and the manifest line's `entries` give their count and digest. `admin.log`'s
  `seed` line names them too (`weaver-types-Spec` section 4, `weaver-admin-Spec` sections 4
  and 6).
- **Admin-con reaches it by `seed_state`, service version 6** (`weaver-admin-operator-contract`
  section 8.14). The sixteen grants stay as they are. The service transcript gains its
  version 6 lines.
- **One write grammar, in the floor.** The strict parse, the key rule, the written value's
  judgment and spelling, and the canonical form of a seed's entries become pure functions in
  `weaver-types`. The relay and admin both call them (`weaver-types-Spec` section 4 gains
  the sentence).
- **A read names the write it answered (#751's state half).** The member answers `read` with
  `written {run, sequence, landed}`. The harness's read port carries it, and the relay
  records it on the read's `loop.ask` and leaves it off the loop's return
  (`weaver-harness-state-contract` section 2, `weaver-state-Spec` section 3).
- **The restore-equals-rebuild instrument covers the lineage chain.** It gains three
  perturbations: a run before a seed's `load`, a refused seed's run, and the record between
  a restored save point's position and the load that named it. It also gains the owed
  `written` instrument (`weaver-state-Spec` section 5).

## The children

All four are drafts against this act's base, stacked in this order:

1. **C1, the floor and the recorder.** In `weaver-types`: `SeedEntries`, `SeededEntry`,
   `StateSeeded`, `PromptInput::Entries`, `Seeding.entries`, `SavePointReport.entries` and
   the write grammar, which the relay calls in place of its own copy. In `weaver-trace`:
   `TurnlessWrites` and the turn rule's exception.
2. **C2, the state member and `written`.** The member answers `written`, the harness's read
   port carries it, and the relay records it on the read's `loop.ask`, so no read answers
   nothing between children. It gains the `written` instrument and the three off-chain
   perturbations.
3. **C3, the harness.** It receives and judges the memfd, writes the entries and reads them
   back, and reports `entries`.
4. **C4, admin and the service.** It reads and judges the state form, seals and hands the
   memfd, answers `StateSeeded`, writes the manifest line's and `admin.log`'s `entries`,
   adds `seed_state` at version 6, and regenerates the transcript.

## The measurement

The seed's time is measured through the real harness and the real state member in the
composition test under `unshare --map-root-user`, once with a 32-entry seed at the frame
bound and once with a small one. That leaves out admin's process start and locks. The
planning seat takes a real agent's time on clone VM 509 once a carry set carries this code.

## What this act does not change

- **#751's SPU and directive half:** the second seed rule, the directive's `draw` and the
  record's `seed_rule` stay their own act.
- `install_prompt` and the prompt form, byte for byte.
- The store's schema and the save point's stamp.
- The dormant ADMIN-SEED module (`seed.rs`, #734).
- The kind count, 28.
- The four analysis documents and every other repository.
