# Stand-in SPU for live contract tests

`weaver-spu-stub` is a stand-in for `weaver-spu`. It speaks the SPU's two seams
with the floor's own wire types (`weaver-types`, `weaver-traits`) and answers
each generation with an emission whose size the turn's text names. A live test
uses it to put lines of a known size, up to about 8 MiB, into an agent's trace.
It reads no model file, touches no device and opens no network socket.

This tool builds outside the agent workspace, with its own `Cargo.lock`, as
`tools/ste-driver` does. The deploy scripts never build or install it. A test
names it for one agent with `create-agent.sh --spu <absolute path>`, which
writes it as that agent's `spu-binary`. A load does not run `check-model`, so
the declaration's model binding is never opened. A load does ask for the card's
driver and for as many cards as the declaration names. On a machine with none,
root writes the agent's `driver-folder` with the path of a folder that holds a
file `version` and a folder `gpus/0`, as `tools/trace-catcher` does.

## The size rules

- **The emission.** The last user message of a generation's delta is read (its
  text blocks, joined). The first `size:` in it that is followed by at least one
  decimal digit names the emission's length in bytes. Where none stands, or the
  delta holds no user message, the emission is 64 bytes.
- **The pattern.** The bytes are the 16-byte ASCII string `0123456789abcdef`,
  repeated from its first byte and cut to the length: byte `i` is
  `"0123456789abcdef"[i % 16]`. A reader regenerates the bytes from the length
  alone. `size:20` gives `0123456789abcdef0123`.
- **The request.** `model.request` stays small unless the same text also
  carries `request:<bytes>`: the request then carries a member `pad`, a run of
  the same pattern of that length. The request's other members are the turn's
  rendering (`role:` and text, one line per message), `template`, `sampling`
  and `stop`, shaped as the real SPU's.
- **The cap.** The emission and the pad share a budget of 8,126,464 bytes, the
  decode message bound (8 MiB, `DECODE_MESSAGE_BOUND`) less a 256 KiB margin
  for the rest of the frame. The emission is capped at the budget, and the pad
  at what the emission leaves. A count past `u64` reads as the cap. In the rare
  case that the turn's rendering is so large that the frame would still pass
  8 MiB, the pad and then the emission shrink by the overshoot until the
  `Generated` frame fits.
- **The call.** Where the text carries `call:<tool> <arguments>`, the answer's
  `content` holds one tool call: that name, and the rest of the text as its
  arguments, unread. The round that brings the tool's result back holds no user
  message, so it is answered without a call and the turn ends.
- **The content.** Without a `call:` the answer's `content` is empty, so the
  emission is carried once in the frame and `message.assistant` holds no block.
  No `token` stream is sent: the harness skips tokens and waits for `Generated`.

## The answer's limit on a serving run

A serving turn's answer carries the whole emission to the gate in one envelope
of at most 64 KiB (`MAX_ENVELOPE_BYTES`), its text JSON-escaped inside it. An
emission past about 48 KB does not fit. The turn then closes `stopped` with the
reason, the record holds the answer whole, and the run goes on. So a serving row
that wants its answer back keeps `size:` small and grows its lines with
`request:<bytes>`, which never reaches the gate. That limit is the worker's and
not the stub's.

## The seams

The stub follows `crates/weaver-spu/src/main.rs` and `channel.rs`:

- **Descriptor 3, the lifecycle channel** (`weaver-coordinator-spu-contract`
  sections 2 and 3). `Admit` answers `Admitted` and `Release` answers `Released`,
  each closing the exchange it answers. Every other directive answers
  `OutOfOrder`. The admit's `tunable-values` set the capacity
  (`context-capacity`, default 32,768) and the generation ceiling
  (`max-tokens-per-turn`, default 4,096). The stub never refuses an admit.
- **Descriptor 4, the decode socket** (`weaver-coordinator-spu-decode-contract`
  sections 1 to 3, and the segment series of `weaver-types-Spec` section 4.4).
  From the admit until the harness closes this end, the stub serves it alone.
  `Open` answers `Opened`, with one prefix token per identity message and the
  evidence the harness's open check reads. `AppendAndGenerate` answers one
  `Generated` (`finish` is `completed`), whose measurement names one output token
  that carries every byte of the emission. `Flush`, `Elide` and `MeasureDelta`
  answer against a resident count that grows by the delta's messages, one
  output token and the terminator. `Cancel` answers `AtRest`. `ReFeed` refuses
  `RefeedPermissionAbsent`, and any scale refuses `ScaleWithoutAdapter`.
- **The worker's death.** The stub arms its parent-death signal as it enters and
  then asks whether the worker's end is closed, as the real SPU does
  (`weaver-coordinator-Spec` section 2.2).
- **The exit.** The harness drops the decode end, sends `Release`, reads
  `Released` and drops the lifecycle end. The stub exits 0 when the lifecycle
  end closes. The argument vector may carry `--headroom-bytes <count>`, which
  is read and unused. Any other argument refuses to serve.

## Commands

Run from this directory:

```bash
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
cargo fmt -- --check
cargo build --release --locked
```
