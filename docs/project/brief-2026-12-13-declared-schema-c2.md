# Brief: the state member stands the laid schema, and the schema's carriage, C2 (2026-12-13)

The second code act of the declared schema, after C1 (the floor and admin, #783). It
makes true in code what the Spec acts (#775 and #776) wrote for the state member
(`weaver-state`), the harness's carriage of the schema from the enter to the opener
(`weaver-admin`, `weaver-harness`, `weaver-trace`), and Install state's rows. The query
ask is C3's (`brief-2026-12-11-declared-schema.md`).

This stack's base branches from C1's at its last merge. It merges `main` once C1 lands
there.

## The children

Each child is a draft pull request into this stack's base, and each leaves the
workspace's tests green.

- **C2a, the member stands the laid schema.**
  - The opener's `schema`, its bytes and their sha256, read and judged: the digest
    against the bytes, and the bytes by the floor's `parse_schema`. The member takes
    `weaver-types`' `config` feature for it.
  - Each declared table stood at open beside `event` and `field`, as a `STRICT` table:
    the key column the `PRIMARY KEY`, `text` as `TEXT`, `integer` as `INTEGER`,
    `boolean` as `INTEGER` with `CHECK (<col> IN (0, 1))`, `json` as `TEXT` with
    `CHECK (json_valid(<col>))`, and `required` as `NOT NULL` (`weaver-state-Spec`
    section 3).
  - Each named query proved at open on a scratch connection standing the schema:
    - the authorizer, which allows `SQLITE_SELECT`, `SQLITE_FUNCTION`,
      `SQLITE_RECURSIVE`, and `SQLITE_READ` only of a declared table, `json_each` or
      `json_tree`
    - exactly one statement, read-only and not an `EXPLAIN`
    - parameters exactly the declared ones, each `:name`
    - each result column's origin found, and a declared table's `json` column marked
      for the query ask
    The engine is built with column metadata.
  - A schema that does not stand, or a query that does not prove, refuses the opener
    whole. The `restored` ask answers `query-refused: <name>` or the schema's refusal,
    and the load refuses before `load` is authored.
  - The save point's stamp at version 2, with `schema-file`. The member writes it, and
    refuses `schema-mismatch` where a handed save point's `schema-file` is not the
    opener's sha256. Admin's save-point codec reads version 2 in the same child.
  - Install state's rows: a `Seeding` run's turnless `state.write` whose key names a
    declared table lands its rows in that table, in the same transaction as its event
    and field rows. A row the table refuses rolls the landing back whole and answers
    `LandingRefused`. How a table's rows are spelled across Install state's entries
    is held in one function on each side, the member's landing and admin's
    `judge_table_entries`, so the operator's pick on the table's bound slots in
    there.
  - An opener with no schema, a diagnostic one or the preload door's, stands no
    declared table and proves no query.
- **C2b, the carriage.**
  - Admin's serving and `Seeding` enter names `schema`, its sha256 and byte count, and
    hands the laid file's bytes in a sealed memfd, after the entries' memfd and before
    the act records' (`weaver-admin-harness-contract` section 3).
  - The harness takes that descriptor by what the enter names. Before `load` it judges
    the byte count, the seals and the digest, and refuses as the contract's section 3
    lists.
  - The opener carries the schema. It is sent blocking, under a send timeout of ten
    seconds, before the channel turns nonblocking. A send that fails, times out or
    returns short shuts the channel down for both directions
    (`weaver-harness-state-contract` section 2, `weaver-trace-Spec` section 11).
  - A diagnostic enter naming `schema` is refused.

## The order

C2a lands first. Its member stands a schema where the opener carries one and stands
none where it does not, so a load between C2a and C2b stands no declared table, as
between C1c and C2. C2b then sends the schema, so admin's send, the harness's receive
and the opener's carriage land together, which C1's brief required.

## The operator's pick on parts

A table's rows cross Install state as several parts in one `Seeding` run, on the
operator's pick of 2026-12-15. The first part carries the count, an object of exactly
`parts` and `rows`, and a later part is its rows alone. Admin refuses a part missing, a
part extra and a part out of order, before any lock (`weaver-admin-Spec` section 4,
step 2). The member lands each part after the parts before it, and a part the table
refuses refuses the run, which publishes no save point (`weaver-state-Spec` sections 3
and 4).
