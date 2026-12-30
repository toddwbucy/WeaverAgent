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
section 5 holds what this repository changed since the packages came.

**The deploy scripts build and lay the two programs**, with their three units
(`deploy/connectors.sh`): from the commit the stack is built from, by a cargo command of
their own, in `/opt/weaver-web/bin`. A carry set holds them. The three unit templates
came from Weaver Web byte for byte as the package did, and stay so for as long.

**One rule for a file that stands already.** The stack record's `connectors` holds the
sha256 and the path of each of the five files that an install laid.

| What stands at one of the five names | An install or an update | A take-down |
| --- | --- | --- |
| nothing | lays the file | nothing to do |
| the file the record names, with its digest | replaces it where the new one differs | removes it |
| the very file the run would lay, root's, in no record | leaves it, records it, and says that it is the stack's from now on | removes it, since it is recorded |
| one of the two programs alone, in no record | refuses before any change | leaves it |
| anything else | refuses before any change | leaves it |

**The two folders are judged first**: one that a principal other than root could write
in refuses before any change.

An update restarts the connectors that run where one of the five files changed, and its
plan names them, since a running agent's chat is cut for a moment. It fails where one of
them does not stay up, and an update that fails puts back what stood.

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

## 5. What changed since the packages came

These six rules go beyond `weaver-web-Spec`, or say what it left open (#989). None changes
a word that a connector and the server speak.

1. **A dial that is not admitted reads the config and the key again before the next one**,
   whatever ended it. A server that refuses the connector's certificate in the handshake
   says so in no frame, so an expired one was read as a lost link. A new config then needed
   a restart.
2. **Each line of a `show` has the bound that a listing's line has.** A service that stops
   answering no longer keeps the one invocation slot.
3. **A dropped verb is `unknown` where another run has ended since.** The service keeps its
   last end alone, so the verb may have run and ended before that one. `not_started` is
   answered only where no run's id was named and the last end is the one that stood before
   the ask.
4. **A `from` and a `taken` have a bound**, the one of the service's answers. Past it the
   trace connection ends, and the next one asks again.
5. **A stop that waits for a verb still reads the link**, so what the server stored goes to
   the service as a `taken`. Under `hold` with a full buffer an `unload` ends only then. An
   ask that comes in the wait is answered `not_started`.
6. **An election may name every kind that the tee sends**: the trace's kinds less
   `save_point` and `admin.act`. A test reads them from the agent's source. A trace
   filter rule may name `reply.ended`, as the agent's own reading of a rule takes it.
