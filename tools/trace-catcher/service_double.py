#!/usr/bin/env python3
"""A double of the service's trace for the offline suites: enough of
`weaver-admin-operator-contract` section 8 that every loaded row's body runs offline.

It is the rows' own reading of the contract, written once more, so a row that misreads
what it receives fails here before a live session. It is no reference for the service:
what it holds is what the rows need, and no more.

- **The control socket** answers an opening of each purpose. On `control` it runs
  `show`, `load`, `unload` and `force-unload` as verbs (`started`, then `ran`). It also
  runs `install_loop`'s framed ask (section 8.9) and `trace_full` (section 8.5.4).
  Every verb writes a line to the agent's `admin.log`, and `trace_full` writes none. A
  load takes `LOAD_TAKES` seconds between `started` and `ran`.
- **The feed** (section 8.5.1) is each agent's numbered, chained lines: `feed` first,
  then `run`, the events, `on_full` and `end`. A load writes `run` and a `load` event,
  and an unload writes an `unload` event and `end` `closed`. The worker's death writes
  `end` `closed` alone, and the service's stop writes `end` `stopping`.
- **The exchange** (section 8.5.3) serves `from` and `taken`, one ask a line of at most
  4096 bytes. It sends `gone` below the oldest line held, and `idle` after 5 seconds
  sent nothing while caught up. A newer connection replaces the older, and a line not
  taken whole within 10 seconds of its first byte closes the connection.
- **Each agent's gate** takes one turn a connection, writes the turn's events, and
  answers `{"text":...}`. A text naming `request:<n>` pads the `model.request` event
  with `n` bytes.
- **The worker** is a real process named `worker`, a copy of `sleep`, so a row can find
  it by its command name and kill it.

The double stands in a temporary directory. `stop`, `start` and `restart` stand in for
the unit's, and `ready` answers the instance once it serves.
"""

import hashlib
import json
import os
import shutil
import socket
import subprocess
import threading
import time

import feed

VERSION = 11
CEILING = 67108864
IDLE_AFTER = 5.0
WRITE_WHOLE = 10.0
ASK_BOUND = 4096
LOAD_TAKES = 0.5
STOP_WAITS = 30.0


def compact(value):
    return json.dumps(value, separators=(",", ":")).encode()


def refusal(word, detail="refused by the double"):
    return compact({"refused": {"word": word, "detail": detail}})


class Closed(Exception):
    pass


class Reader:
    """Lines and framed bytes off one socket, each line bounded."""

    def __init__(self, sock, bound=None):
        self.sock, self.bound, self.held = sock, bound, bytearray()

    def fill(self):
        try:
            chunk = self.sock.recv(65536)
        except OSError:
            chunk = b""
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


class Agent:
    """One agent's standing, which outlives a restart of the service."""

    def __init__(self, service, name):
        self.service, self.name = service, name
        self.state = "unloaded"
        self.worker = None
        self.leaving = False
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
        pad = int(sizes.get("request", "0"))
        emission = int(sizes.get("size", "8"))
        service = self.service
        with service.cond:
            if self.state != "idle":
                hang_up(conn)
                return
            for value in ({"kind": "turn.started"}, {"kind": "message.user", "text": text},
                          {"kind": "model.request", "pad": "x" * pad},
                          {"kind": "model.output"}, {"kind": "message.assistant"},
                          {"kind": "turn.closed"}):
                service.event(self.name, value)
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
                service.append(self.name, "end", {"reason": "closed"})
                service.feeds[self.name]["open"] = False
                self.state, self.worker = "unloaded", None


class Service:
    def __init__(self, root, agents=("cta1", "cta2")):
        self.root = root
        self.path = os.path.join(root, "admin.sock")
        self.admin_root = os.path.join(root, "admin")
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

    def start(self):
        with self.cond:
            self.count += 1
            self.instance = hashlib.sha256(b"%d" % self.count).hexdigest()[:16]
            self.feeds = {name: {"lines": {}, "next": 1, "oldest": 1, "open": False,
                                 "prev": feed.ZEROS}
                          for name in self.agents}
            self.settings = {name: {"on_full": "hold", "buffer": CEILING}
                             for name in self.agents}
            self.traces = {}
            self.serving = True

    def stop(self):
        """Each open run's `end` `stopping`, a wait of up to 30 seconds for each
        connected catcher to take every line held, then every connection closed and
        every run ended (8.5.5)."""
        with self.cond:
            for name, held in self.feeds.items():
                if held["open"]:
                    self.append(name, "end", {"reason": "stopping"})
                    held["open"] = False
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
                if agent.worker is not None:
                    agent.leaving = True
                    leaving.append(agent.worker)
                    agent.worker, agent.state = None, "unloaded"
            self.cond.notify_all()
        for sock in socks:
            hang_up(sock)
        for proc in leaving:
            proc.kill()
            proc.wait()

    def restart(self):
        self.stop()
        self.start()

    def systemctl(self, verb, unit):
        {"stop": self.stop, "start": self.start, "restart": self.restart}[verb]()

    def ready(self, timeout=60.0):
        return self.instance

    def close(self):
        self.stop()
        hang_up(self.listener)
        for agent in self.agents.values():
            hang_up(agent.gate)

    # -- the feed ----------------------------------------------------------------------

    def append(self, agent, name, body):
        """A feed line, `feed` first where the agent's feed has none (under cond)."""
        held = self.feeds[agent]
        if held["next"] == 1 and name != "feed":
            self.append(agent, "feed", {"agent": agent, "instance": self.instance})
        n = held["next"]
        raw = (b'{"n":%d,"prev":"%s","%s":' % (n, held["prev"].encode(), name.encode())
               + compact(body) + b"}")
        held["lines"][n] = raw
        held["prev"] = feed.digest(raw)
        held["next"] = n + 1
        self.cond.notify_all()
        return n

    def event(self, agent, value):
        self.append(agent, "event", value)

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
            loaded = any(a.state != "unloaded" for a in self.agents.values())
            instance = self.instance
        if purpose == "intake" and loaded:
            self.send(sock, refusal("busy"))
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
        agent = self.agents[name]
        while True:
            try:
                (ask, body), = feed.strict(reader.line()).items()
            except (ValueError, AttributeError):
                self.send(sock, refusal("ask_malformed"))
                return
            if ask == "trace_full":
                self.send(sock, compact({"trace_full": self.trace_full(name, body)}))
            elif ask == "install_loop":
                data = reader.exact(body["length"])
                ok = hashlib.sha256(data).hexdigest() == body["sha256"]
                self.send(sock, b'{"started":{}}')
                answer = {"kind": "loop_installed" if ok else "loop_refused"}
                self.send(sock, compact({"ran": {"exit_code": 0 if ok else 1,
                                                 "answer": answer}}))
            elif ask == "verb":
                self.send(sock, b'{"started":{}}')
                agent.log(f"{body['verb']} asked")
                code, answer = self.verb(agent, body["verb"])
                self.send(sock, compact({"ran": {"exit_code": code, "answer": answer}}))
            else:
                self.send(sock, refusal("ask_unknown"))
                return

    def trace_full(self, name, body):
        with self.cond:
            setting = self.settings[name]
            held = self.feeds[name]
            if "on_full" in body and body["on_full"] != setting["on_full"]:
                setting["on_full"] = body["on_full"]
                if held["next"] > 1:
                    self.append(name, "on_full", body["on_full"])
            if "buffer" in body:
                setting["buffer"] = body["buffer"]
            return {"on_full": setting["on_full"], "buffer": setting["buffer"],
                    "ceiling": CEILING}

    def state(self, agent):
        pids = [agent.worker.pid] if agent.worker is not None else []
        return {"kind": "state", "state": agent.state, "constituents": pids}

    def verb(self, agent, verb):
        if verb == "show":
            with self.cond:
                return 0, self.state(agent)
        if verb == "load":
            with self.cond:
                if agent.state != "unloaded":
                    return 1, {"kind": "refused", "why": agent.state}
                agent.state = "loading"
            time.sleep(LOAD_TAKES)
            proc = subprocess.Popen([self.worker_binary, "1000"])
            with self.cond:
                setting = self.settings[agent.name]
                started = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
                self.append(agent.name, "run", {"started": started,
                                                "on_full": setting["on_full"],
                                                "buffer": setting["buffer"]})
                self.feeds[agent.name]["open"] = True
                self.event(agent.name, {"kind": "load"})
                agent.state, agent.worker, agent.leaving = "idle", proc, False
            threading.Thread(target=agent.watch, args=(proc,), daemon=True).start()
            return 0, self.state(agent)
        if verb in ("unload", "force-unload"):
            with self.cond:
                if agent.state != "idle":
                    return 1, {"kind": "refused", "why": agent.state}
                self.event(agent.name, {"kind": "unload"})
                self.append(agent.name, "end", {"reason": "closed"})
                self.feeds[agent.name]["open"] = False
                proc, agent.leaving = agent.worker, True
                agent.state, agent.worker = "unloaded", None
            proc.kill()
            proc.wait()
            with self.cond:
                return 0, self.state(agent)
        return 1, {"kind": "verb_unknown"}


class Trace:
    """One trace connection: a reader of asks and a writer of lines (8.5.3)."""

    def __init__(self, service, sock, reader, agent):
        self.service, self.sock, self.reader, self.agent = service, sock, reader, agent
        self.cursor = None
        self.sent = 0
        self.out = []
        self.closing = False
        self.ended = False
        self.last_send = time.monotonic()

    def serve(self):
        service = self.service
        with service.cond:
            older = service.traces.get(self.agent)
            service.traces[self.agent] = self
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
            if n > self.sent:
                self.refuse()
            elif n >= held["oldest"]:
                for k in range(held["oldest"], n + 1):
                    held["lines"].pop(k, None)
                held["oldest"] = n + 1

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
            if not self.whole(line + b"\n"):
                break
            with service.cond:
                self.last_send = time.monotonic()
                if n is not None:
                    self.sent = max(self.sent, n)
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
