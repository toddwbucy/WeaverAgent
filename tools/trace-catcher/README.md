# The trace catcher

The contract test of `weaver-admin-operator-contract` section 8.5: a catcher that
speaks to the weaver-admin service as Weaver Web's will, and judges what it receives
against the contract's text. Python, standard library alone, sharing no type and no
code with the service (`test_manifest.py` pins that).

It is a live instrument, like `tools/identity-run`. It never runs in the gate. Its own
unit tests run with no service:

```bash
for t in tools/trace-catcher/test_*.py; do python3 "$t" || break; done
```

## What is here

- `feed.py`: the feed's shapes and its chain (section 8.5.1). It checks the chain over
  the bytes received, never a line parsed and written again.
- `wire.py`: one connection to the service's socket (section 8.2). Every line sent and
  received is kept by the row's recorder.
- `fixture.py`: the fixture format, one ndjson file per row under `fixtures/`.
  - Line 1 is a header naming the row, its contract lines and the service's instance.
  - Each further line is one step: a line sent or received, a connection's connect,
    end or close, or a remark.
  - A line's bytes are kept as segments. A run of the stub SPU's pattern
    (`0123456789abcdef` repeated, byte `i` being `PATTERN[(phase + i) % 16]`) is kept
    by its length, so a line of 8 MiB keeps a few hundred bytes. Each step's length
    and sha256 prove the bytes regenerated.
  - No host name, path or account goes in a fixture.

## What is to come

The rows (one named test per row of the clause list, its ID in the name) and the
driver that runs them. The driver plans by default, and with `--apply` it acts on a
target host named by a flag or an environment variable, never in this repository. It
copies the built binaries, the stub SPU (`tools/spu-stub`) and this catcher there, lays
the service with the repository's own scripts, runs the rows, brings the fixtures back
and tears down at the end.
