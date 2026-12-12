# Brief: the agent's declared schema (2026-12-11)

The Spec act that lands the operator's rulings of 2026-12-11 on the agent's schema and
writes the schema file's grammar. It is the first of five acts that bring named queries to
an agent by the January demo (2027-01-18): this act (S1), then the query ask's Spec (S2),
then three code acts (C1 the floor and admin, C2 the state member and Install state's
rows, C3 the query ask). It changes documents only. Code follows each sentence in the act
its Implements table names.

## The rulings it records (the operator, 2026-12-11)

1. **The agent owns its schema, and nothing on the agent's side changes it.** "the agent
   owns it own schema. HOWEVER that schema is created by weaverweb and is stored in weaver
   web as a versioned number file that can be reused for other agents ... we do not allow
   the agent to edit its own schema ... the agent shouldnt have access to change it own
   schema".
2. **A changed schema is a new agent.** "a changed schema makes a new agent". No migration
   in place, ever. A fork is always a new agent on a new, clean appliance, with the schema
   and state brought into it.
3. **The tee's filter is part of the schema.** "changing what the tee filters are is a
   change to the schema, so yeah, a new agent".
4. **January Install state sends each table as one entry**, under version 6's limits.
   Install state is `seed` renamed (the operator's ruling of 2026-12-11).
5. **Named queries are in January.**
6. **A state file is a stored data set** that can be given to other agents: "the state file
   is just a sqlite database dump we copy from one directory and put into another". Its
   copy between agents is cut from January.
7. **Existing agents' entries carry into a schema with one entries table.**

The operator approved the January plan on 2026-12-11 at 21:49 UTC: today's engine, five
acts, the cuts (a data set copied to another agent, loop writes into declared tables, the
tee's landings per table) and the drop order if this act slips.

## What this act makes true, in text

- **The schema file.** One TOML file, `schema.toml`, written by Weaver Web and laid by
  admin into the agent's territory. It holds at most 32 declared tables, the tee's
  election, and at most 32 named queries. Its grammar is the floor's, beside the
  declaration's (`weaver-types-Spec` section 2).
  - A table has a `name`, an `about` sentence, one `key` column, and at most 32 columns.
    Each column has a `name`, a `type` (`text`, `integer`, `boolean` or `json`), a
    `required` flag and an `about` sentence. A `json` column holds a value under the loop's
    write grammar, kept as its compact spelling. A table has no check expression, default,
    foreign key, trigger, view or index beyond its key in January.
  - The election is today's `[state-election]` grammar, unchanged, under `[election]`.
  - A query has a `name`, an `about` sentence, one `SELECT` statement in `sql`, and its
    named parameters, each with a type. The state member proves each query at open: it
    prepares it against the stood schema under an authorizer that allows only reading
    (`SQLITE_SELECT`, `SQLITE_FUNCTION`, `SQLITE_RECURSIVE`, and `SQLITE_READ` only of
    a declared table or the eponymous `json_each` and `json_tree`, never the store's
    own tables or the engine's, so a `WITH RECURSIVE` and `json_each` prove), and
    refuses one that does not prepare as one statement, writes, takes any other action
    (an `ATTACH`, a `BEGIN`, a `PRAGMA`), reads anything else (a `pragma_*` eponymous
    table such as `pragma_table_info`, whose inner `PRAGMA` runs only when the statement
    steps), is an `EXPLAIN`, or names parameters other than those declared.
  - The agent ignores every `about`. Weaver Web shows them, and a copied file keeps them.
- **The declaration binds the file by digest, and admin writes the binding.**
  `[state-schema]` carries `sha256` (the file's bytes as laid, with no canonical form),
  `version` (Weaver Web's number) and `origin` (an opaque string naming the producer's
  template). Weaver Web writes no agent file (the planning seat's note of 2026-12-11, on
  a measurement of Weaver Web): it hands over the bytes and names their sha256, version
  and origin. So the key is written on the agent's side, by admin alone. A new agent's
  declaration carries none, and the parse takes a serving declaration without it, its
  absence meaning no schema is laid yet. `validate`, `load` and `install-state` refuse
  naming `state-schema` until the schema is laid, the loop's judgment running before
  the schema's so a new agent's `validate` still refuses naming `loop`.
  `[state-election]` in a declaration retires and refuses by name, as `[restore]` does.
- **Admin lays the file and writes the key, once, and never replaces either.**
  `weaver-admin lay-schema <agent>` reads a frame naming `length`, `sha256`, `version`
  and `origin`, then the bytes, on standard input while the agent is unloaded. It judges
  the digest against the frame and the bytes against the grammar, and proves no named
  query, since admin links no engine: the state member proves each at its open. So a
  laid file whose query does not prove refuses the first serving load or
  `install-state` that stands the member, with `query-refused: <name>` on `restored`,
  and since a laid schema is never replaced the remedy is a new agent laid with a
  corrected file (ruling 2). Proving each query before the hand-over is Weaver Web's,
  the producer's. Where nothing is laid and the declaration names no schema, it lays
  `schema.toml` and then appends `[state-schema]` to the declaration, each by a
  temporary, a sync and a rename. Where both already stand with the frame's values it
  writes nothing, and where only the file stands with these bytes (a lay stopped
  between its two writes) it writes the key. Any other case refuses `laid`. So the key
  and the laid bytes cannot disagree: admin writes both, or refuses. A changed schema
  is a new agent (ruling 2), so there is no replace verb. Admin-con reaches it by
  `lay_schema`, service version 8, and `create-agent.sh` may lay a schema file the
  operator names at creation by running `lay-schema` itself.
- **The load carries the laid schema to the member.** Admin reads the file at the
  inventory, judges it against the declaration's digest, and hands it on the enter. The
  harness carries it in the opener. The member stands each declared table beside `event`
  and `field`, and proves each named query. The save point's stamp names the file's
  sha256, and a save point under another schema refuses as `schema-mismatch` does today.
  The election's indexes stop being exempt from the stamp, since the election is now the
  schema's (ruling 3). A diagnostic load carries no schema: its inventory skips the
  schema's judgment, its enter names no `schema`, and the preload door's opener carries
  none, so a diagnostic member stands no declared table and proves no query.
- **A rebuild from the record reproduces the event and field rows, and no declared
  table's.** The schema file's bytes are not on the record and the preload door does
  not carry them, so a record whose loads name a schema rebuilds its event and field
  rows and says it rebuilt no declared table. The builder still refuses a record whose
  serving and `Seeding` `load` events name more than one schema sha256, such a `load`
  naming none counting as one of its own.
- **Install state lands a table's rows.** `seed` is renamed `install-state`, and
  `seed_state` becomes `install_state` at version 8, with `seed_state` kept as an alias for
  version 8 alone. An entry whose key names a declared table carries that table's rows, an
  array of objects with exactly its columns. The `Seeding` run writes it as the turnless
  `state.write` it writes today, so the rows cross the trace, and the member lands them in
  that table in the same transaction. An entry whose key names no table lands as today.
- **Template 1 is the one entries table** (ruling 7): one table `entries`, keyed by `key`
  (`text`), with `value` (`json`, required). An existing agent is recreated under it. A
  row of a declared table is not found by the loop's `read`, which answers from `event`
  and `field` by the write's key, and a loop finds a row by the named query ask (S2,
  C3). So until the query ask lands, the agent's entries are installed as keyed entries,
  keys that name no table, which `read` finds as today. Once it lands they may be
  installed as rows of `entries`, found by the template's named query. An existing entry
  whose key is a declared table's name, `entries` under template 1, is judged as that
  table's rows, and admin refuses it `PromptRefused` naming `entries`, before any lock,
  where it is not. So an agent holding such an entry is not carried under template 1
  until the query ask lands, since a loop that reads that key by `read` would lose it.
  Choosing another template, or another key for the entry, is the operator's and Weaver
  Web's.
- **The live sentences that gave the schema to the loop retire**, and the cleared set's
  "no caller DDL" and "never caller SQL" are narrowed, not removed: the file supplies the
  DDL and the named SELECTs, and the loop still supplies neither.

## The eight members Weaver Web asked for

Each is answered in `weaver-types-Spec` section 2's schema file grammar:

1. One named key column per table. Composite keys are out for January.
2. A `json` column type, held as the value's compact spelling under the write grammar.
3. `required` per column, a plain flag, `NOT NULL`.
4. `about` per table, per column and per query, ignored by the agent.
5. `[election]` is `[state-election]`'s grammar unchanged.
6. `origin` is an opaque string of 1 to 255 printable ASCII bytes.
7. `sha256` is of the file's bytes as laid, with no canonical form.
8. Bounds: at most 32 tables, 32 columns a table, 32 queries, a file of at most 65536
   bytes, and a table's Install state entry at most 61440 bytes spelled. Admin judges
   the first four at the lay and at every serving and `Seeding` inventory, by the
   floor's parse, and the entry's bound at Install state, which judges each table's
   entry against its columns. A query's statement of at most 8192 bytes is a sixth
   bound, held by the same parse.

## What this act does not change

- The loop's asks. The query ask is S2's.
- The foundation set's cutover. These rulings land on today's engine.
- A loop's `write` and `read`, which keep landing in `event` and `field`.
- The cut items: a data set copied between agents, loop writes into declared tables, and
  the tee's landings per table.
- The preload seam. Bringing the schema to the preload door, so a replay's member stands
  the declared tables and a rebuild reproduces their rows, is a later act's, with
  WeaverAnalysis.
