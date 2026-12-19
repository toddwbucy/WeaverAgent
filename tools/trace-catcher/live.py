#!/usr/bin/env python3
"""The live rows' common ground, and their runner: run as root on the test machine
the driver laid (`drive.py`), never in a gate and never on a machine that serves.

Standard library alone, sharing no type with the service.

- **Each row is one test method**, `test_<ID>_<name>`, with the clause list's ID and
  name. Its recorder keeps every byte it sent and received, and its fixture is written
  whether it passes or fails, to `<out>/<ID>-<name>.ndjson`.
- **A connection as another uid** (`dial_as`) is made by a child process that takes
  that uid, its group and its supplementary groups, connects, and passes the connected
  socket back over a socket pair. The service judges a peer by `SO_PEERCRED`, which the
  kernel fixes at the connect, so the row then reads and writes as root while the
  service sees the child's uid.
- **The global checks** run on every row at its end, over the bytes it received: each
  `refused` line is one of the contract's words with a `detail`, each line on a trace
  connection after `open` is a feed line, `gone`, `idle` or `refused`, the feed lines
  pass `feed.check_feed`, and each line on an intake after `open` is `hold` or `go`
  (`weaver-admin-operator-contract` section 8.2, section 8.5,
  `weaver-admin-harness-contract` section 5).
- **The agents** are `cta1` and `cta2`, made by the driver and never loaded here. A
  row that writes a run through root's intake names its own name of no agent
  (`ct-i01`, ...), which the contract opens as it opens any name (section 8.5.3).

Run: `python3 -I live.py --out DIR --stand-ins SUMS.json [ID ...]`. Each fixture's header
names this machine's kernel release, which it reads itself.
"""

import argparse
import json
import os
import pwd
import re
import resource
import socket
import subprocess
import sys
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import feed  # noqa: E402
import fixture  # noqa: E402
import standins  # noqa: E402
import wire  # noqa: E402

VERSION = 11
UNIT = "weaver-admin.service"
SERVICE_ACCOUNT = "weaver-admin"
CONNECTOR = "weaver-admincon"
AGENT1, AGENT2 = "cta1", "cta2"
CEILING = 67108864
MIN_BUFFER = 33554432
OWN_ROOM = 65536
# Section 8.2's words, the table in full.
WORDS = ("opening_malformed", "opening_late", "version_unknown", "purpose_unknown",
         "name_refused", "log_unread", "relay_unreachable", "full", "ask_unknown",
         "ask_malformed", "ask_outstanding", "grants_unread", "verb_unknown", "not_granted",
         "grant_unread", "busy", "stopping", "buffer_full", "not_started", "buffer_refused",
         "agent_unknown", "log_behind")
FLOWS = (b'{"hold":{}}', b'{"go":{}}')
ROW = re.compile(r"\Atest_([A-Z][0-9]{2})_([a-z0-9_]+)\Z")
OUT = {"dir": None, "kernel": None, "stand_ins": {}}


def ids_of(account):
    """(uid, gid, [gid]) of an account, as a connection made as it carries them."""
    pw = pwd.getpwnam(account)
    return (pw.pw_uid, pw.pw_gid, [pw.pw_gid])


def dial_as(count, who=None, path=wire.SOCKET):
    """`count` sockets connected to `path` by a child process that is `who`, a
    (uid, gid, groups) triple, or the caller's own ids where `who` is None. Answers
    the sockets; raises the connect's own OSError where one fails, after closing those
    already made."""
    mine, theirs = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
    pid = os.fork()
    if pid == 0:
        code = 0
        try:
            mine.close()
            if who is not None:
                uid, gid, groups = who
                os.setgroups(list(groups))
                os.setgid(gid)
                os.setuid(uid)
            batch = []
            for _ in range(count):
                sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                try:
                    sock.connect(path)
                except OSError as err:
                    sock.close()
                    if batch:
                        socket.send_fds(theirs, [b"F"], [s.fileno() for s in batch])
                    theirs.send(b"E%d" % err.errno)
                    break
                batch.append(sock)
                if len(batch) == 200:
                    socket.send_fds(theirs, [b"F"], [s.fileno() for s in batch])
                    for s in batch:
                        s.close()
                    batch = []
            else:
                if batch:
                    socket.send_fds(theirs, [b"F"], [s.fileno() for s in batch])
                theirs.send(b"D")
        except BaseException:
            code = 1
        finally:
            os._exit(code)
    theirs.close()
    got, failed = [], None
    try:
        while True:
            msg, fds, _, _ = socket.recv_fds(mine, 64, 253)
            got += [socket.socket(fileno=fd) for fd in fds]
            if msg == b"D":
                break
            if msg.startswith(b"E"):
                failed = int(msg[1:])
                break
            if msg != b"F":
                failed = -1
                break
    finally:
        mine.close()
        os.waitpid(pid, 0)
    if failed is not None:
        for sock in got:
            sock.close()
        if failed < 0:
            raise RuntimeError("the dialing child ended without answering")
        raise OSError(failed, os.strerror(failed))
    return got


def refusal_faults(raw):
    """Faults of a `refused` line against section 8.2's one shape."""
    try:
        value = feed.strict(raw)
    except ValueError as err:
        return [f"a line that does not parse: {err}"]
    if not (isinstance(value, dict) and list(value) == ["refused"]):
        return []
    body = value["refused"]
    faults = []
    if not isinstance(body, dict) or body.get("word") not in WORDS:
        faults.append(f"a refusal whose word is not the contract's: {raw[:200]!r}")
    elif not isinstance(body.get("detail"), str):
        faults.append(f"a refusal with no detail: {raw[:200]!r}")
    return faults


def global_faults(received, purpose):
    """The global checks over one connection's received bytes, in order.

    `purpose` is the opening's purpose, or None where the row sent no opening. The first
    line is the answer to the opening; on a trace connection each line after `open` is a
    feed line, `gone`, `idle` or a `refused`, and the feed lines pass `check_feed`; on
    an intake each is `hold` or `go`.
    """
    lines = received.split(b"\n")
    tail = lines.pop()
    faults = [f"a partial line at the end: {len(tail)} bytes"] if tail else []
    opened, refused = False, False
    stretch, first, seen = [], None, {}

    def close_stretch():
        if stretch:
            prev = seen.get(first - 1)
            faults.extend(feed.check_feed(stretch, first=first, prev=prev))

    for at, raw in enumerate(lines):
        faults += refusal_faults(raw)
        if at == 0:
            opened = raw.startswith(b'{"open":')
            continue
        if not opened:
            faults.append(f"line {at + 1} after a refused opening")
            continue
        if refused:
            faults.append(f"line {at + 1} after a refusal closed the connection")
            continue
        if purpose == "intake":
            if raw not in FLOWS:
                faults.append(f"an intake line that is not hold or go: {raw[:200]!r}")
        elif purpose == "trace":
            try:
                kind, value = feed.classify(raw)
            except feed.Bad as err:
                faults.append(f"trace line {at + 1}: {err}")
                continue
            # A refusal on a trace connection closes it: no line follows one.
            refused = kind == "refused"
            if kind != "feed":
                continue
            # A rewind (a `from` below the last line) starts a new stretch; a number
            # skipped forward stays inside one, where check_feed names it.
            if stretch and value <= first + len(stretch) - 1:
                close_stretch()
                stretch = []
            if not stretch:
                first = value
            stretch.append(raw)
            seen[value] = feed.digest(raw)
    if purpose == "trace":
        close_stretch()
    return faults


def systemctl(*args):
    subprocess.run(["systemctl", *args], check=True, timeout=120,
                   stdout=subprocess.DEVNULL)


def ready(timeout=60.0):
    """The service's instance, once a connector's trace opening is answered."""
    deadline = time.monotonic() + timeout
    while True:
        rec = fixture.Recorder("--", "ready", "")
        try:
            conn = wire.Conn.connected(dial_as(1, ids_of(CONNECTOR))[0], "p", rec)
            conn.send(wire.opening(VERSION, "trace", "ct-probe"))
            kind, _, instance = wire.answer(conn.line(timeout=10))
            conn.close()
            if kind == "open":
                return instance
        except (OSError, ValueError, wire.Silent, TypeError):
            pass
        if time.monotonic() > deadline:
            raise RuntimeError("the service did not answer an opening")
        time.sleep(0.5)


def journal_cursor():
    out = subprocess.run(["journalctl", "-u", UNIT, "-n", "0", "--show-cursor",
                          "--no-pager"], capture_output=True, text=True, timeout=30).stdout
    return out.rsplit("-- cursor: ", 1)[-1].strip()


def journal_after(cursor):
    return subprocess.run(["journalctl", "-u", UNIT, "--after-cursor", cursor, "-o", "cat",
                           "--no-pager"], capture_output=True, text=True, timeout=30).stdout


def started_limit(log):
    """The open-file limit the service's last start line in `log` names, as its two
    values, or None where no line of `log` is a start line. The line is the
    implementation's (the unit's LimitNOFILE, weaver-admin-service's `started`), not
    the contract's, so a row notes it and asserts nothing on it."""
    for line in reversed(log.splitlines()):
        try:
            value = json.loads(line)
        except ValueError:
            continue
        if isinstance(value, dict) and value.get("event") == "started":
            return value.get("nofile_soft"), value.get("nofile_hard")
    return None


def service_limit():
    return started_limit(subprocess.run(
        ["journalctl", "-u", UNIT, "-o", "cat", "--no-pager"],
        capture_output=True, text=True, timeout=30).stdout)


class Row(unittest.TestCase):
    """One row: its recorder, its connections and its global checks."""

    CLAUSES = {}

    def setUp(self):
        match = ROW.match(self._testMethodName)
        self.row, self.name = match.group(1), match.group(2)
        self.rec = fixture.Recorder(self.row, self.name, self.CLAUSES[self.row])
        self.rec.header["kernel"] = OUT["kernel"]
        self.rec.header["stand_ins"] = dict(OUT["stand_ins"])
        self.conns = []
        self.addCleanup(self.finish)

    def finish(self):
        for conn, _ in self.conns:
            if conn.sock.fileno() >= 0:
                conn.close()
        faults = []
        for conn, purpose in self.conns:
            got = b"".join(fixture.decode(s["segments"]) for s in self.rec.steps
                           if s.get("conn") == conn.label and s["dir"] == "recv")
            faults += [f"{conn.label}: {f}" for f in global_faults(got, purpose)]
        if OUT["dir"]:
            self.rec.write(os.path.join(OUT["dir"], f"{self.row}-{self.name}.ndjson"))
        if faults:
            self.fail("global checks:\n" + "\n".join(faults[:40]))

    def label(self):
        return f"c{len(self.conns) + 1}"

    def dial(self, who=CONNECTOR, purpose=None):
        """One connection as `who`: an account's name, a (uid, gid, groups) triple, or
        "root" for the row's own ids."""
        return self.dials(1, who, purpose)[0]

    def dials(self, count, who=CONNECTOR, purpose=None):
        ids = None if who == "root" else (ids_of(who) if isinstance(who, str) else who)
        socks = dial_as(count, ids)
        made = []
        for sock in socks:
            conn = wire.Conn.connected(sock, self.label(), self.rec)
            self.conns.append((conn, purpose))
            made.append(conn)
        return made

    def opening(self, purpose, agent, version=VERSION, who=CONNECTOR):
        """A connection with its opening sent and its answer read: (conn, answer)."""
        conn = self.dial(who, purpose)
        conn.send(wire.opening(version, purpose, agent))
        return conn, wire.answer(conn.line(timeout=11))

    def opened(self, purpose, agent, version=VERSION, who=CONNECTOR):
        conn, (kind, got_version, instance) = self.opening(purpose, agent, version, who)
        self.assertEqual(kind, "open", f"{purpose} {agent}: {instance}")
        self.assertEqual(got_version, version)
        if self.rec.header["instance"] is None:
            self.rec.header["instance"] = instance
        conn.instance = instance
        return conn

    def refused(self, conn, word, timeout=11):
        """The connection's next line is a refusal naming `word`; answers its body."""
        raw = conn.line(timeout=timeout)
        self.assertIsNotNone(raw, f"{conn.label}: EOF where {word} was due")
        kind, got, body = wire.answer(raw)
        self.assertEqual((kind, got), ("refused", word), raw[:300])
        return body

    def ends(self, conn, timeout=11):
        """The connection's next read is the service's close, with no line before it."""
        self.assertIs(conn.line(timeout=timeout), wire.EOF, f"{conn.label}: a line, not EOF")

    def restart(self):
        systemctl("restart", UNIT)
        instance = ready()
        self.rec.note(f"the service restarted: instance {instance}")
        return instance


class Control:
    """A connector's control connection for one agent."""

    def __init__(self, row, agent, version=VERSION):
        self.row = row
        self.conn = row.opened("control", agent, version)

    def ask(self, name, **members):
        self.conn.send(wire.ask(name, **members))
        raw = self.conn.line(timeout=15)
        self.row.assertIsNotNone(raw, f"EOF after {name}")
        return raw, json.loads(raw)

    def trace_full(self, **members):
        raw, value = self.ask("trace_full", **members)
        self.row.assertEqual(list(value), ["trace_full"], raw[:300])
        return value["trace_full"]


class Trace:
    """A connector's trace connection for one agent, reading from `start`, and the
    held bytes computed as the conventions say: every line received numbered above the
    last `taken`, with its newline."""

    def __init__(self, row, agent, start=1):
        self.row = row
        self.conn = row.opened("trace", agent)
        self.instance = self.conn.instance
        self.lines = {}
        self.taken = 0
        self.conn.send(wire.ask("from", n=start))

    def read(self, timeout=10):
        """("feed", n, body name, raw), ("idle", next), ("gone", oldest),
        ("refused", word) or None at EOF."""
        raw = self.conn.line(timeout=timeout)
        if raw is wire.EOF:
            return None
        kind, value = feed.classify(raw)
        if kind != "feed":
            return (kind, value)
        _, _, name, _ = feed.split_line(raw)
        self.lines[value] = raw
        return ("feed", value, name, raw)

    def until(self, want, timeout=30):
        """Read until a feed line whose body is `want`; answers the feed lines read."""
        got, deadline = [], time.monotonic() + timeout
        while True:
            left = deadline - time.monotonic()
            self.row.assertGreater(left, 0, f"no {want} line within {timeout} s")
            item = self.read(timeout=left)
            self.row.assertIsNotNone(item, f"EOF before a {want} line")
            if item[0] == "feed":
                got.append(item)
                if item[2] == want:
                    return got

    def drain(self, quiet=1.0):
        """Read every feed line that arrives until `quiet` seconds pass with none."""
        got = []
        while True:
            try:
                item = self.read(timeout=quiet)
            except wire.Silent:
                return got
            if item is None:
                return got
            if item[0] == "feed":
                got.append(item)

    def held(self):
        return sum(len(raw) + 1 for n, raw in self.lines.items() if n > self.taken)

    def take(self, n):
        self.conn.send(wire.ask("taken", n=n))
        self.taken = max(self.taken, n)

    def take_all(self):
        if self.lines:
            self.take(max(self.lines))


def stand_ins_placed(built, root="/"):
    """The header's stand-ins: each as it stands at its place under `root`, hashed
    there. Raises ValueError where those are not the ones built."""
    placed = standins.measured(root)
    if placed != built:
        raise ValueError(f"the stand-ins at their places are not the ones built: placed "
                         f"{placed}, built {built}")
    return placed


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--out", required=True)
    parser.add_argument("--stand-ins", required=True)
    parser.add_argument("ids", nargs="*")
    args = parser.parse_args(argv)
    if os.geteuid() != 0:
        print("live.py runs as root on the test machine", file=sys.stderr)
        return 2
    os.makedirs(args.out, exist_ok=True)
    with open(args.stand_ins) as f:
        built = json.load(f)
    try:
        placed = stand_ins_placed(built)
    except ValueError as err:
        print(err, file=sys.stderr)
        return 2
    OUT.update(dir=args.out, kernel=os.uname().release, stand_ins=placed)
    soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
    want = 4096
    resource.setrlimit(resource.RLIMIT_NOFILE, (max(soft, want), max(hard, want)))
    import rows_inject
    import rows_service
    suite = unittest.TestSuite()
    loader = unittest.TestLoader()
    cases = [(ROW.match(case._testMethodName).group(1), case)
             for module in (rows_service, rows_inject)
             for test in loader.loadTestsFromModule(module) for case in test]
    # **A row asked for that does not exist is refused** (CodeRabbit on #844):
    # an empty suite passes with nothing run and no fixture written.
    unknown = sorted(set(args.ids) - {row for row, _ in cases})
    if unknown:
        print(f"no row {', '.join(unknown)}: the rows are {' '.join(sorted({r for r, _ in cases}))}",
              file=sys.stderr)
        return 2
    for row, case in cases:
        if not args.ids or row in args.ids:
            suite.addTest(case)
    result = unittest.TextTestRunner(verbosity=2, stream=sys.stdout).run(suite)
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    # **Run as the module the rows import.** Run as a script, this file is
    # `__main__`, and `import live` in the rows loads it again as a second module:
    # main would fill `__main__`'s OUT while every row read the other's, empty, and
    # no fixture would be written (the first live session's rows, 2026-12-19).
    import live
    sys.exit(live.main())
