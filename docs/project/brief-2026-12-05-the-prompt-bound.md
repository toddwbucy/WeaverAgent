# Brief: the prompt bound counted on its escaped form (#743)

Act of 2026-12-05, one pull request into `main`, on the planning seat's rulings of
2026-12-05 (01:48 and 02:24 UTC) on #743.

## What was found

`seed` admitted a prompt of up to 262144 bytes. The enter that carries it to the
harness crosses one coordination envelope of 64 KiB (`MAX_ENVELOPE_BYTES`), as JSON,
beside the enter's other members. So a prompt of roughly 60 KiB or more was laid in
`prompts/`, and then refused at the send as `DescriptorsUnusable` after the worker
stood. Nothing was published, and nothing was seated.

## What this act makes true

- **The characters.** A prompt holds no control character (Unicode category Cc, U+0000
  to U+001F and U+007F to U+009F) but tab, line feed and carriage return. Any other is
  refused `PromptRefused` naming `encoding`.
- **The bound.** A prompt's escaped length, the bytes of its JSON string form with the
  quotes excluded, is at most 32768, else `frame`. The contract writes the rule in words,
  with three worked lengths, so a connector computes the same number.
- **The backstop.** Before any lock and before the copy is laid, `seed` renders the
  widest enter that carries the prompt. Past one envelope, it refuses `frame`. The
  enter carries the declaration's digest, not its text, so this catches a declaration
  whose session name, which the grammar does not bound, carries the enter past it.
  It is judged again under the run lock, before the copy is laid.
- **Kept copies read within 262144 bytes**, the bound `seed` admitted before this act,
  so a copy an earlier build kept still reads back.
- `weaver-types` holds the rule once (`prompt_admits`, `prompt_escaped_length`,
  `PROMPT_ESCAPED_BOUND`). Admin, the harness and the service's `install_prompt` frame
  (1 to 32768 raw) follow it.

## Decisions (the planning seat's, 2026-12-05)

| # | Decision |
| --- | --- |
| 1 | A fixed bound the operator can predict, 32768, counted on the escaped form, in place of 262144 |
| 2 | Control characters but tab, line feed and carriage return refused `encoding`, the whole of Cc, so the count holds five two-byte escapes |
| 3 | The render check at step 2 stays as the backstop, refusing `frame` |
| 4 | The test: a prompt of 16384 quotes, exactly 32768 escaped, beside the largest declaration the tests carry, fits and seeds, with the enter's size measured. One escaped byte more refuses `frame`, a control character `encoding`, and a declaration past the render check `frame`, with nothing laid |

Decision 4 was written on the reading that the enter carries the declaration's text. It
carries the declaration's digest, 64 characters whatever the file's size (found in
review on 2026-12-05). So the measurement carries a digest, and the backstop's test
widens the enter by the declaration's session name, which the grammar does not bound.

## Out of this act

- A larger prompt by a segment series or a descriptor (#743's later section). Each
  needs a Spec section, with a state table, first.
- Weaver Web's prompt box, which pins the rule from the contract's words.
