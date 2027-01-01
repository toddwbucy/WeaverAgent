# weaver-connectors - Spec

**Status:** MERGED. In `main` and the source of truth.

**Date filed:** 2026-12-29 **Document ID:** `weaver-connectors-Spec` **Implements:**
`weaver-connectors-PRD` **Editorial:** Per the Working Rules.

---

## 1. The package

`crates/weaver-connectors` came from `toddwbucy/WeaverWeb`, byte for byte, with its
history left there. It holds two programs, `gate-con` and `admin-con`, and depends on
`weaver-link` by its path.

**Who says what** is `weaver-connectors-PRD` section 1: this document holds what stands
on the machine, and `weaver-web-Spec` what crosses the link. Section 5 holds what this
repository changed there since the packages came.

**The deploy scripts build and lay the two programs**, with their three units
(`deploy/connectors.sh`): from the commit the stack is built from, by a cargo command of
their own, in `/opt/weaver-web/bin`. A carry set holds them. The three unit templates
came from Weaver Web, and every line that systemd reads but admin-con's
`TimeoutStopSec=` is as it was there. Their comments say what is true here.

**admin-con waits longer than the longest load.** Its own bound on a verb is 1,080
seconds unless `verb_bound_secs` names another. Admin has 900 seconds for a load unless
the agent's `load-bound-seconds` names another, and 120 more for the files of an agent
that elects a tool of shell-con's (`weaver-shell-con-Spec` section 12.3). Past its bound
admin-con answers `unknown`, and a load that still succeeds would read as one that
failed. Whoever raises `load-bound-seconds` raises `verb_bound_secs` with it, and then
the grace. A test reads the four numbers where they stand.

**A longer grace needs a drop-in, and no tool writes it.** admin-con's unit gives a stop
1,260 seconds, the default grace of 1,200 and 60 more. Where an agent's
`stop_grace_secs` is set above 1,200, systemd would end admin-con before its grace is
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

### 1.1 The three units

`deploy/units/` holds a template of each. The operator's rulings of 2026-10-02 and
2026-10-03 give each connector an account of its own. Weaver Web's Spec said the reasons
below until the move.

| Unit | What it does |
| --- | --- |
| `weaver-web-admin-con@.service` | runs admin-con for one agent |
| `weaver-web-gate-con@.path` | waits for gate-con's config and then starts its service |
| `weaver-web-gate-con@.service` | runs gate-con for one agent |

**One file serves every agent of the machine.** The instance is the agent's name, so
each agent's connectors start, stop and fail apart. **It is the name as written, never
escaped**: the units read `%i` and never `%I`, which turns a dash into a slash. With
`%I` an agent `my-agent` would read its config at `my/agent` (measured on 2026-12-12).

What the two services carry, and why:

- **`User=` and `Group=`**: the connector's own account and its group. Its config and
  its key are root's files, `0640`, and it reads them by that group.
- **`UMask=0077`**: what a program creates is its own alone.
- **`After=network-online.target`**, wanted as well: each connector dials Weaver Web.
- **`Restart=on-failure`, after 5 seconds**: a connector that ends on a fault comes
  back. One that was asked to stop stays stopped.
- **No setting for a log**: each program writes to standard output, which goes to the
  journal, each event with its level.

**gate-con starts when its config appears, and not before.** The loop's install lays the
config (`weaver-admin-Spec` section 4). The path unit's `PathExists=`, the service's
`ConditionPathExists=` and its `--config` read one and the same path. So a start with no
config is skipped and does not fail.

**admin-con's service has three lines more:**

- **`KillMode=mixed`**: a stop signals admin-con alone. It is the one that knows whether
  a verb is under way, and it decides how long to wait, within its grace.
- **`TimeoutStopSec=1260`**: the default grace and 60 seconds, so that systemd never
  cuts the grace short.
- **`Environment=PATH=`**: from the time when admin-con ran sudo and found it by `PATH`.
  It runs no program today, and the line stayed as it was.

**The connectors' units close nothing that the agent needs open**: no new privileges
denied, no smaller set of root's capabilities, no filter of system calls, no private or
read-only view of the files, and no `Limit...=` of any kind.
`weaver-admin-operator-contract` section 2 asks that of whoever starts admin. That was
admin-con until the `weaver-admin` service took its place, and by section 8 of that
contract the duty is the service's now. The connectors' units are as they were. To close
more in them is an act of its own.

**The names keep `weaver-web`** in the units and in `/opt/weaver-web` and
`/etc/weaver-web`: the move changes no name, account or folder.

### 1.2 How a connector gets its config

**By pairing, and in no other way that a tool offers.** The setup's walk runs
admin-con's `request`, `pair` and `adopt`, and the loop's install runs gate-con's
(`weaver-admin-Spec` section 4). Weaver Web's staging tool laid the two configs by hand
until the move, for an agent that was registered and not paired. It does so no more, and
nothing here takes that over.

### 1.3 No hello without the ceiling

**admin-con says its hello only when the service has answered `grants`.** The hello
declares what the service lets it ask, and Weaver Web holds that for the whole
connection. An answer that names no line is an answer, and the hello goes out with it.
**An ask that fails, or that passes its bound, is none.** The attempt ends there and
admin-con tries again on its backoff. Before, it declared that nothing is granted, so an
agent whose service came up a moment later could not be loaded from the page until the
connection broke.

The first failure of a stretch is one entry, `ceiling_not_read`, which Weaver Web gets
once the connection stands. **One limit:** where the service refuses the ask each time,
admin-con never connects, and the reason is in the machine's journal alone.

### 1.4 The look after a first load

After the first load through admin-con the operator can read each of the agent's
processes in `/proc/<pid>/cgroup`. Each must stand in the agent's own scope
(`weaver-admin-Spec` section 6.1), and none in a connector's unit.

## 2. The copies it carries

They came as copies, as `weaver-link-Spec` section 2 says of its own:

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

## 5. What changed since the packages came

These eleven rules go beyond `weaver-web-Spec`, or say what it left open (#989, and
toddwbucy/WeaverWeb#11 for the tenth). None changes a word that a connector and the
server speak.

1. **A dial that is not admitted reads the config and the key again before the next
   one**, whatever ended it, a refusal's frame of any word among them. A server that
   refuses the connector's certificate in the handshake says so in no frame, so an
   expired one was read as a lost link. A new config then needed a restart.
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
   ask that comes in the wait is answered `not_started`, a `trace_full` among them, but a
   verb outside the ceiling is answered `outside_ceiling`, as at any other time. A
   transfer asked in the wait ends `failed` and is not begun.
6. **An election may name every kind that the tee sends**: the trace's kinds less
   `save_point`, `admin.act` and `tool.files`. A test reads them from the agent's
   source. A trace filter rule may name `reply.ended`, `replay.fed`, `replay.changed`,
   `consult.request` and `consult.output`, and may not name `tool.files`, as the agent's
   own reading of a rule takes it.
7. **A line of a read that does not parse, or is past its bound, is admin-con's
   `fault`**: a loop's read, the list of the loops and the prompt's read. A read changes
   nothing, so its outcome is known. A lost connection and a line cut short are still
   `unknown`, and so is every such line on a verb's connection, since the verb may have
   run. `show` and the save points' read go by a verb's connection and answer `unknown`
   too.
8. **A step down is kept only where `version_unknown` comes again after it.** The first
   refusal names no instance, so a service replaced before the lower opening would be
   held below its own version until one side restarted. Once the lower version opens,
   the connector's own is asked once more. An `open` there is used. A `version_unknown`
   keeps the lower version for the instance that opened at it. Any other end keeps
   nothing, and the next opening asks again. That is one more dial for each step down.
9. **The bound of the drain before a verb is held by a test** (`weaver-web-Spec` section
   7.11). No socket stays readable for as long as that takes, so the drain is written
   over a trait of the feed's source, and the test gives it a source whose read is
   always ready. Both of the drain's loops must end at the bound. It changes no
   behaviour. **As a drain begins, admin-con says so in its log at debug**, before the
   first read. So a test of a stop against a drain waits for that line, and not for a
   time.
10. **The writer's queue holds at most one large frame**, counting the one being written
    (`weaver-web-Spec` section 7.2). A large frame is an `event` or a `feed`, judged by
    its kind and never by its length. A trace frame can be near 4 MiB, so a queue of
    sixteen could hold a verb's answer past its deadline on a slow line. The order of
    all frames is unchanged, since an answer must not overtake the trace that stands
    before it. The wait for a large frame's turn has no bound of its own: the writer
    holds each write to the cadence, and its end ends the wait at once. So in the replay
    an answer waits behind at most the large frame being written and one more that
    admin-con's loop had in hand, besides the small frames queued and what the socket
    holds unsent. The second one is there since that loop reads no ask while a send
    waits. What goes ahead of an answer by the trace's order is not bounded by this
    rule.
11. **The feed's opening holds the ordinary asks as the trace's does** (#1168,
    `weaver-web-Spec` section 7.2): until the server reports that a `show` asked after it
    has landed. The feed's door does not open while a hold stands.
