# The trace catcher

The contract test of `weaver-admin-operator-contract` section 8.5: a catcher that
speaks to the weaver-admin service as Weaver Web's will, and judges what it receives
against the contract's text. Python, standard library alone, sharing no type and no
code with the service (`test_manifest.py` pins that).

It is a live instrument. It never runs in the gate. Its own
unit tests run with no service:

```bash
bash -c 'for t in tools/trace-catcher/test_*.py; do python3 -I -B "$t" || exit 1; done'
```

## What is here

- `feed.py`: the feed's shapes and its chain (section 8.5.1). It checks the chain over
  the bytes received, never a line parsed and written again.
- `wire.py`: one connection to the service's socket (section 8.2). Every line sent and
  received is kept by the row's recorder.
- `fixture.py`: the fixture format, one ndjson file per row under `fixtures/`.
  - Line 1 is a header naming the row, its contract lines and the service's instance.
  - Each further line is one step: a line sent or received, a connection's connect,
    shut, end or close, or a remark.
  - A line's bytes are kept as segments. A run of the stub SPU's pattern
    (`0123456789abcdef` repeated, byte `i` being `PATTERN[(phase + i) % 16]`) is kept
    by its length, so a line of 8 MiB keeps a few hundred bytes. Each step's length
    and sha256 prove the bytes regenerated.
  - No host name, path or account goes in a fixture. The machine's uids, pids and
    gids are stood in as `<uid>`, `<pid>` and `<gid>` when it is written, in the
    lines' bytes and the notes, and a final note says so: a line that carried one no
    longer hashes to the next line's `prev`. The row's own checks judged the bytes as
    received.

- `standins.py` and `stand-ins/`: the two stand-in files a test machine with no NVIDIA
  driver needs, so `install-carry.sh` installs the real carry set there.
  - `libcuda.so.1` is built from `stand-ins/libcuda.c`: it defines nothing and carries
    the soname alone. Plain `ldd` resolves libraries and binds no symbol, so the
    carried SPU resolves against it. The SPU is placed but never run, because each test
    agent names the stub SPU.
  - `nvidia-smi` prints one fixed line, names no driver version and exits 9.
  - The place step lays a stand-in driver's folder at `/var/lib/weaver-ct-driver`, with
    `version` and one card, and the driver names it in each test agent's root as
    `driver-folder`, so admin's load finds the card the declaration asks for.
  - Neither is ever part of a carry set. The driver's place step lays them in
    `/usr/lib64` and `/usr/local/bin`. It judges both places before it lays either and
    refuses where a file stands at one. Its remove step takes away only a file whose
    sha256 is the one placed. Each fixture's header names them with the sha256 that
    `live.py` measures at their places when the rows begin, and the rows refuse to run
    where those are not the ones built.
  - `test_standins.py` needs `gcc`, `readelf` and `ldd`, as the machine that builds the
    set has them.

## The live rows and the driver

- `live.py` is the rows' common ground and their runner, run as root on the test
  machine. Each row is one test method, `test_<ID>_<name>`, with the clause list's ID
  and name. Its fixture is written whether it passes or fails.
  - A connection as another uid is made by a child process that takes that uid and its
    groups, connects, and passes the socket back. The service judges the peer by
    `SO_PEERCRED`, which the kernel fixes at the connect.
  - The global checks run at each row's end, over every connection's received bytes:
    each `refused` is one of section 8.2's words with a `detail`, each trace line after
    `open` is a feed line, `gone`, `idle` or `refused`, no line follows a `refused` on
    a trace connection, the feed lines pass `feed.check_feed`, and an intake carries
    `hold` and `go` alone.
- `rows_service.py` holds the rows on the service alone: A01 to A11 and A13 to A15,
  F01, E06, E15, T01, T02, T04, T05, T12, T14, M05 and N01 to N03, with cta1 and cta2
  made and never loaded. T14 asks `trace_full` for a name of
  no agent, which is refused `agent_unknown` (section 8.5.4).
- `rows_inject.py` holds the injector's rows, I01 to I10. Root's own intake writes a
  worker's lines under a name of no agent (`ct-i01`, ...), and reads or leaves unread
  the service's `hold` and `go`. I06, I07 and I10 set `trace_full`, so they write under
  cta1, each after a restart of the service, which gives each a feed of its own. I04
  is conditional: it skips, and says so, where the kernel does not fail the service's
  read.
- `rows_loaded.py` holds the rows with cta1 loaded and serving: A12, F02 to F11, E01
  to E05, E07 to E14, E16, M01 to M04, M06, P01, P02, T03, T06, T07 (both halves, so
  its one fixture holds them) and T08.
  - Each row starts from a new instance: cta1 unloaded, then the service restarted.
    The class cleanup settles cta1 after the last row, so a row that failed while it
    served leaves nothing loaded for the take-down.
  - A feed item is `("feed", n, body name, raw)`, and a line's `prev` is read off its
    bytes.
  - `live.Agent` stands the agent up by the repository's own verbs on a control
    connection as the connector: `install_loop` lays the harness's echo wires (carried
    in the bundle as `catcher/loop-echo.py`), then `load`. `unload`, `force-unload`
    and `show` take it down and read it. Every answer is noted in the fixture, so a
    load that refuses names what it needed.
  - What a live session settles is read and noted, not assumed: which event is the
    load's first line (F02), and the distance from the load's ask to `started` (F10).
    F10 asserts what section 8.5.1 fixes: `started` falls from the ask's second to
    the second after the load answered.
  - F09 kills the run's worker, the constituent of `show`'s answer whose command is
    `worker`. E12 and E16 hold a reader that takes nothing, with a turn whose
    `model.request` is padded past what a Unix stream socket queues, and wait for its
    close by the hang-up the kernel reports. P01 stops the service, taking every line,
    and receives the run's `end` `stopping`, then starts it again. P01 and P02 run
    after every other loaded row (`live.ordered`), as the brief orders them.
- `rows_buffer.py` holds the buffer's rows, B01 to B14, and T09 to T11, which start
  from a full buffer (sections 8.5.2 and 8.5.5).
  - **Each row makes its own fill**: it sets `trace_full` before the load, loads cta1
    or cta2 from a new instance, and fills by turns through `pump.py`. One fill shared
    by a group of rows would make each row's result depend on the row before it.
  - B11 to B13 need one turn that writes more than the 8 MiB room. The stub's largest
    turn writes about 7.75 MiB (its budget less the emission), so they probe their
    condition and skip, naming the bytes one turn wrote, where the turn completes. A
    turn that completed with fewer bytes written than its pad, and no gap, lost lines
    silently, and fails the row in place of the skip. **Live, with the stub as it
    stands, B12 and B13 always skip**: no live session runs them until the stub's
    budget moves, which is a later act.
  - T09 frees at least 4 KiB by `taken` and asks for its change again for up to ten
    seconds: nothing orders a `taken` on the trace connection before an ask on a
    control connection.
  - B07 is the row as the planning seat changed it on 2026-12-18: the load at the
    smaller size succeeds, since its act records pass the kernel's socket buffer while
    the service reads none, its `run` names 33554432, and no turn begins until a
    `taken` brings the bytes held to 16 MiB or less. The refusal is I05's and I08's.
  - B04 counts the driver's turns, then at most the graceful leave's own wind-down
    turn (`weaver-coordinator-Spec` section 6), which every graceful unload runs and no
    dialer asked. A refusal is read as admin answers it, `{"kind":
    "descriptors_unusable"}`, with the service's `word` where the service refused the
    intake. T10's fixture is older than that member.
  - The fixtures of the buffer's rows and the restarts' are CT4's first live
    session's, 2026-12-20, one per row from this branch's catcher: 16 of the 19 pass,
    and B11 to B13 skip, the stub's largest turn writing 8130081 bytes.
  - B12 follows section 8.5.5 as the ruling of 2026-12-18 left it: the service drops
    nothing, the intake stands until its lines are taken, and the next load is
    refused `busy`.
  - The class cleanup takes every line held and settles cta1 and cta2, so no row
    leaves an agent held for the next.
- `pump.py` is the fill: `hold` past the size less 8 MiB, `go` at half, turns padded
  4 MiB at a time, the last landing a guard under the mark where the row names a level
  to cross toward. Its `Tail` reads one trace connection on its own thread and counts
  the bytes held, each line with its newline, as section 8.5.2 counts them.
- `rows_restart.py` holds N04 (a restart while loaded: the run ends `stopping`, the new
  instance's feed starts at `n` 1, and the next load's `load` event names the run that
  had no clean unload) and T13 (the service's ceiling, `--trace-buffer`, set by a
  systemd drop-in on its unit to each of three values).
  - The worker outlives the restart, as it is admin's and not the service's, and
    stands until its next record fails. N04 drives a turn after the restart, so the
    run ends at its own failed record: the turn is not answered, `show` reads
    `unloaded` or `absent` within 30 seconds, and the settle after runs no verb. An
    agent that serves on past the restart fails the row, and the next load's `reset`
    names `no-clean-unload`. The double keeps the worker standing in the same way.
  - T13 sets each run's buffer to the ceiling before it loads, so it checks that the
    flag sets the ceiling and that a run names its size, and checks more weakly than
    the clause that a run with no size set takes the ceiling.
  - `dropin.py` lays the drop-in and removes it. It lays one text of three, naming
    the unit's own binary as systemd reads it, refuses to overwrite a file it did not
    lay, and removes only the file whose sha256 it laid, so T13's cleanup restores the
    unit's own ceiling whether the row passes or fails. The removal and the
    `daemon-reload` stand in a `finally` around the cleanup's settle, so a settle that
    fails leaves no drop-in laid.
  - The buffer and restart rows run after P01 and P02, the restart rows last, since
    each moves the service under every other row.
- `service_double.py` and `test_rows.py` run every loaded, buffer and restart row's
  body offline against a double of section 8: the control socket's verbs, the feed
  and its buffer (`hold`, `go`, `mark_gap`'s drops and gaps, the room above the
  largest size, `buffer_full`, `buffer_refused` and `agent_unknown`), the exchange,
  each agent's gate and a real process named `worker`. The rows run as they run live,
  and their global checks judge what they received, so a row that misreads a correct
  feed fails here first. The double keeps the contract's own times but for a stop's
  wait for a catcher and an unload's deadline, which the suite shortens; it takes about
  ten minutes. B11 to B13 run twice there: as the stub's turns stand, where they skip,
  and with the double writing a large pad twice, where they run. It is the rows'
  reading of the contract, never the service's reference.
- `turns.py` is the turn driver: one `{"text":...}` line through the agent's gate as
  gate-con, with every group gate-con is in, and one answer line. The text names the
  stub's sizes (`size:<n>` for the emission, kept small enough for the answer's
  envelope, and `request:<n>` for `model.request`'s pad).
- `drive.py` is the driver. It plans by default. With `--apply` it acts on the target
  named by `--target` or `CT_TARGET`, with the key named by `--key` or `CT_SSH_KEY`.
  Neither is ever written here. ssh and scp read no user's ssh configuration
  (`-F none`) and check the target's host key strictly, and every local path is made
  absolute, so scp never reads one as a host.
  - It takes a carry set already built (`--set`, `--manifest`) and the stub SPU built
    in release, judges both, and stages a bundle named file by file in
    `BUNDLE.sha256`.
  - It makes the run's folder on the target, under `/var/tmp`, which names no account,
    and copies the bundle and the set. It judges both there, the set by its
    `MANIFEST`, before anything is placed. It places the stand-ins, installs the set
    with its own `install-carry.sh`, lays the stub SPU where no file stands and makes
    cta1 and cta2 with the installed `create-agent.sh`.
  - It runs the rows. It checks that neither the console nor a fixture names the
    target's account, home, host name or an address of its own, and then brings both
    back, failed rows included.
  - It takes down unless `--keep`: T13's drop-in first where the rows ran (by
    `dropin.py --remove`, then systemd's daemon-reload), the stack by the set's own
    `decommission.sh`, the stub SPU where it is the one laid, and the stand-ins last.
    A step that fails stops the run. A part counts as laid from the start of its step,
    so the take-down removes what a failed step may have laid, each removal guarded by
    its sha256 or, for the drop-in, its text.

Build the set at the run's commit, in a clean checkout, with
`deploy/bootstrap-stack.sh --carry <dir>`, whose last line is the manifest's sha256
(`deploy/REDEPLOY.md`). Then:

```bash
python3 tools/trace-catcher/drive.py --set <set> --manifest <sha256> --stub <stub>
python3 tools/trace-catcher/drive.py --set <set> --manifest <sha256> --stub <stub> \
    --apply --log <console file>          # with CT_TARGET and CT_SSH_KEY set
```

N05 is out of the act, as its brief says.

**`rows.log` is never committed.** It is `live.py`'s console, which `drive.py` brings
back to `--log`, a path outside the repository. Its assertion messages may name a
process id or a uid the fixtures stand in, and only the fixtures under `fixtures/`
are committed.

The fixtures under `fixtures/` are CT3's first live session's, 2026-12-20, one per row:
the service's rows, the intake's and the loaded rows, 73, every one passing. They
replace the first live run's of 2026-12-19, whose I10, under a name of no agent then,
led to `agent_unknown`. The session ran CT3 and CT4 together from the catcher at
`572a01a8`, CT4's head, whose row modules here are this branch's and whose fixture
writer also stands in a peer's `groups` as `<gid>`. The buffer's rows and the restarts'
are not among them: theirs are CT4's first live session's, described above.
