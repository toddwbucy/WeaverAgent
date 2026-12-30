# weaver-link - Spec

**Status:** MERGED. In `main` and the source of truth.

**Date filed:** 2026-12-29
**Document ID:** `weaver-link-Spec`
**Implements:** `weaver-link-PRD`
**Editorial:** Per the Working Rules.

---

## 1. The package

`crates/weaver-link` came from `toddwbucy/WeaverWeb`, byte for byte, with its history
left there. It names its own edition and license, and inherits nothing from the
workspace.

**Weaver Web's Spec is still the authority on behaviour**, on the operator's approval of
the move of 2026-12-29. The sections that the code's comments cite (7.2, 7.4, 8, 8.1,
8.2 and 8.3 most of all) are sections of `weaver-web-Spec` in `toddwbucy/WeaverWeb`, and
not of a document here. A later act of the move says where that text stands. Until then
this repository changes nothing in the package.

## 2. The copies it carries

Some of its fixtures also stand in this repository. **They stay copies in the move**, so
that every byte can be compared with Weaver Web's:

- The four schema and query fixtures under `tests/fixtures/` are the same bytes as those
  of `crates/weaver-types/tests/fixtures/`.
- `tests/fixtures/weaver_board.py` is an older `loop-runner/weaver_board.py`, pinned by
  its digest.
- `src/schema_file/schema-file-c820ed3f.md` is a copy of section 2.1 of
  `weaver-types-Spec`, read at the commit that its first line names.

## 3. The lock file

Each library that the package brought stands in `Cargo.lock` at the version that Weaver
Web's lock file held. No package that stood here before changed its version, or a
version it depends on.

## 4. Tests

The package's own unit tests hold its behaviour. One test, `colour_probe`, is marked
`#[ignore]`: another test starts it in a child process.
