# weaver-connectors - PRD (crate charter)

**Status:** MERGED. In `main` and the source of truth.

**Date filed:** 2026-12-29
**Document ID:** `weaver-connectors-PRD`
**Parent:** `weaver-agent-PRD`
**Editorial:** Per the Working Rules.

---

## 1. What this crate is

`weaver-connectors` holds **gate-con and admin-con**, the two programs that carry Weaver
Web's asks to an agent on its appliance. Each dials Weaver Web over mutual TLS, and each
speaks with the agent through one door alone: gate-con through the agent's gate socket,
admin-con through the `weaver-admin` service's.

**They are not part of the agent.** Each runs as its own service user, beside the agents
of its appliance, and starts under the operator's provisioning. They stand in this
repository on the operator's approval of 2026-12-29. It is **the one exception** to the
rule that a program across a boundary has its own repository, and it is one of place:
the connectors still link none of the agent's packages.

**Weaver Web's Spec is still the authority on behaviour**, on the operator's approval of
the move of 2026-12-29. The sections that the code's comments cite (7.2, 7.4, 8, 8.1,
8.2 and 8.3 most of all) are sections of `weaver-web-Spec` in `toddwbucy/WeaverWeb`, and
not of a document here. A later act of the move says where that text stands. Until then
this repository changes nothing in the package.

## 2. What this crate owns

- The two programs, and the enrollment commands `request` and `adopt` of each.
- The connectors' reading of their own files: root's files alone.
- The stand-ins of both ends' tests, behind the feature `stand-ins`, which no program
  turns on.

## 3. What this crate must not hold

- **No edge to the agent.** Of this workspace it links `weaver-link` alone, and it
  speaks to the agent on its two sockets, by the contracts.
- **No privilege.** It runs no program with root's authority and calls none of the
  setuid family. What root does, the admin service does when asked.
- **No library in an agent's program.** What the connectors brought reaches no other
  package here.

## 4. License

The package is under Apache-2.0, in its own `Cargo.toml` and its own `LICENSE`. The rest
of the workspace keeps its own license.
