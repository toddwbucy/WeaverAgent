# weaver-connectors - Spec

**Status:** MERGED. In `main` and the source of truth.

**Date filed:** 2026-12-29 **Document ID:** `weaver-connectors-Spec` **Implements:**
`weaver-connectors-PRD` **Editorial:** Per the Working Rules.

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

**The deploy scripts build and lay the two programs**, with their three units
(`deploy/connectors.sh`): from the commit the stack is built from, by a cargo command of
their own, in `/opt/weaver-web/bin`. A carry set holds them. The three unit templates
came from Weaver Web, and every line that systemd reads is as it was there. Their
comments say what is true here.

**A longer grace needs a drop-in, and no tool writes it.** admin-con's unit gives a stop
1,140 seconds, the default grace of 1,080 and 60 more. Where an agent's
`stop_grace_secs` is set above 1,080, systemd would end admin-con before its grace is
over, with a verb in flight. So whoever raises it also lays, as root,
`/etc/systemd/system/weaver-web-admin-con@<agent>.service.d/stop-timeout.conf` with
`[Service]` and `TimeoutStopSec=` at the grace plus 60, and runs `systemctl
daemon-reload`. `<agent>` is the name as written.

**One rule for a file that stands already.** The stack record's `connectors` holds the
sha256 and the path of each of the five files that an install laid.

| What stands at one of the five names | An install or an update | A take-down |
| --- | --- | --- |
| nothing | lays the file | nothing to do |
| the file the record names, with its digest | replaces it where the new one differs | removes it |
| the very file the run would lay, root's, in no record | leaves it, records it, and says that it is the stack's from now on | removes it, since it is recorded |
| one of the two programs alone, in no record | refuses before any change | leaves it |
| anything else | refuses before any change | leaves it |

**The two folders are judged first**, by every name on the way to them as it is written:
one that a principal other than root could write in refuses before any change, and so
does a link that such a principal could turn, or a file where a folder should be.

An update restarts the connectors that run where one of the five files changed, and its
plan names them, since a running agent's chat is cut for a moment. It fails where one of
them does not stay up, and an update that fails puts back what stood and starts again
each connector that ran before it.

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
- No test writes a program that it runs: the kernel can refuse to start one that another
  thread's child still holds open.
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
