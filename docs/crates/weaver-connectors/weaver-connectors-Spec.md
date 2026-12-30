# weaver-connectors - Spec

**Status:** MERGED. In `main` and the source of truth.

**Date filed:** 2026-12-29
**Document ID:** `weaver-connectors-Spec`
**Implements:** `weaver-connectors-PRD`
**Editorial:** Per the Working Rules.

---

## 1. The package

`crates/weaver-connectors` came from `toddwbucy/WeaverWeb`, byte for byte, with its
history left there. It holds two programs, `gate-con` and `admin-con`, and depends on
`weaver-link` by its path.

**Weaver Web's Spec is still the authority on behaviour**, on the operator's approval of
the move of 2026-12-29. The sections that the code's comments cite (7.2, 7.4, 8, 8.1,
8.2 and 8.3 most of all) are sections of `weaver-web-Spec` in `toddwbucy/WeaverWeb`, and
not of a document here. A later act of the move says where that text stands. Until then
this repository changes nothing in the package.

**Specified, not yet built:** the deploy scripts build and install the two programs.
Until that act no carry set holds them and no script places them.

## 2. The copies it carries

**They stay copies in the move**, as `weaver-link-Spec` section 2 says of its own:

- `tests/fixtures/service-transcript.ndjson` is the same bytes as
  `crates/weaver-admin/tests/fixtures/`' own.
- `tests/fixtures/trace-feed/` was derived from an older
  `tools/trace-catcher/fixtures/`, with the kernel's name taken out of each first line.
  Its `SOURCE.txt` names the commit.

## 3. The guards

Weaver Web's own tests held these rules over the packages' sources. Here they stand
outside the packages, in `crates/weaver-admin/tests/connectors.rs`, so that the packages
stay as they came:

- A test's folder, socket and log are made through one helper alone.
- No test writes a program that it runs: the kernel can refuse to start one that
  another thread's child still holds open.
- No file runs a program with root's authority, calls the setuid family, gives a child
  another account or sets such a mode bit.
- No file holds a text with the shape of a provider's key.
- No program turns the stand-ins on, and they do not change whose files a connector
  reads.
- **No package of the agent takes a library that the connectors brought.** What both use
  is a written list, and it is those that the agent used already. `weaver-spu` is read
  with both of its engines.
- **The agent's programs are never built in one command with the two packages**, by a
  script, the runbook or CI: cargo would join the features that both ask for, and the
  programs would come out with other bytes (measured on 2026-12-29).

**Every time bound of tokio's in the two packages stands on a list with its reason**, in
`crates/weaver-admin/tests/connectors_time_bounds.rs`. A new one, or one that goes or
moves to another function, fails that test.

## 4. Tests

The package's own tests need `python3`, `ldd` and `cargo` on the machine, and every
library of the lock file fetched, since one of them reads the whole graph offline.
