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
  `weaver-admin-coordinator-contract` section 5).
- **The agents** are `cta1` and `cta2`, made by the driver. The service's rows never
  load them. A row that writes a run through root's intake names its own name of no
  agent (`ct-i01`, ...), which the contract opens as it opens any name (section 8.5.3).
- **A loaded row stands its agent up by the repository's own verbs** (`Agent`), as
  admin-con would: on a control connection as the connector, it lays the
  echo loop the bundle carries by `install_loop` (section 8.9), then asks `load`,
  `unload`, `force-unload` and `show` as verbs (section 8.4). Each answer is noted in
  the fixture, so a load that refuses names what it needed.

Run: `python3 -I live.py --out DIR --stand-ins SUMS.json [ID ...]`. Each fixture's header
names this machine's kernel release, which it reads itself.
"""

import argparse
import hashlib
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
# A verb's claim for the record (section 8.4): never an authorization input.
SERVER = {"kind": "server"}
# The loop a loaded row lays: the harness's echo wires, which turn once with the
# request's text as one user message, carried in the bundle beside this file.
LOOP = os.path.join(HERE, "loop-echo.py")
LOOP_NAME = "default"
ADMIN_ROOT = "/etc/weaver/admin"
# A load answers within admin's own bound of 900 seconds (section 3), and the 120 that an
# agent's files may add.
LOAD_BOUND = 1080
# The brief's blocks after the service's rows: the loaded rows with the service's stop
# and the intake last, the buffer rows, then the rows that restart the service.
LAST = ("P01", "P02")
BUFFER = tuple(f"B{i:02}" for i in range(1, 15)) + ("T09", "T10", "T11")
RESTART = ("N04", "T13")


def ids_of(account, groups=False):
    """(uid, gid, [gid]) of an account, as a connection made as it carries them; with
    `groups`, every group the account is in, as a login of it holds them."""
    pw = pwd.getpwnam(account)
    held = os.getgrouplist(account, pw.pw_gid) if groups else [pw.pw_gid]
    return (pw.pw_uid, pw.pw_gid, held)


def admin_key(agent, key, base=None):
    """One key of the agent's admin root, stripped. The root is read at the call, so
    the offline suites can stand one in."""
    with open(os.path.join(base or ADMIN_ROOT, agent, key), encoding="utf-8") as f:
        return f.read().strip()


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
    an intake each is `hold` or `go`. **A `stalled` connection is a trace connection the
    row stopped reading**, which the service closes with a line not taken whole
    (section 8.5.3): its bytes may end part way through that line, and every whole line
    before it is judged as a trace connection's. A `gate` connection is a turn through
    the agent's gate, one line and one answer, whose answer is no line of the service.
    """
    lines = received.split(b"\n")
    tail = lines.pop()
    if purpose == "gate":
        return [f"a partial line at the end: {len(tail)} bytes"] if tail else []
    faults = []
    if tail and purpose != "stalled":
        faults.append(f"a partial line at the end: {len(tail)} bytes")
    if purpose == "stalled":
        purpose = "trace"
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
    # Whether the row's fixture is written: a cleanup is no row of the clause list.
    WRITES = True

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
        if OUT["dir"] and self.WRITES:
            self.rec.write(os.path.join(OUT["dir"], f"{self.row}-{self.name}.ndjson"))
        if faults:
            self.fail("global checks:\n" + "\n".join(faults[:40]))

    def label(self):
        return f"c{len(self.conns) + 1}"

    def dial(self, who=CONNECTOR, purpose=None, path=wire.SOCKET):
        """One connection as `who`: an account's name, a (uid, gid, groups) triple, or
        "root" for the row's own ids."""
        return self.dials(1, who, purpose, path)[0]

    def dials(self, count, who=CONNECTOR, purpose=None, path=wire.SOCKET):
        ids = None if who == "root" else (ids_of(who) if isinstance(who, str) else who)
        socks = dial_as(count, ids, path)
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

    def fresh(self, agents=(AGENT1,)):
        """Every agent named unloaded, then a restart of the service: a new instance,
        so the row's first load writes a feed of its own (section 8.5.1), with the
        settings at their defaults (section 8.5.4)."""
        for name in agents:
            Agent(self, name).settle()
        return self.restart()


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

    def final(self, timeout=LOAD_BOUND):
        """A verb's lines after its ask (section 8.4): `started`, then `ran` or
        `fault`. Answers ("ran", body), ("fault", body), or ("refused", body) where
        the service refused the ask before any run."""
        key, body = self.first()
        if key == "refused":
            return key, body
        return self.last(timeout)

    def first(self):
        """A verb's first line: ("started", body), or ("refused", body)."""
        raw = self.conn.line(timeout=15)
        self.row.assertIsNotNone(raw, "EOF where a verb's first line was due")
        (key, body), = json.loads(raw).items()
        self.row.assertIn(key, ("started", "refused"), raw[:300])
        return key, body

    def last(self, timeout=LOAD_BOUND):
        """A verb's final line after its `started`: ("ran", body) or ("fault", body)."""
        raw = self.conn.line(timeout=timeout)
        self.row.assertIsNotNone(raw, "EOF where a verb's final line was due")
        (key, body), = json.loads(raw).items()
        self.row.assertIn(key, ("ran", "fault"), raw[:300])
        return key, body

    def send_verb(self, verb):
        """The verb's ask alone, its lines left for `final`."""
        self.conn.send(wire.ask("verb", verb=verb, principal=SERVER))

    def verb(self, verb, timeout=LOAD_BOUND):
        self.send_verb(verb)
        return self.final(timeout)

    def framed(self, ask, data, timeout=120, **members):
        """A framed ask (section 8.9's frame): its line, then exactly its bytes."""
        # Built here, not by `wire.ask`, whose first parameter is `name`: the ask
        # names a loop by a member of that name (section 8.9, version 10).
        body = {"length": len(data), "sha256": hashlib.sha256(data).hexdigest(), **members,
                "principal": SERVER}
        line = json.dumps({ask: body}, separators=(",", ":")).encode() + b"\n"
        self.conn.send(line + data)
        return self.final(timeout)


class Cleanup(Row):
    """A class cleanup's own row, which settles the agents a class of rows loads, so
    the last row, or one that failed, leaves none loaded for `decommission.sh`. It is
    no row of the clause list, and it writes no fixture."""

    CLAUSES = {"Z00": "a class cleanup, no clause"}
    WRITES = False
    AGENTS = (AGENT1,)

    def test_Z00_settle(self):
        for name in self.AGENTS:
            Agent(self, name).settle()


def settle_after(agents):
    """Every agent named settled, by a row of its own. Raises with the row's fault
    where one did not settle."""
    case = Cleanup("test_Z00_settle")
    case.AGENTS = tuple(agents)
    result = unittest.TestResult()
    case.run(result)
    faults = result.errors + result.failures
    if faults:
        raise RuntimeError(f"the cleanup did not settle {', '.join(agents)}:\n"
                           f"{faults[0][1][-3000:]}")


def comm(pid, proc="/proc"):
    """A process's command name, or None where it no longer stands."""
    try:
        with open(os.path.join(proc, str(pid), "comm")) as f:
            return f.read().strip()
    except OSError:
        return None


def outcome(kind, body):
    """A final line's root answer: (exit code, answer object), or (None, body) for a
    `fault` or a `refused`."""
    if kind != "ran":
        return None, body
    return body["exit_code"], body["answer"]


class Agent:
    """One agent, stood up and taken down by the repository's own verbs on a control
    connection as the connector. Every answer is noted in the row's fixture."""

    # The agents whose loop this session laid: the loop is each agent's own.
    laid = set()

    def __init__(self, row, name=AGENT1):
        self.row, self.name = row, name
        self.control = Control(row, name)

    def run(self, verb, timeout=LOAD_BOUND):
        kind, body = self.control.verb(verb, timeout)
        code, answer = outcome(kind, body)
        self.row.rec.note(f"{self.name} {verb}: {kind} exit {code} {json.dumps(answer)[:300]}")
        return code, answer

    def lay_loop(self):
        """The echo loop laid as `default`, once a session: an install of a name already
        laid replaces it, and changes no running agent (section 8.9)."""
        if self.name in Agent.laid:
            return
        with open(LOOP, "rb") as f:
            data = f.read()
        kind, body = self.control.framed("install_loop", data, name=LOOP_NAME)
        code, answer = outcome(kind, body)
        self.row.rec.note(f"{self.name} install_loop: {kind} exit {code} "
                          f"{json.dumps(answer)[:300]}")
        self.row.assertEqual(code, 0, body)
        self.row.assertEqual(answer.get("kind"), "loop_installed", answer)
        Agent.laid.add(self.name)

    def show(self):
        return self.run("show")[1]

    def load(self):
        """The loop laid, then `load`, which answers once the agent is up. A refusal is
        the row's failure, and its note names what the load needed."""
        self.lay_loop()
        code, answer = self.run("load")
        self.row.assertEqual(code, 0, f"the load refused: {answer}")
        return answer

    def unload(self):
        code, answer = self.run("unload")
        self.row.assertEqual(code, 0, f"the unload refused: {answer}")
        return answer

    def settle(self, timeout=120):
        """Unloaded, from any state a row leaves: `show` until it answers `unloaded` or
        `absent`, and at every other reading `unload`, then `force-unload` where that
        refuses. **Asked again at every reading**: while a load that failed part way
        still runs, both refuse busy, and the load then finishes `idle`. An
        `in_transition` with no load running (processes left behind) clears only by
        one of the two. Answers the verbs it ran, in order, so a row can judge what
        settled the agent."""
        deadline = time.monotonic() + timeout
        verbs = []
        while (state := self.show().get("state")) not in ("unloaded", "absent"):
            self.row.assertLess(time.monotonic(), deadline,
                                f"{self.name} did not settle: {state}")
            verbs.append("unload")
            if self.run("unload")[0] != 0:
                verbs.append("force-unload")
                self.run("force-unload")
            time.sleep(1.0)
        return verbs

    def worker(self):
        """The pid of the run's worker: of the constituents `show` names, the one whose
        command is the installed `worker` (section 3)."""
        answer = self.show()
        named = {pid: comm(pid) for pid in answer.get("constituents", [])}
        self.row.rec.note(f"{self.name} constituents: {sorted(named.values(), key=str)}")
        workers = [pid for pid, comm in named.items() if comm == "worker"]
        self.row.assertEqual(len(workers), 1, named)
        return workers[0]

    def territory_file(self, name):
        return os.path.join(admin_key(self.name, "territory"), name)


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


def block(row):
    """The brief's block a row runs in, as a rank: the service's and the loaded rows
    0, P01 and P02 1, the buffer rows 2, the restart rows 3."""
    return 1 if row in LAST else 2 if row in BUFFER else 3 if row in RESTART else 0


def ordered(cases):
    """(row, case) pairs in the brief's order: P01 and P02 after every row of their
    block, then the buffer rows, then the rows that restart the service. A stable sort
    keeps each block as the loader gave it, and each class's rows stay together, so its
    class cleanup runs once, after its last row."""
    return sorted(cases, key=lambda pair: block(pair[0]))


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
    import rows_buffer
    import rows_inject
    import rows_loaded
    import rows_restart
    import rows_service
    suite = unittest.TestSuite()
    loader = unittest.TestLoader()
    cases = [(ROW.match(case._testMethodName).group(1), case)
             for module in (rows_service, rows_inject, rows_loaded, rows_buffer,
                            rows_restart)
             for test in loader.loadTestsFromModule(module) for case in test]
    # **A row asked for that does not exist is refused** (CodeRabbit on #844):
    # an empty suite passes with nothing run and no fixture written.
    cases = ordered(cases)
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
