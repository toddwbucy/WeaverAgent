# weaver-link - Spec

**Status:** MERGED. In `main` and the source of truth.

**Date filed:** 2026-12-29 **Document ID:** `weaver-link-Spec` **Implements:**
`weaver-link-PRD` **Editorial:** Per the Working Rules.

---

## 1. The package

`crates/weaver-link` came from `toddwbucy/WeaverWeb`, byte for byte, with its history
left there. It names its own edition and license, and inherits nothing from the
workspace.

**What crosses the link is said in `weaver-web-Spec`** in `toddwbucy/WeaverWeb`,
sections 7.2, 7.4, 8.2 and 8.3 most of all. A section number in a comment of this
package ("Spec 7.2") is a section of that document as it stood at
d9da2c64c7970c68499cab904e8e555aad4f96a8, the commit the package came from. **An act
that changes the language writes the new text here** and names the section it replaces,
which Weaver Web then takes out. A change of it takes two pull requests, one here and
then one in Weaver Web, which uses this package at an exact commit.

## 2. The copies it carries

Some of its fixtures also stand in this repository. They came as copies, so that every
byte could be compared with Weaver Web's:

- The four schema and query fixtures under `tests/fixtures/` are the same bytes as those
  of `crates/weaver-types/tests/fixtures/`.
- `tests/fixtures/weaver_board.py` is an older `loop-runner/weaver_board.py`, pinned by
  its digest.
- `src/schema_file/schema-file-6fc6f90c.md` is a copy of section 2.1 of
  `weaver-types-Spec`, read at the commit that its first line names. Its forty trace
  kinds hold `tool.files`, which no rule names. A server built before the kind refuses a
  rule that names it until it is built anew.

## 3. The lock file

Each library that the package brought stands in `Cargo.lock` at the version that Weaver
Web's lock file held. No package that stood here before changed its version, or a
version it depends on.

## 4. Tests

The package's own unit tests hold its behaviour. One test, `colour_probe`, is marked
`#[ignore]`: another test starts it in a child process.
