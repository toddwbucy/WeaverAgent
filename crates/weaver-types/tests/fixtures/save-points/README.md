# The save-point corpus

One corpus, two readers: `weaver-state`'s `SavePoint::parse` and `weaver-admin`'s
`save_points::judge` are hand-written readers of one format, `weaver-state-Spec`
section 3, and admin links no interior crate, so each crate's test reads every file
here and asserts the verdict `verdicts.txt` gives it (`sound` or `refuses`). A reader
that admits what the other refuses fails its own test, which is the drift this corpus
pins. `sound.save-point` is the format exactly as the member writes it, and
`run-at-bound` is sound at an edge; each other file is malformed one way, named by its
file name.
The corpus grows by the case that showed the readers apart: `nonce-wall-clock-overlong`
is a wall clock of digits past an unsigned 64-bit count of nanoseconds, which one reader
admitted and the other refused until both held it to what a clock can be.
The `run-*` and `schema-*` cases came with the operator's ruling of 2026-10-08 on #1:
a run of at most 128 printable ASCII bytes and a schema of exactly 64 lowercase hex,
each malformed file sound but for that one rule, so both readers refuse it for that
rule alone. `run-at-bound` is the edge they meet at, a run of exactly 128 bytes;
`run-control-1f` and `run-control-7f` are the control bytes either side of the printable
range, and `stamp-not-utf8` a stamp line holding a byte no UTF-8 reading admits.
`stamp-nine-members`, `stamp-member-missing`, `sequence-wrong-type` and
`turn-wrong-type` hold the stamp line to exactly the format's eight members, each of
its type. The format went to version 2 when the operator's rulings of 2026-12-11 brought
`schema-file` into the stamp: `schema-file-short`, `schema-file-long` and
`schema-file-uppercase` hold it to exactly 64 lowercase hex as the schema digest is
held, `version-one` is a sound file of version 1, which both readers refuse as another
format, and `version-wrong` names version 4 and is otherwise sound at version 3. `nonce-extra-member` holds the nonce to exactly its three members (#99,
area 1 review): a fourth refuses in both readers. Every case's check line is the check over its own bytes, so each refuses
for its named rule and never for its check.

Version 3 adds one member, `files`: the SHA-256 of the list of the agent's files, 64
lowercase hex, or `null`. The member writes version 3 alone, and version 2 still reads
with exactly its eight members, so `sound` stays a version 2. `sound-three` names a list
and `sound-three-none` none. `three-without-files` and `two-with-files` each carry the
other version's members, `three-nine-members` a foreign ninth in the place of `files`,
and `files-short`, `files-long`, `files-uppercase` and
`files-wrong-type` hold the list's name to its one shape.

**How they are made.** A file is its stamp line, its check line and the image, each line
ended by one newline. The check line is `{"check":"<hex>"}`, the sha256 of the stamp
line, its newline and the image. A new case takes `sound`'s stamp and image, changes the
one thing it is named for, and takes the check over its own bytes.
