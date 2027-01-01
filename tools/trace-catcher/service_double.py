#!/usr/bin/env python3
"""A double of the service's trace for the offline suites: enough of
`weaver-admin-operator-contract` section 8 that every loaded, buffer and restart row's
body runs offline.

It is the rows' own reading of the contract, written once more, so a row that misreads
what it receives fails here before a live session. It is no reference for the service:
what it holds is what the rows need, and no more.

- **The control socket** answers an opening of each purpose. On `control` it runs
  `show`, `load`, `unload` and `force-unload` as verbs (`started`, then `ran`), one run
  of an agent at a time: another verb but `show` while one stands is refused `busy`,
  naming that run (section 8.2). It also runs `install_loop`'s framed ask (section
  8.9) and `trace_full` (section 8.5.4), with its refusals `agent_unknown`,
  `buffer_refused` and `buffer_full`. Every verb writes a line to the agent's
  `admin.log`, and `trace_full` writes none. A load takes `LOAD_TAKES` seconds between
  `started` and `ran`. **An `intake` opening is refused `busy` where an intake of the
  agent stands**, naming no `run`, since an intake has none.
- **The feed** (section 8.5.1) is each agent's numbered, chained lines: `feed` first,
  then `run`, the events, `on_full`, `gap` and `end`. A load writes `run` and a `load`
  event, whose `reset` names the prior run where that run never unloaded cleanly, and
  an unload writes an `unload` event and `end` `closed`. The worker's death writes
  `end` `closed` alone, and the service's stop writes `end` `stopping`.
- **The buffer** (section 8.5.2): every line held counts its bytes and newline. A
  worker's line is kept where it fits the run's size with the `gap` it brings. Under
  `hold` the double sends `hold` past the size less 8 MiB and `go` at half, a run past
  the mark at its open is held from its start, and a line that does not fit stops the
  reading until it does. Under `mark_gap` such a line is dropped and counted, and one
  `gap` precedes the next line kept, or the run's `end`. The service's own lines have
  64 KiB above the largest size among the run standing and the runs whose lines are
  still held. An intake opens only where its `run`, one `gap` and its `end` fit that
  room at their longest, and that room is held for a run's `gap` and `end` from its
  open to its end. An `on_full` line is written only where it fits beside them.
- **The exchange** (section 8.5.3) serves `from` and `taken`, one ask a line of at most
  4096 bytes. It sends `gone` below the oldest line held, and `idle` after 5 seconds
  sent nothing while caught up. A newer connection replaces the older, and a line not
  taken whole within 10 seconds of its first byte closes the connection.
- **Each agent's gate** takes one turn a connection, one turn at a time, beginning none
  while the agent is held, writes the turn's events, and answers `{"text":...}`. A text
  naming `request:<n>` pads the `model.request` event with `n` bytes of the stub SPU's
  pattern, within the stub's budget. With `TWICE_PAST` set, a pad past that many bytes
  is written on a `model.measurement` event too: a record of that shape lets one turn
  pass the 8 MiB room (B11's condition).
- **A graceful leave runs its wind-down turn** before its `unload` record
  (`weaver-coordinator-Spec` section 6): one turn the harness asks itself, which may begin
  while the agent is held, under the leave's deadline. A forced leave runs none.
- **A leave whose records cannot be written** within `UNLOAD_BOUND` is refused
  `DescriptorsUnusable` (section 8.5.5). Its records are forfeited, the line already
  read stays pending, and the run's intake stands until lines are taken, its `end`
  `closed` following. A load of the agent until then is refused `DescriptorsUnusable`.
  A refusal is answered as admin answers it, the floor's `{"kind":
  "descriptors_unusable"}`.
- **A load's own records pass the kernel's socket buffer**: where the service reads
  none, as where the lines held already pass a smaller size, they are committed into
  `SOCKET_ROOM` bytes and the load is answered, and the service keeps them, before any
  later line, once room returns. A load refused for its sink is one whose records do
  not fit that room within `SINK_BOUND`.
- **The worker** is a real process named `worker`, a copy of `sleep`, so a row can find
  it by its command name and kill it.

The double stands in a temporary directory. `stop`, `start` and `restart` stand in for
the unit's, and `daemon-reload` for systemd's. `start` reads the ceiling from a drop-in
in `dropin_dir` whose ExecStart names `--trace-buffer` (`dropin.py`), else it is 64 MiB.
`ready` answers the instance once it serves.
"""

import hashlib
import json
import os
import re
import shutil
import socket
import subprocess
import threading
import time

import feed
import fixture

VERSION = 14
CEILING = 67108864
MIN_BUFFER = 33554432
MAX_CEILING = 1073741824
EIGHT_MIB = 8 * 1024 * 1024
ROOM = 65536
IDLE_AFTER = 5.0
WRITE_WHOLE = 10.0
ASK_BOUND = 4096
LOAD_TAKES = 0.5
STOP_WAITS = 30.0
# A load whose own records the sink does not take within 10 seconds is refused
# (section 8.5.2), and a leave past its deadline (section 8.5.5).
SINK_BOUND = 10.0
# The kernel's default send buffer of a unix stream socket: a write the service does
# not read returns where it fits.
SOCKET_ROOM = 212_992
UNLOAD_BOUND = 150.0
# A load waits up to 5 seconds for an intake of the agent whose worker has closed.
BUSY_WAIT = 5.0
# The stub SPU's budget for the emission and the pad together (tools/spu-stub).
STUB_BUDGET = 8_126_464
TWICE_PAST = None
# The harness's wind-down request (weaver-coordinator-Spec section 6), its first words.
WIND_DOWN = "The agent is unloading now."
WIND_DOWN_TURN = [{"kind": "turn.started", "payload": {"request": WIND_DOWN}},
                  {"kind": "message.user", "text": WIND_DOWN},
                  {"kind": "model.output"},
                  {"kind": "message.assistant", "text": "e" * 8},
                  {"kind": "turn.closed"}]

ZEROS = "0" * 64
# The service's own lines at their longest are written with an n of twenty digits.
LONGEST_N = 10 ** 19


def compact(value):
    return json.dumps(value, separators=(",", ":")).encode()


def line_bytes(n, prev, name, body):
    return (b'{"n":%d,"prev":"%s","%s":' % (n, prev.encode(), name.encode())
            + compact(body) + b"}")


def longest(name, body):
    return len(line_bytes(LONGEST_N, ZEROS, name, body)) + 1


GAP_MAX = longest("gap", {"lines": 2 ** 64 - 1, "bytes": 2 ** 64 - 1})
END_MAX = longest("end", {"reason": "stopping"})
RUN_MAX = longest("run", {"started": "2026-12-17T20:00:00Z", "on_full": "mark_gap",
                          "buffer": MAX_CEILING})
FEED_MAX = longest("feed", {"agent": "x" * 64, "instance": "0" * 16})


def refusal(word, detail="refused by the double", **members):
    return compact({"refused": {"word": word, "detail": detail, **members}})


def busy(run=None):
    """`busy`, naming the run that holds the agent where there is one: a verb's names
    it, an intake's names none, since an intake has none (section 8.2)."""
    return refusal("busy", "another run of the agent stands",
                   **({"run": run} if run is not None else {}))


class Closed(Exception):
    pass


class Reader:
    """Lines and framed bytes off one socket, each line bounded."""

    def __init__(self, sock, bound=None):
        self.sock, self.bound, self.held = sock, bound, bytearray()

    def fill(self):
        # **A timeout is no close**: a trace connection's writer sets the socket's
        # timeout for its own writes (`Trace.whole`), and the read of the next ask
        # shares the socket, so a quiet connection's read would otherwise end it 10
        # seconds after the last line written (B03's 15 seconds with no ask).
        while True:
            try:
                chunk = self.sock.recv(65536)
                break
            except socket.timeout:
                continue
            except OSError:
                chunk = b""
                break
        if not chunk:
            raise Closed()
        self.held += chunk

    def line(self):
        """One line without its newline; ValueError where it passes the bound."""
        while (at := self.held.find(b"\n")) < 0:
            if self.bound is not None and len(self.held) >= self.bound:
                raise ValueError("a line past the bound")
            self.fill()
        if self.bound is not None and at + 1 > self.bound:
            raise ValueError("a line past the bound")
        data = bytes(self.held[:at])
        del self.held[:at + 1]
        return data

    def exact(self, count):
        while len(self.held) < count:
            self.fill()
        data = bytes(self.held[:count])
        del self.held[:count]
        return data


def hang_up(sock):
    try:
        sock.shutdown(socket.SHUT_RDWR)
    except OSError:
        pass
    try:
        sock.close()
    except OSError:
        pass


def run_id():
    return os.urandom(8).hex()


class Agent:
    """One agent's standing, which outlives a restart of the service."""

    def __init__(self, service, name):
        self.service, self.name = service, name
        self.state = "unloaded"
        self.worker = None
        # The run the worker writes into, from its load: a restart ends it, and the
        # worker's next record then fails.
        self.run = None
        self.leaving = False
        # The verb run that holds the agent, by its id.
        self.running = None
        # The run left open, which the next load names as its reset.
        self.unclean = None
        self.turning = threading.Lock()
        self.territory = os.path.join(service.root, "territory", name)
        self.coordination = os.path.join(service.root, "coordination", name)
        os.makedirs(self.territory)
        with open(os.path.join(self.territory, "admin.log"), "w"):
            pass
        gate_dir = os.path.join(self.coordination, "weaver.run", name, "gate")
        os.makedirs(gate_dir)
        keys = os.path.join(service.admin_root, name)
        os.makedirs(keys)
        for key, value in (("territory", self.territory),
                           ("coordination-root", self.coordination)):
            with open(os.path.join(keys, key), "w") as f:
                f.write(value + "\n")
        self.gate = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.gate.bind(os.path.join(gate_dir, "gate.sock"))
        self.gate.listen(64)
        threading.Thread(target=self.serve_gate, daemon=True).start()

    def log(self, text):
        with open(os.path.join(self.territory, "admin.log"), "a") as f:
            f.write(text + "\n")

    def serve_gate(self):
        while True:
            try:
                conn, _ = self.gate.accept()
            except OSError:
                return
            threading.Thread(target=self.turn, args=(conn,), daemon=True).start()

    def turn(self, conn):
        try:
            text = json.loads(Reader(conn).line())["text"]
        except (Closed, ValueError, KeyError, TypeError):
            hang_up(conn)
            return
        sizes = dict(part.split(":", 1) for part in text.split() if ":" in part)
        emission = min(int(sizes.get("size", "8")), STUB_BUDGET)
        pad = min(int(sizes.get("request", "0")), STUB_BUDGET - emission)
        padding = fixture.pattern(pad).decode("ascii")
        service = self.service
        # One turn at a time, and none begun while the agent is held (the harness's
        # contract, section 5): a frame the gate admits waits for its turn.
        with self.turning:
            with service.cond:
                held = service.feeds[self.name]
                run = self.run
                while self.state == "idle" and held["hold"] and held["standing"] is run:
                    service.cond.wait(0.1)
                if self.state != "idle" or run is None:
                    hang_up(conn)
                    return
                if held["standing"] is not run:
                    service.record_failed(self)
                    hang_up(conn)
                    return
            events = [{"kind": "turn.started", "payload": {"request": text}},
                      {"kind": "message.user", "text": text},
                      {"kind": "model.request", "pad": padding}]
            if TWICE_PAST is not None and pad > TWICE_PAST:
                events.append({"kind": "model.measurement", "pad": padding})
            events += [{"kind": "model.output"},
                       {"kind": "message.assistant", "text": "e" * emission},
                       {"kind": "turn.closed"}]
            for value in events:
                got = service.worker_line(self.name, value, run)
                if got not in ("kept", "dropped"):
                    if got == "closed":
                        with service.cond:
                            if self.run is run:
                                service.record_failed(self)
                    hang_up(conn)
                    return
        try:
            conn.sendall(compact({"text": "e" * emission}) + b"\n")
        except OSError:
            pass
        hang_up(conn)

    def watch(self, proc):
        proc.wait()
        service = self.service
        with service.cond:
            if self.worker is proc and not self.leaving:
                if self.run is not None and service.feeds[self.name]["standing"] is self.run:
                    service.close_run(self.name, "closed")
                self.state, self.worker, self.run = "unloaded", None, None


class Service:
    def __init__(self, root, agents=("cta1", "cta2"), dropin_dir=None):
        self.root = root
        self.path = os.path.join(root, "admin.sock")
        self.admin_root = os.path.join(root, "admin")
        self.dropin_dir = dropin_dir
        self.worker_binary = os.path.join(root, "bin", "worker")
        os.makedirs(os.path.dirname(self.worker_binary))
        shutil.copy(shutil.which("sleep"), self.worker_binary)
        self.cond = threading.Condition()
        self.serving = False
        self.count = 0
        self.agents = {name: Agent(self, name) for name in agents}
        self.socks = set()
        self.traces = {}
        self.listener = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.listener.bind(self.path)
        self.listener.listen(256)
        threading.Thread(target=self.accept, daemon=True).start()
        self.start()

    # -- the unit ----------------------------------------------------------------------

    def configured_ceiling(self):
        """The ceiling a drop-in names (`--trace-buffer <bytes>` on its ExecStart),
        else the service's own 64 MiB."""
        ceiling = CEILING
        if self.dropin_dir is None or not os.path.isdir(self.dropin_dir):
            return ceiling
        for name in sorted(os.listdir(self.dropin_dir)):
            with open(os.path.join(self.dropin_dir, name), encoding="utf-8") as f:
                for match in re.finditer(r"^ExecStart=\S+ --trace-buffer (\d+)$",
                                         f.read(), re.M):
                    ceiling = int(match.group(1))
        return ceiling

    def start(self):
        with self.cond:
            self.count += 1
            self.instance = hashlib.sha256(b"%d" % self.count).hexdigest()[:16]
            self.ceiling = self.configured_ceiling()
            self.feeds = {name: self.new_feed() for name in self.agents}
            self.settings = {name: {"on_full": "hold", "buffer": self.ceiling}
                             for name in self.agents}
            self.traces = {}
            self.serving = True

    @staticmethod
    def new_feed():
        return {"lines": {}, "sizes": {}, "next": 1, "oldest": 1, "open": False,
                "prev": feed.ZEROS, "held": 0, "runs": [], "standing": None,
                "hold": False, "gap": None, "stalled": None, "closing": False,
                "backlog": [], "socket": []}

    def stop(self, workers=False):
        """Each open run's `end` `stopping`, a wait of up to 30 seconds for each
        connected catcher to take every line held, then every connection closed and
        every run ended (8.5.5). **A worker outlives the stop**, as a real one is
        admin's and not the service's: it stands `idle` until its next record, which
        fails with its run's intake ended (`record_failed`). With `workers`, as the
        double closes, every worker is killed."""
        with self.cond:
            for name, held in self.feeds.items():
                if held["open"]:
                    self.close_run(name, "stopping")
            deadline = time.monotonic() + STOP_WAITS
            while any(name in self.traces and held["oldest"] < held["next"]
                      for name, held in self.feeds.items()):
                left = deadline - time.monotonic()
                if left <= 0:
                    break
                self.cond.wait(left)
            self.serving = False
            socks, self.socks = list(self.socks), set()
            leaving = []
            for agent in self.agents.values():
                if workers and agent.worker is not None:
                    agent.leaving = True
                    leaving.append(agent.worker)
                    agent.worker, agent.state, agent.run = None, "unloaded", None
            self.cond.notify_all()
        for sock in socks:
            hang_up(sock)
        for proc in leaving:
            proc.kill()
            proc.wait()

    def restart(self):
        self.stop()
        self.start()

    def systemctl(self, verb, unit=None):
        {"stop": self.stop, "start": self.start, "restart": self.restart,
         "daemon-reload": lambda: None}[verb]()

    def ready(self, timeout=60.0):
        return self.instance

    def record_failed(self, agent):
        """A record of the worker's that its run's intake no longer reads: the worker
        ends at it, and the run stays unclean for the next load's `reset`. Under
        cond."""
        proc = agent.worker
        agent.leaving = True
        agent.state, agent.worker, agent.run = "unloaded", None, None
        if proc is not None:
            proc.kill()
            proc.wait()
        self.cond.notify_all()

    def close(self):
        self.stop(workers=True)
        hang_up(self.listener)
        for agent in self.agents.values():
            hang_up(agent.gate)

    # -- the feed and the buffer, each under cond --------------------------------------

    def append(self, agent, name, body):
        """A feed line, `feed` first where the agent's feed has none."""
        held = self.feeds[agent]
        if held["next"] == 1 and name != "feed":
            self.append(agent, "feed", {"agent": agent, "instance": self.instance})
        n = held["next"]
        raw = line_bytes(n, held["prev"], name, body)
        held["lines"][n] = raw
        held["sizes"][n] = len(raw) + 1
        held["held"] += len(raw) + 1
        held["prev"] = feed.digest(raw)
        held["next"] = n + 1
        if held["standing"] is not None:
            held["standing"]["last"] = n
        self.cond.notify_all()
        return n

    def event(self, agent, value):
        self.append(agent, "event", value)

    def cap(self, agent, size=None):
        """What the agent's buffer may hold: 64 KiB above the largest size among the
        run standing, the runs whose lines are still held, and `size`."""
        held = self.feeds[agent]
        sizes = [run["size"] for run in held["runs"]
                 if run is held["standing"] or run["last"] >= held["oldest"]]
        if size is not None:
            sizes.append(size)
        return max(sizes, default=0) + ROOM

    def reserved(self, agent):
        """The room held for the standing run's `gap` and `end`, at their longest."""
        return GAP_MAX + END_MAX if self.feeds[agent]["standing"] is not None else 0

    def next_len(self, agent, name, body, ahead=0):
        held = self.feeds[agent]
        return len(line_bytes(held["next"] + ahead, held["prev"], name, body)) + 1

    def check_marks(self, agent):
        """`hold` past the size less 8 MiB, `go` at half, under `hold` alone."""
        held = self.feeds[agent]
        run = held["standing"]
        if run is not None and self.settings[agent]["on_full"] == "hold":
            if not held["hold"] and held["held"] > run["size"] - EIGHT_MIB:
                held["hold"] = True
            elif held["hold"] and held["held"] <= run["size"] // 2:
                held["hold"] = False
        self.cond.notify_all()

    def keep(self, agent, value):
        """Keep one worker line where it fits the run's size with the `gap` it brings;
        answers True where it was kept."""
        held = self.feeds[agent]
        run = held["standing"]
        need = 0
        if held["gap"] is not None:
            need += self.next_len(agent, "gap", held["gap"])
        need += self.next_len(agent, "event", value, ahead=1 if need else 0)
        if held["held"] + need > run["size"]:
            return False
        if held["gap"] is not None:
            self.append(agent, "gap", held["gap"])
            held["gap"] = None
        self.event(agent, value)
        self.check_marks(agent)
        return True

    def count_gap(self, agent, value):
        held = self.feeds[agent]
        gap = held["gap"] or {"lines": 0, "bytes": 0}
        held["gap"] = {"lines": gap["lines"] + 1,
                       "bytes": gap["bytes"] + len(compact(value))}

    def drain_socket(self, agent):
        """The service reads the lines the kernel holds, in order, keeping each that
        fits or, under `mark_gap`, dropping it. True where none is left."""
        held = self.feeds[agent]
        while held["socket"]:
            value = held["socket"][0]
            if not self.keep(agent, value):
                if self.settings[agent]["on_full"] != "mark_gap":
                    return False
                self.count_gap(agent, value)
            held["socket"].pop(0)
        return True

    def worker_line(self, agent, value, run, bound=None, commit=False):
        """One line the worker writes into the run's intake, read and then kept,
        dropped under `mark_gap`, or waited on under `hold` with the reading stopped.
        Answers "kept", "dropped", "committed" where `commit` let it into the kernel's
        `SOCKET_ROOM` unread, "late" where `bound` seconds passed with it not kept, or
        "closed" where the run's intake ended first. A line waits behind the lines
        the kernel holds."""
        deadline = None if bound is None else time.monotonic() + bound
        with self.cond:
            held = self.feeds[agent]
            try:
                while True:
                    if run is None or held["standing"] is not run or held["closing"]:
                        return "closed"
                    if self.drain_socket(agent):
                        if self.keep(agent, value):
                            return "kept"
                        if self.settings[agent]["on_full"] == "mark_gap":
                            self.count_gap(agent, value)
                            return "dropped"
                    if commit and sum(len(compact(line)) + 1 for line in held["socket"]) \
                            + len(compact(value)) + 1 <= SOCKET_ROOM:
                        held["socket"].append(value)
                        return "committed"
                    if deadline is not None and time.monotonic() >= deadline:
                        return "late"
                    held["stalled"] = value
                    self.cond.wait(0.05)
            finally:
                if held["stalled"] is value:
                    held["stalled"] = None

    def close_run(self, agent, reason, pending=None):
        """The run's intake ends: a count pending, the line read and not kept among
        it, as its `gap`, then `end`."""
        held = self.feeds[agent]
        if pending is not None:
            self.count_gap(agent, pending)
        if held["gap"] is not None:
            self.append(agent, "gap", held["gap"])
            held["gap"] = None
        self.append(agent, "end", {"reason": reason})
        held.update(open=False, standing=None, hold=False, closing=False, backlog=[],
                    socket=[])
        self.cond.notify_all()

    def drain_backlog(self, agent):
        """A run whose leave outlasted its deadline: the line read and not kept is kept
        once it fits, then the intake's end is read (section 8.5.5)."""
        held = self.feeds[agent]
        if not held["closing"]:
            return
        run, backlog = held["standing"], held["backlog"]
        while backlog:
            if held["held"] + self.next_len(agent, "event", backlog[0]) > run["size"]:
                return
            self.event(agent, backlog.pop(0))
        self.close_run(agent, "closed")

    def freed(self, agent):
        if self.feeds[agent]["standing"] is not None:
            self.drain_socket(agent)
        self.check_marks(agent)
        self.drain_backlog(agent)

    # -- the control socket ------------------------------------------------------------

    def accept(self):
        while True:
            try:
                sock, _ = self.listener.accept()
            except OSError:
                return
            with self.cond:
                if not self.serving:
                    hang_up(sock)
                    continue
                self.socks.add(sock)
            threading.Thread(target=self.opening, args=(sock,), daemon=True).start()

    def opening(self, sock):
        reader = Reader(sock, ASK_BOUND)
        try:
            body = feed.strict(reader.line())["weaver_admin"]
            purpose, agent = body["purpose"], body["agent"]
        except (Closed, ValueError, KeyError, TypeError):
            hang_up(sock)
            return
        with self.cond:
            standing = agent in self.feeds and self.feeds[agent]["open"]
            instance = self.instance
        if purpose == "intake" and standing:
            self.send(sock, busy())
            hang_up(sock)
            return
        self.send(sock, compact({"open": {"version": VERSION, "instance": instance}}))
        try:
            if purpose == "control":
                self.control(sock, reader, agent)
            elif purpose == "trace":
                Trace(self, sock, reader, agent).serve()
            else:
                reader.exact(1 << 62)
        except Closed:
            pass
        hang_up(sock)

    def send(self, sock, line):
        try:
            sock.sendall(line + b"\n")
        except OSError:
            raise Closed() from None

    def control(self, sock, reader, name):
        reader.bound = None
        agent = self.agents.get(name)
        while True:
            try:
                (ask, body), = feed.strict(reader.line()).items()
            except (ValueError, AttributeError):
                self.send(sock, refusal("ask_malformed"))
                return
            if ask == "trace_full":
                answer = self.trace_full(name, body)
                self.send(sock, answer)
                if answer.startswith(b'{"refused":{"word":"ask_malformed"'):
                    return
            elif ask == "install_loop":
                data = reader.exact(body["length"])
                ok = hashlib.sha256(data).hexdigest() == body["sha256"]
                self.send(sock, b'{"started":{}}')
                answer = {"kind": "loop_installed" if ok else "loop_refused"}
                self.send(sock, compact({"ran": {"exit_code": 0 if ok else 1,
                                                 "answer": answer}}))
            elif ask == "verb":
                self.verb_ask(sock, agent, body["verb"])
            else:
                self.send(sock, refusal("ask_unknown"))
                return

    def verb_ask(self, sock, agent, verb):
        """A verb, one run of the agent at a time: another verb but `show` while a run
        stands is refused `busy`, naming that run."""
        if agent is None:
            self.send(sock, b'{"started":{}}')
            self.send(sock, compact({"ran": {"exit_code": 0, "answer": {
                "kind": "state", "state": "absent", "constituents": []}}}))
            return
        with self.cond:
            holder = agent.running if verb != "show" else None
            if holder is None and verb != "show":
                agent.running = run_id()
        if holder is not None:
            self.send(sock, busy(holder))
            return
        try:
            self.send(sock, b'{"started":{}}')
            agent.log(f"{verb} asked")
            code, answer = self.verb(agent, verb)
        finally:
            if verb != "show":
                with self.cond:
                    agent.running = None
        self.send(sock, compact({"ran": {"exit_code": code, "answer": answer}}))

    def trace_full(self, name, body):
        """The answer line to a `trace_full` (section 8.5.4)."""
        if not isinstance(body, dict) or set(body) - {"on_full", "buffer"} or (
                "on_full" in body and body["on_full"] not in ("hold", "mark_gap")):
            return refusal("ask_malformed")
        with self.cond:
            if name not in self.agents:
                return refusal("agent_unknown", "no agent of the name stands")
            setting, held = self.settings[name], self.feeds[name]
            if "buffer" in body and not (feed.is_int(body["buffer"]) and
                                         MIN_BUFFER <= body["buffer"] <= self.ceiling):
                return refusal("buffer_refused", "the size is outside its range",
                               ceiling=self.ceiling)
            change = "on_full" in body and body["on_full"] != setting["on_full"]
            if change and held["next"] > 1:
                need = self.next_len(name, "on_full", body["on_full"])
                if held["held"] + self.reserved(name) + need > self.cap(name):
                    return refusal("buffer_full", "no room for the service's own lines")
            if change:
                setting["on_full"] = body["on_full"]
                if held["next"] > 1:
                    self.append(name, "on_full", body["on_full"])
                if body["on_full"] == "mark_gap":
                    held["hold"] = False
                self.check_marks(name)
            if "buffer" in body:
                setting["buffer"] = body["buffer"]
            return compact({"trace_full": {"on_full": setting["on_full"],
                                           "buffer": setting["buffer"],
                                           "ceiling": self.ceiling}})

    def state(self, agent):
        pids = [agent.worker.pid] if agent.worker is not None else []
        return {"kind": "state", "state": agent.state, "constituents": pids}

    def open_intake(self, agent):
        """The run's intake opened, or the word its opening is refused with: `busy`
        where an intake of the agent still stands after 5 seconds, `buffer_full` where
        the run's own lines would not fit the room (section 8.5.2). Under cond."""
        name = agent.name
        held = self.feeds[name]
        deadline = time.monotonic() + BUSY_WAIT
        while held["open"]:
            left = deadline - time.monotonic()
            if left <= 0:
                return "busy"
            self.cond.wait(min(left, 0.05))
        size = self.settings[name]["buffer"]
        need = (FEED_MAX if held["next"] == 1 else 0) + RUN_MAX + GAP_MAX + END_MAX
        if held["held"] + need > self.cap(name, size):
            return "buffer_full"
        run = {"size": size, "last": held["next"]}
        held["runs"].append(run)
        started = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
        held.update(open=True, standing=run, hold=False, gap=None)
        self.append(name, "run", {"started": started,
                                  "on_full": self.settings[name]["on_full"],
                                  "buffer": size})
        # A run already past the mark is held from its start.
        self.check_marks(name)
        return run

    @staticmethod
    def refused_load(word=None):
        """Admin's answer to a load or a leave its sink refused: the floor's
        `LifecycleRefusal::DescriptorsUnusable`, which carries the service's word
        where the service refused the run's intake."""
        return 1, {"kind": "descriptors_unusable", **({"word": word} if word else {})}

    def verb(self, agent, verb):
        if verb == "show":
            with self.cond:
                return 0, self.state(agent)
        if verb == "load":
            return self.load(agent)
        if verb in ("unload", "force-unload"):
            return self.unload(agent, graceful=verb == "unload")
        return 1, {"kind": "verb_unknown"}

    def load(self, agent):
        with self.cond:
            if agent.state != "unloaded":
                return 1, {"kind": "refused", "why": agent.state}
            agent.state = "loading"
        time.sleep(LOAD_TAKES)
        with self.cond:
            run = self.open_intake(agent)
            if isinstance(run, str):
                agent.state = "unloaded"
                return self.refused_load(run)
            proc = subprocess.Popen([self.worker_binary, "1000"])
            agent.state, agent.worker, agent.leaving = "idle", proc, False
            agent.run = run
        threading.Thread(target=agent.watch, args=(proc,), daemon=True).start()
        load = {"kind": "load"}
        if agent.unclean is not None:
            load["payload"] = {"reset": {"prior_run": agent.unclean,
                                         "reason": "no-clean-unload"}}
        # The load's own records reach the sink within 10 seconds, or it is refused:
        # the kernel's buffer takes them where the service reads none.
        if self.worker_line(agent.name, load, run, bound=SINK_BOUND, commit=True) == "late":
            with self.cond:
                agent.leaving = True
                self.close_run(agent.name, "closed", pending=load)
                agent.state, agent.worker, agent.run = "unloaded", None, None
            proc.kill()
            proc.wait()
            return self.refused_load()
        with self.cond:
            agent.unclean = run_id()
            return 0, self.state(agent)

    def unload(self, agent, graceful=True):
        """The leave: after the turn that runs, a graceful leave's wind-down turn, its
        `unload` record, then `end`. A leave past `UNLOAD_BOUND` forfeits its records
        and is refused."""
        with self.cond:
            if agent.state != "idle":
                return 1, {"kind": "refused", "why": agent.state}
            run = self.feeds[agent.name]["standing"]
            proc, agent.leaving = agent.worker, True
        deadline = time.monotonic() + UNLOAD_BOUND
        got = "late"
        if agent.turning.acquire(timeout=UNLOAD_BOUND):
            try:
                leave = (WIND_DOWN_TURN if graceful else []) + [{"kind": "unload"}]
                for value in leave:
                    got = self.worker_line(agent.name, value, run,
                                           bound=max(0.0, deadline - time.monotonic()))
                    if got not in ("kept", "dropped"):
                        break
            finally:
                agent.turning.release()
        with self.cond:
            agent.state, agent.worker, agent.run = "unloaded", None, None
            held = self.feeds[agent.name]
            if got == "late":
                # The line read and not kept stays; the intake stands until lines
                # are taken (section 8.5.5).
                stalled = held["stalled"]
                held.update(closing=True, stalled=None, socket=[],
                            backlog=held["socket"] + ([stalled] if stalled is not None
                                                      else []))
                self.drain_backlog(agent.name)
            elif held["standing"] is run and run is not None:
                self.close_run(agent.name, "closed")
                agent.unclean = None
        proc.kill()
        proc.wait()
        if got == "late":
            return self.refused_load()
        with self.cond:
            return 0, self.state(agent)


class Trace:
    """One trace connection: a reader of asks and a writer of lines (8.5.3)."""

    def __init__(self, service, sock, reader, agent):
        self.service, self.sock, self.reader, self.agent = service, sock, reader, agent
        self.cursor = None
        # The highest line given to the writer, the highest written whole, and the
        # highest `taken` that waits for its line's write.
        self.begun = 0
        self.sent = 0
        self.waiting = 0
        self.out = []
        self.closing = False
        self.ended = False
        self.last_send = time.monotonic()

    def serve(self):
        service = self.service
        with service.cond:
            older = service.traces.get(self.agent)
            service.traces[self.agent] = self
            service.feeds.setdefault(self.agent, service.new_feed())
        if older is not None:
            older.end()
        threading.Thread(target=self.write, daemon=True).start()
        try:
            while True:
                try:
                    raw = self.reader.line()
                    ask = self.judge(raw)
                except ValueError:
                    ask = None
                with service.cond:
                    if ask is None:
                        self.refuse()
                        return
                    self.act(*ask)
                    service.cond.notify_all()
                    if self.closing:
                        return
        finally:
            with service.cond:
                while self.out and not self.ended:
                    service.cond.wait(1.0)
            self.end()

    def judge(self, raw):
        """(ask, n) of a connector's line, or None where it is malformed."""
        try:
            value = feed.strict(raw)
        except feed.Bad:
            return None
        if not isinstance(value, dict) or len(value) != 1:
            return None
        (ask, body), = value.items()
        if ask not in ("from", "taken") or not isinstance(body, dict) or list(body) != ["n"]:
            return None
        n = body["n"]
        if not feed.is_int(n) or n < 1:
            return None
        return ask, n

    def refuse(self):
        self.out.append(refusal("ask_malformed"))
        self.closing = True
        self.service.cond.notify_all()

    def act(self, ask, n):
        held = self.service.feeds[self.agent]
        if ask == "from":
            if n > held["next"]:
                self.refuse()
            elif n < held["oldest"]:
                self.out.append(compact({"gone": {"oldest": held["oldest"]}}))
                self.cursor = held["oldest"]
            else:
                self.cursor = n
        else:
            if n > self.begun:
                self.refuse()
                return
            if n > self.sent:
                self.waiting = max(self.waiting, n)
            self.free(min(n, self.sent))

    def free(self, n):
        """Frees every line through `n` (under cond)."""
        held = self.service.feeds[self.agent]
        if n < held["oldest"]:
            return
        for k in range(held["oldest"], n + 1):
            held["lines"].pop(k, None)
            held["held"] -= held["sizes"].pop(k, 0)
        held["oldest"] = n + 1
        if self.agent in self.service.agents:
            self.service.freed(self.agent)

    def end(self):
        with self.service.cond:
            if self.ended:
                return
            self.ended = True
            if self.service.traces.get(self.agent) is self:
                del self.service.traces[self.agent]
            self.service.cond.notify_all()
        hang_up(self.sock)

    def next_line(self):
        """The next line to send, or None (under cond)."""
        if self.out:
            return self.out.pop(0), None
        if self.closing or self.cursor is None:
            return None
        held = self.service.feeds[self.agent]
        raw = held["lines"].get(self.cursor)
        if raw is not None:
            return raw, self.cursor
        if (self.cursor == held["next"]
                and time.monotonic() - self.last_send >= IDLE_AFTER):
            return compact({"idle": {"next": held["next"]}}), None
        return None

    def write(self):
        service = self.service
        while True:
            with service.cond:
                while not self.ended and (item := self.next_line()) is None:
                    if self.closing and not self.out:
                        break
                    service.cond.wait(0.05)
                if self.ended or (self.closing and not self.out and item is None):
                    break
                line, n = item
                if n is not None:
                    self.cursor = n + 1
                    self.begun = max(self.begun, n)
            if not self.whole(line + b"\n"):
                break
            with service.cond:
                self.last_send = time.monotonic()
                if n is not None:
                    self.sent = max(self.sent, n)
                    # A `taken` that came while this line was written.
                    if self.waiting:
                        self.free(min(self.waiting, self.sent))
                        self.waiting = 0 if self.waiting <= self.sent else self.waiting
                service.cond.notify_all()
        self.end()

    def whole(self, data):
        """Write `data` whole within 10 seconds of its first byte, or answer False."""
        view, at = memoryview(data), 0
        first = None
        while at < len(data):
            left = WRITE_WHOLE if first is None else WRITE_WHOLE - (time.monotonic() - first)
            if left <= 0:
                return False
            self.sock.settimeout(left)
            try:
                sent = self.sock.send(view[at:])
            except (socket.timeout, OSError):
                return False
            if first is None and sent:
                first = time.monotonic()
            at += sent
        return True
