# Brief: the floor, the store, admin and the gate, act S15-B (2026-12-16)

The second of three acts that build `state-management-spec-15`, the declared loops of
`weaver-harness-loop-contract` section 2.5 (version 6) and the channels and
conversations of the operator's rulings of 2026-12-16 at 18:42 and 18:43 UTC. Act S15-A
wrote every document this act's code answers (#815). This act writes code with no GPU,
on this seat's gates. Act S15-C follows: load, the lookup, the actions, the runners and
the asks, the default loop, the retirement, then the measured run on the GPU lane.

The plan is the planning seat's, accepted on 2026-12-16. The Spec 15 code lands before
the foundation cutover, on the operator's pick of 2026-12-16 at 13:46 UTC, and no
serving path reads it until the loop children D4a and D4b, which go through the cutover
review. **No child here changes the serving turn.** Version-6 routing lands with D1,
and the runbooks change there (`weaver-admin-Spec` section 4).

This stack's base branches from `main` at the merge of #815. Each child is a draft pull
request into it, graded by the planning seat one at a time, and each is under 100
files. The file counts below are estimates from the tree at #815, and each child's body
recounts.

## The children

- **B1, the floor** (`weaver-types`).
  - The schema file's grammar: a key of two columns in the fixed orders
    (`word`,`part`; `verb`,`noun_kind`; `word`,`risky_verb`); named appends as a table
    and its column bindings, never free SQL; a table taking appends having a
    store-assigned integer key; `translate_returns` on a named query; the nine tables'
    shape and `routes`'s columns refused at parse.
  - The save-time checks of Spec 15 sections 1 (VB-ROUTE's row checks), 2, 3, 4 and 7
    and the `tools` digests, as one pure module linked by admin at the laying and by
    the harness at load.
  - The loop name grammar `[a-z0-9-]{1,64}` and the decode cap's range, 1 to 63.
  - Two Spec changes, each a better way named in its body, on the planning seat's
    acceptances of 2026-12-16: an approval's `approved_at` is
    `YYYY-MM-DDTHH:MM:SSZ`, exactly 20 bytes, and its `approved_by` 1 to 255
    printable ASCII bytes, for `routes`, `supervisory` and `tools` alike
    (`weaver-types-Spec` section 2.1, Spec 15 sections 1, 4 and 7); and a route's
    `loop` is judged for its form alone at the laying, whether it names a laid loop
    being the load's (Spec 15 VB-ROUTE).
  - Tests: VB-VOCAB, VB-BEHAVIOUR, VB-SUPERVISORY (laying), VB-SETTINGS, VB-TABLES
    (parse), and VB-ROUTE's rows (a duplicate `position`, a bad `caller_kind`, a
    missing approval, the agent's own uid or group). About 25 to 35 files.
- **B2, the store** (`weaver-state`).
  - The nine tables checked at open; the named append's proof at open under the
    authorizer (one table, never one of the nine); the append landing with its record
    and the harness's origin; `state.clear` of the nine or of `routes` alone, in one
    transaction with its event row; the `tables` ask and its 262,144-byte bound.
  - The query answer's `origin` mark for a query that reads a table taking appends,
    the least trusted origin those tables have held since open, from the proof's
    `SQLITE_READ`; the frame sizes of `weaver-state-Spec` section 3.
  - Tests: VB-APPEND (open and landing), VB-TABLES (open), the clear in both forms, the
    mark (a test that fails when the mark is dropped). About 20 to 30 files.
- **B3, the record** (`weaver-trace`).
  - The kinds `turn.path` (`held` with `by`, `untranslated` with `tag`), `match`,
    `state.clear`, `state.append` and `conversation.set`, thirty-five in all;
    `turn.started`'s `source`, `loop` and `conversation`, the last read absent or
    `null` by its own deserializer; `loop.ask`'s `translate_ns`, `script_ns` and
    `origin`; `StopReason::Held`; the replay's set-aside values.
  - The tee's floors: `state.clear`, `state.append` and `conversation.set` whole, and
    `turn.started`'s three members, under every election.
  - Tests: the kind registry and mapping, each turn rule, each floor perturbed. About
    15 to 20 files.
- **B4, laying** (`weaver-admin`). `lay-schema` refuses the nine out of shape, a schema
  with no `routes`, and an append naming one of the nine; `install-state` lays the rows
  and runs B1's checks. `SchemaRefused`'s names (operator contract 8.16) are settled
  with Weaver Web before this child. About 15 to 25 files.
- **B5, install-tables** (`weaver-admin`, `weaver-harness`, `weaver-state`). The root
  line, the tables-form `Seeding` enter and its state table, the restore-then-clear
  path. About 30 to 45 files.
- **B6, version 9** (`weaver-admin`, `weaver-admin-service`). The three control asks:
  `held_turn` (`release-turn`, `refuse-turn`), `install_tables`, and
  `set_conversation` (`set-conversation`, the territory's `conversations`, the enter's
  `conversations`, and the emptying by `install-state`, `install-tables` and
  `restore`). Operator contract sections 8.17 to 8.19 and their tables, each refusal.
  The harness's side of the seventh and eighth exchanges is a stub until D4b. About 30
  to 45 files; it splits `set_conversation` into B6b if it passes 60.
- **B7, several loops, version 10** (`weaver-admin`, `weaver-admin-service`). A loop
  folder of up to 8 named wire files; `install-loop` and `read-loop` reading the name
  and the cap on standard input; `LoopInstalled` and `LoopRefused`'s new names; the
  service's version 10 frame, fake and transcript lines. Tests: VB-LOOP at the laying.
  About 25 to 35 files.
- **B8, the gate** (`weaver-gate`). `SO_PEERGROUPS` read at accept (a buffer of 64,
  one retry on `ERANGE`, capped at `NGROUPS_MAX`); `dialer_groups` carrying only the
  groups a rule names. **The gate keeps reading the rule the raise carries from the
  declaration**; D1 swaps its source to `routes`. Tests: a group rule admitting only a
  peer holding the gid, which fails when supplementary groups are not read. About 10
  to 15 files.
- **B9, the `turn` table** (`weaver-state`, `weaver-types`). The store table `turn`,
  landed with each `turn.started` that carries `conversation`; `turn` reserved in the
  schema grammar; the proof admitting reads of `turn`, `event`, `message` and `part`
  for named queries alone, a read of `part` marked `external`; an older image adopting
  `turn` empty. Tests: a named query reads across channels and sessions; `shape`,
  `recall`, `replay` and `identity` still answer within the opener's session (a test
  that fails when the bound is dropped); `turn` rebuilds from the record and equals a
  restore, an older save point included. About 15 to 25 files.

**The order:** B1 first. B2, B3 and B8 follow it, in parallel. B4 and B7 follow B1. B5
needs B2, B3 and B4. B6 needs B1, with the harness stub until D4b. B9 needs B2 and B3.

## The rules for each child

- Its body carries `Implements:` with each Spec section it answers and a verdict for
  each, and names every Spec 15 section 11 line ("carried by the code act") it makes
  true.
- Gates on this seat: `process/gates/lock.sh`, fmt, clippy per crate touched at
  `-D warnings`, the crate's tests, `deploy/test_plans.py` in full where `deploy/`
  changes, and the workspace where the child's surface is shared, each with a private
  target directory and behind the privileged-program tripwire. A behaviour's test is
  perturbation-verified.
- No child touches the serving turn, the GPU lane or `weaver-spu`'s device paths.
- ASCII only, absolute dates, no box paths in the body, the commits or the tests.
- The requests to Weaver Web go through the planning seat at the point the plan names
  each: the grammar and `routes` before B1, the rows with approvals before B4, version
  9 (fake first) before B6, version 10 (fake first) before B7, the refusal names before
  B4, B5 and B7, and the tables a named query reads before B9.

## Not in this act

- The STE100 election's code (51 Rust files name `ste100`) and `decision_wait`'s move
  into `[state-management]`: E1 and E2, after D5.
- Load, the lookup, the actions, the runners and the asks: D1 to D5.
- A3c's documents (recall by a behaviour row, and marks), which wait on the operator's
  answer of the marks question.
