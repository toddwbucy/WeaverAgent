# Brief: the query ask (2026-12-12)

The Spec act that lets a loop run a named query of the agent's laid schema. It is the
second of five acts that bring named queries to an agent by the January demo
(2027-01-18): S1 (the declared schema, #775), this act (S2), then three code acts (C1 the
floor and admin, C2 the state member and Install state's rows, C3 the query ask). It
changes documents only, and it cites S1's grammar, so it stacks on S1 and lands after it.

## What it rests on

- The operator's rulings of 2026-12-11: the agent owns its schema, nothing on the
  agent's side changes it, and named queries are in January (S1's record).
- S1's grammar: a laid schema declares at most 32 named queries, each one `SELECT` with
  typed parameters (`text`, `integer` or `boolean`), proved by the state member at open
  under an authorizer that admits reads of the declared tables alone
  (`weaver-types-Spec` section 2.1, `weaver-state-Spec` section 3).
- The operator's ruling of 2026-12-02: each ask writes an event with its name and what
  it returned. A query's `loop.ask` carries its answer whole, so a replay answers it from
  the record.
- The precedent is #723, the write and read rows: the same documents, the same bounds
  table, the same version step.

## What this act makes true, in text

- **A tenth answered ask, `query`, on the loop seam** (`weaver-harness-loop-contract`
  section 2.2), at version 4, `weaver-loop/4`.
  - Arguments: `name`, a string under S1's identifier rule, and `params`, an object.
    Both are present always. `params` holds exactly the query's declared parameters,
    each once, by name. A `text` parameter is a string, an `integer` one an integer
    from -2^63 to 2^63 - 1, and a `boolean` one `true` or `false`. A parameter is never
    `null`.
  - The relay judges the shape: `name` a string of 1 to 64 bytes, `params` an object
    whose members are strings, integers in range, or booleans, its spelling at most
    `QUERY_PARAMS_BOUND`, 4096 bytes, so the query ask never needs a segment series. A
    shape that breaks it is a break, as a malformed `read` is. The relay parses no
    schema, so whether the name is declared and the parameters match is the member's to
    judge.
  - `Ports` gains `query(name, params)`.
- **The value returned** is one of:
  - `null` where the member did not answer, as `read` answers `null`: its leg down, its
    answer malformed or late, or the tee lost (the shared socket, as for `read`).
  - `{"refused": r}` where the member refused the ask, `r` one of `unknown-query` (no
    query of that name is laid), `parameters` (the parameters are not exactly the
    declared ones, or a value is not of its declared type), `value-type` (a result value
    is a real number, a blob, or text that is not valid UTF-8, none of which the write
    grammar carries), `interrupted` (the query ran past its time bound), and `bound`
    (the column names alone pass the answer's bound).
  - `{"columns": [s, ...], "rows": [[v, ...], ...], "more": b}` otherwise. `columns` are
    the statement's result column names, in order. Each row holds one value per column:
    `null`, an integer, or a string, as the engine holds it, a `boolean` column's value
    the integer 0 or 1, and a `json` column's value the string of its spelling, which
    the loop parses. `more` is `true` where the member stopped before a row that would
    take the answer past its bound.
- **The bound**: `QUERY_ANSWER_BOUND`, the answer's spelling at most 61440 bytes, equal
  to the state write's value bound by choice, so the return crosses as one message, the
  member's answer and the `loop.ask` line stay far inside their 1 MiB, and the bounds
  table of section 2.2 gains the query's rows. The column names count inside it: where
  `columns` alone, with the answer's frame, would pass it, the member refuses `bound`.
  Otherwise the member adds rows while the answer stays inside the bound and stops at
  the first row that would pass it, answering `more` true. At least zero rows are
  returned: a first row past the bound answers `rows` empty and `more` true.
- **The time bound**: `QUERY_TIME_BOUND`, one second. The member's progress handler,
  called every 1000 virtual-machine steps, interrupts the statement once one second has
  passed since the ask's first step, and the member answers `interrupted`. A step is not
  a time, and the state seam's answer bound is two seconds, so the query keeps half of
  it. A late answer still retires the seam. The answer a given store gives may differ
  between machines at the bound, and the record holds what was answered.
- **Row order** is the statement's. A query without `ORDER BY` answers in the engine's
  order, which may differ between engines or builds. The record holds the answer, so a
  replay reads it and runs nothing. Writing `ORDER BY` is the schema author's.
- **The state seam's ninth ask, `query`** (`weaver-harness-state-contract` section 2):
  `{"ask": "query", "name": s, "params": {...}}`, answered with the same three forms
  the loop receives, `null` aside, which the harness makes. Declared tables carry no
  session, so the query reads the agent's declared tables whole, not the session's.
- **The record**: the query's `loop.ask` carries `name`, `params` and the value returned
  whole (`weaver-trace-Spec` section 3), the two bounds keeping it whole always. The
  query authors no other event.
- **The member** (`weaver-state-Spec` sections 4 and 5) answers from the statement it
  proved at open, prepared from the same text on the live connection under the same
  authorizer, binds the parameters by name, and holds no write. The state Spec's
  protocol bounds name `QUERY_ANSWER_BOUND` and `QUERY_TIME_BOUND`, five in all. The
  instruments name each refusal, the bound and the time bound, each with its
  perturbation.
- **Identity** (loop contract section 6): a late `read` or `query` is a timing path
  named beside `recall` and `shape`.
- **Version 4.** The relay's `hello` names `weaver-loop/4`, the loop library (the board,
  `loop-runner/weaver_board.py`, and its fixture) speaks it, and a `weaver-loop/3` hello
  is refused as any other version is. Version 3's asks keep their meaning: `query` is
  row 10, `end` and the frame `refuse` become rows 11 and 12, and section 3.2's state
  table admits row 10 where it admits rows 8 and 9.

## What it does not change

- The loop still writes only through `write` and reads its own writes through `read`.
  A declared table is filled by Install state alone (S1).
- No ask writes through a named query. The authorizer refuses a write (S1).
- Nothing here changes admin, the operator contract or the schema file's grammar. Their
  two sentences that called the query ask a later act's now cite the loop contract's
  `query` row, and the template-1 policy stands as written.

## Choices this act makes, for the planning seat's grade

1. Rows as arrays beside one `columns` list, not one object per row: shorter, and a
   column name can repeat in a `SELECT`.
2. A `json` column answers its spelling as a string, not spliced, so the member judges
   nothing about it and the loop parses it.
3. A real or blob result refuses the answer (`value-type`) rather than spelling a double,
   since no frame of this seam carries one.
4. The answer bound is 61440 bytes, not 1 MiB, and `params` is bounded at 4096 bytes,
   so neither the query ask nor its answer needs a segment series and every bound on
   the path is the read's.
5. An unknown name and a parameter mismatch answer a refusal to the loop, not a break,
   since the relay cannot judge them, and a loop can be written against more than one
   template.
6. `value-type` judges only rows the member reached, so a value after the `more` stop
   is never judged. A `boolean` parameter binds as 1 or 0, and an `integer` one takes a
   written value's integer form. The harness takes an answer outside the two forms, its
   spelling past the bound among them, as malformed, and the loop receives `null`.
7. The bound on the query's run is a time, one second, and not a count of steps.

## Plan

One draft PR, base `docs/declared-schema` while S1 is open, then main. Ten documents:
the loop contract, the harness-state contract, the harness Spec (Ports and the relay),
the state Spec, the state PRD, the trace Spec, the types Spec (S1's "a later act's"
sentence answered), the admin Spec and the operator contract (the same citation), and
this brief. Commits `docs:`. The PR body carries
`Implements:` with a verdict per section.
