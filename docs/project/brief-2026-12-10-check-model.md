# Brief: check-model, the code of the precision act

Act of 2026-12-10, one pull request into `main`, the code that #750 (the precision act,
documents only) left to follow, on the operator's rulings of 2026-12-08 and 2026-12-09.

#750's body names it: "The code follows in its own act: the parser, admin's check-model
line, the service's version 5, create-agent.sh's operator rule, the runbooks' declaration
examples and the declaration fixtures." Weaver Web's side is on its `main`: it sends the
version 5 ask `check_model` at pairing and gates the pairing's confirm on `ModelChecked`.

## What this act makes true

- **The parse takes the base's digest and precision** (`weaver-types-Spec` section 2).
  `ModelBinding` gains `sha256`, one digest or a list, and `file-type`, one of `bf16`,
  `f16` and `q8_0`. Both are required on the serving decode binding and optional on the
  diagnostic one. Either refuses `BadValue` on the classify binding and on the STE100
  binding.
- **The wire carries the check's answers** (`weaver-types-Spec` section 4):
  `ModelChecked`, and the refusals `ModelMismatch` and `ModelUnread`.
- **Admin answers `check-model <agent>`** (`weaver-admin-Spec` sections 2 to 4, the
  model's check at pairing). It runs only while the agent is down, under the invocation
  lock. It reads the declaration's serving base beneath one models root, opening every
  file beneath a descriptor held on that root, and judges custody before any read. It
  reads each file once: the precision from the header, then the bytes' SHA-256. Either
  mismatch refuses `ModelMismatch`. It writes one `admin.log` line and starts nothing.
- **The service speaks version 5** (`weaver-admin-operator-contract` section 8.13): the
  sixteenth grant, `check-model`, and the ask `check_model`, a verb ask by that line.
- **`create-agent.sh`** writes the `check-model` line into the operator's sudo rule, and
  not into the observer's. It takes the base's digest and precision as flags and writes
  them into the declaration, reading no model file.
- **The runbooks' declaration examples and the declaration fixtures** carry both members,
  at 16 bits.

## The Spec's two readings, settled with the Planner

Eight points of #750 read two ways. The Planner agreed each recommendation on
2026-12-10. The pull request names each as a Spec election with the sentence it settles:

1. `create-agent.sh` takes `--sha256` and `--file-type`, shape-judged, reading no model.
2. `ModelUnread`'s `reason` is a closed list of words, named in the operator contract's
   section 8.13.
3. `found` is the decimal `general.file_type` for a GGUF, the sorted distinct dtypes for
   safetensors, and the two counts for a digest of the wrong shape.
4. The digest list's shape is judged before any read, a `file-type` mismatch refuses at
   once, and the digests are compared after the last file.
5. The check is a library function over its roots, the owner standing for root, the
   directory the ancestors are judged from and the agent's ids. The binary passes the
   fixed values, and no environment variable reaches the root program.
6. `<prefix>` is the agent root's worker binary's prefix, as the loop's grant is found.
7. "Can write" is the mode bits against the agent account's uid and groups, and an
   access ACL on a file or directory of the artifact refuses `custody`.
8. The SPU's container selection, split pattern, canonical walk and GGUF header read are
   duplicated in admin, which links no organ. Moving them to the floor is an issue filed
   after the merge.

## What this act does not change

- Any agent's precision. The first agent stays at 16 bits.
- The SPU's admission, which adds no check for the two members, and the weights hash,
  which stays BLAKE3 and the record's identity.
- `validate` and the load's inventory, which still open no model file. No other root
  read is added.
- The trace's own payload vocabulary.
- The classify binding, which carries neither member until the classify act.
