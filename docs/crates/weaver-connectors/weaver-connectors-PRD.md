# weaver-connectors - PRD (crate charter)

**Status:** MERGED. In `main` and the source of truth.

**Date filed:** 2026-12-29 **Document ID:** `weaver-connectors-PRD` **Parent:**
`weaver-agent-PRD` **Editorial:** Per the Working Rules.

---

## 1. What this crate is

`weaver-connectors` holds **gate-con and admin-con**, the two programs that carry Weaver
Web's asks to an agent on its appliance. Each dials Weaver Web over mutual TLS, and each
speaks with the agent through one door alone: gate-con through the agent's gate socket,
admin-con through the `weaver-admin` service's.

**They are not part of the agent.** Each runs as its own service user, beside the agents
of its appliance, and starts under the operator's provisioning, never under admin. The
code stands in this repository on the operator's approval of 2026-12-29, since it runs
on the agent's machine and is installed with the agent's programs.

**Two rules have one exception for it, on the same approval:**

- A program that is met across a boundary has its own repository. The connectors do not,
  and that is one of place: they still link none of the agent's packages.
- No other repository links code of this one. Weaver Web links `weaver-link`, and for
  its tests `weaver-connectors`, each at an exact commit. It links nothing else here.

**Two documents say what the connectors do.** What stands on the machine is said here:
the programs, their units, and how they are laid (`weaver-connectors-Spec` section 1).
What crosses the link, and what the connectors do with it, is said in `weaver-web-Spec`
in `toddwbucy/WeaverWeb`, sections 7.2, 7.4, 8.2 and 8.3 most of all. A section number
in a comment of this package ("Spec 7.2") is a section of that document as it stood at
d9da2c64c7970c68499cab904e8e555aad4f96a8, the commit the package came from. **An act
that changes such a behaviour writes the new text here** and names the section it
replaces, which Weaver Web then takes out, so that each behaviour has one place.

## 2. What this crate owns

- The two programs, and the commands `request` and `adopt` of each, by which it is
  enrolled. admin-con also has `pair`, and `setup` for the setup's own asks.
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
