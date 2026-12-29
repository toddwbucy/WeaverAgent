# weaver-link - PRD (crate charter)

**Status:** MERGED. In `main` and the source of truth.

**Date filed:** 2026-12-29
**Document ID:** `weaver-link-PRD`
**Parent:** `weaver-agent-PRD`
**Editorial:** Per the Working Rules.

---

## 1. What this crate is

`weaver-link` is **the language of the link** between Weaver Web and the two connectors
that stand on an agent's appliance, gate-con and admin-con. Both ends read one copy of
it. It opens no connection.

It is a library and no program. It is **not part of the agent**: no process of the agent
uses it. It stands in this repository because the connectors do, on the operator's
approval of 2026-12-29.

**Weaver Web's Spec is still the authority on behaviour**, on the operator's approval of
the move of 2026-12-29. The sections that the code's comments cite (7.2, 7.4, 8, 8.1,
8.2 and 8.3 most of all) are sections of `weaver-web-Spec` in `toddwbucy/WeaverWeb`, and
not of a document here. A later act of the move says where that text stands. Until then
this repository changes nothing in the package.

## 2. What this crate owns

- The frames of the link, and the grammar of the `weaver-admin` service's lines as a
  connector reads them.
- The names, and the TLS pieces that both ends check by.
- The layout of the model cache, the state's values and the grammar of the schema file.
- The stand-ins that the tests of both ends share, behind the feature `stand-ins`, which
  no program turns on.

## 3. What this crate must not hold

- **No edge to another package of this workspace.** It speaks the contracts' vocabulary
  and shares no type with the agent.
- **No library of its own in the agent.** No other package here depends on it but
  `weaver-connectors`.
- **No store, no server and no program.**

## 4. License

The package is under Apache-2.0, in its own `Cargo.toml` and its own `LICENSE`. The rest
of the workspace keeps its own license.
