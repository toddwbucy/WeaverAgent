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
    prepares it against the stood schema, and refuses one that does not prepare, writes,
    or names parameters other than those declared.
  - The agent ignores every `about`. Weaver Web shows them, and a copied file keeps them.
- **The declaration binds the file by digest.** `[state-schema]` carries `sha256` (the
  file's bytes as laid, with no canonical form), `version` (Weaver Web's number) and
  `origin` (an opaque string naming the producer's template). A serving declaration
  carries it. `[state-election]` in a declaration retires and refuses by name, as
  `[restore]` does.
- **Admin lays the file once, and never replaces it.** `weaver-admin lay-schema <agent>`
  reads the bytes on standard input while the agent is unloaded. It refuses bytes whose
  sha256 differs from the declaration's, a file the grammar refuses, and any file where
  one is already laid, unless the bytes are the same. A changed schema is a new agent
  (ruling 2), so there is no replace verb. Admin-con reaches it by `lay_schema`, service
  version 8.
- **The load carries the laid schema to the member.** Admin reads the file at the
  inventory, judges it against the declaration's digest, and hands it on the enter. The
  harness carries it in the opener. The member stands each declared table beside `event`
  and `field`, and proves each named query. The save point's stamp names the file's
  sha256, and a save point under another schema refuses as `schema-mismatch` does today.
  The election's indexes stop being exempt from the stamp, since the election is now the
  schema's (ruling 3).
- **Install state lands a table's rows.** `seed` is renamed `install-state`, and
  `seed_state` becomes `install_state` at version 8, with `seed_state` kept as an alias for
  version 8 alone. An entry whose key names a declared table carries that table's rows, an
  array of objects with exactly its columns. The `Seeding` run writes it as the turnless
  `state.write` it writes today, so the rows cross the trace, and the member lands them in
  that table in the same transaction. An entry whose key names no table lands as today.
- **Template 1 is the one entries table** (ruling 7): one table `entries`, keyed by `key`
  (`text`), with `value` (`json`, required). An existing agent is recreated under it, and
  its entries are installed as that table's rows.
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
   bytes, and a table's Install state entry at most 61440 bytes spelled. Admin judges all
   of them at the lay and at the inventory.

## What this act does not change

- The loop's asks. The query ask is S2's.
- The foundation set's cutover. These rulings land on today's engine.
- A loop's `write` and `read`, which keep landing in `event` and `field`.
- The cut items: a data set copied between agents, loop writes into declared tables, and
  the tee's landings per table.
