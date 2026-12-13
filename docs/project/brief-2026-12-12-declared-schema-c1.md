# Brief: the declared schema's floor and admin, C1 (2026-12-12)

The first code act of the declared schema, after its Spec act (#775) and the query ask's
Spec act (#776). It makes true in code what those acts wrote for the floor
(`weaver-types`) and admin (`weaver-admin`, its service, and the deploy scripts that
call it). The state member's half, the harness's carriage of the schema and Install
state's rows are C2's, and the query ask is C3's (`brief-2026-12-11-declared-schema.md`).

## The children

Each child is a draft pull request into this stack's base, and each leaves the
workspace's tests green.

- **C1a, the floor.**
  - The declaration's `[state-schema]`: `sha256`, `version` and `origin`, each under
    `weaver-types-Spec` section 2.1's rules. A diagnostic declaration carrying the
    table refuses `BadValue` naming `state-schema`.
  - `parse_schema` for `schema.toml`: tables, columns, the four column types,
    `required`, `key`, `[election]`, and queries with typed parameters. The reserved
    names, the identifier rule, uniqueness, and the bounds (32 tables, 32 columns a
    table, 32 queries, 65536 bytes a file, 8192 bytes a statement). Each refusal names
    its place by index.
  - `SchemaLaid`, `SchemaRefused` and `SchemaInput` on the wire.
  - Template 1 as a fixture, parsed by the tests.
  - `[state-election]` stays in the declaration until C1c, so admin still compiles.
- **C1b, the verbs and service version 8.**
  - `lay-schema`: the frame, the locks, the parse-only judgment, the four cases of what
    stands, the lay by `RENAME_NOREPLACE`, the appended key re-checked, the log line and
    the act record.
  - `install-state`, `seed` renamed, with `seed` kept as its alias.
  - Service version 8: `lay_schema` and `install_state`, `install_prompt` and
    `seed_state` at version 8, 18 grants, and the transcript.
  - `create-agent.sh`'s grants and sudo rule, the runbooks and `test_plans.py`.
- **C1c, the inventory needs the schema.**
  - The serving and `Seeding` inventories of `validate`, `load`, `install-state` and
    `restore` judge `schema.toml` against the declaration's `[state-schema]`.
  - The election is resolved from the laid file's `[election]`.
  - An entry whose key names a declared table is judged as that table's rows, before
    any lock.
  - `[state-election]` leaves the declaration and refuses by name.
  - `create-agent.sh`, `update-stack.sh`, `verify-lifecycle.sh`, the runbooks and
    `test_plans.py` follow.

## What C1 leaves to C2

The harness takes four descriptor slots on the enter and reads the last one present as
the acts memfd (`crates/weaver-harness/src/channel.rs`, `lifecycle.rs`
`take_acts_memfd`). A schema memfd sent by admin alone would be read as the acts memfd
where act records are queued, which is January's own path. So the enter's `schema`
member, admin's send of its memfd and the harness's receive land together, in C2. The
save point stamp's eighth member, the schema file's digest, flips with the member's
stamp format in C2 for the same reason. Between C1c and C2, a load judges the laid
schema and the member stands no declared table.

## Points put to the Planner before C1b and C1c

1. `update-stack.sh` rolls back every agent whose `validate` refuses anything but
   `loop`. After C1c an agent with no schema laid refuses `state-schema`.
2. An agent made on a box by the runbook or the lifecycle verifier has no schema unless
   the operator names one. Whether the repository ships template 1 and
   `create-agent.sh` lays it by default.
3. The name a `[state-schema]` value out of its rule refuses `BadValue` with: the
   member, or `state-schema.<member>` as its neighbours are named.
4. `SchemaRefused`'s spelling on the wire, its cause holding unit cases and `grammar`
   with a field.
5. The dormant foundation path refusing `[state-schema]`, as it refuses
   `[state-election]`.
