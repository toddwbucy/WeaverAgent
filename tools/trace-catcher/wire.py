#!/usr/bin/env python3
"""One connection to the weaver-admin service, per `weaver-admin-operator-contract`
section 8.2, every line it sends and receives kept by the row's recorder.

Standard library alone. The socket is the service's, `/run/weaver-admin.sock`, unless
a row names another (the unit tests name a socket pair's end).

- `opening(version, purpose, agent)` is the opening line's exact bytes.
- `Conn.send(data)` writes bytes as given, so a row can send a line malformed on purpose.
- `Conn.line(timeout)` reads one line, without its newline, a byte at a time past what
  it holds, and answers `EOF` where the service closed first. Bytes after the line stay
  for the next call. A line longer than `bound` raises `TooLong` and keeps nothing.
"""

import json
import socket
import time

SOCKET = "/run/weaver-admin.sock"
EOF = None
READ = 65536


class TooLong(ValueError):
    """A line past the bound the row set."""


class Silent(TimeoutError):
    """No whole line within the row's time."""


def opening(version, purpose, agent):
    body = {"version": version, "purpose": purpose, "agent": agent}
    return json.dumps({"weaver_admin": body}, separators=(",", ":")).encode() + b"\n"


def ask(name, **members):
    """A connector's line: `ask("from", n=1)` is `{"from":{"n":1}}` and its newline."""
    return json.dumps({name: members}, separators=(",", ":")).encode() + b"\n"


class Conn:
    def __init__(self, sock, label, recorder):
        self.sock = sock
        self.label = label
        self.rec = recorder
        self.held = bytearray()
        self.scanned = 0
        self.ended = False

    @classmethod
    def connected(cls, sock, label, recorder):
        """A connection another process dialed and passed here (`live.dial_as`)."""
        recorder.event(label, "connect")
        return cls(sock, label, recorder)

    @classmethod
    def dial(cls, label, recorder, path=SOCKET, timeout=10.0):
        sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM | socket.SOCK_CLOEXEC)
        sock.settimeout(timeout)
        sock.connect(path)
        recorder.event(label, "connect")
        return cls(sock, label, recorder)

    def send(self, data):
        """Write `data` whole. **What reached the peer is recorded even where a send
        raises** (CodeRabbit on #844, the class of `rows_inject.Intake.write_within`):
        `sendall` reports no progress, so a pipe closed part way would leave the
        fixture without bytes the service read."""
        self.sock.settimeout(10.0)
        view = memoryview(data)
        sent = 0
        try:
            while sent < len(data):
                sent += self.sock.send(view[sent:])
        finally:
            if sent:
                self.rec.bytes(self.label, "send", data[:sent])

    def line(self, timeout=10.0, bound=16 * 1024 * 1024 + 1024 * 1024):
        """One line without its newline, or EOF."""
        deadline = time.monotonic() + timeout
        while (at := self.held.find(b"\n", self.scanned)) < 0:
            self.scanned = len(self.held)
            if self.ended:
                if self.held:
                    data, self.held, self.scanned = bytes(self.held), bytearray(), 0
                    self.rec.bytes(self.label, "recv", data)
                return EOF
            if len(self.held) > bound:
                raise TooLong(f"{self.label}: a line past {bound} bytes")
            left = deadline - time.monotonic()
            if left <= 0:
                raise Silent(f"{self.label}: no whole line within {timeout} s")
            self.sock.settimeout(left)
            try:
                chunk = self.sock.recv(READ)
            except socket.timeout:
                raise Silent(f"{self.label}: no whole line within {timeout} s") from None
            except ConnectionResetError:
                chunk = b""
            if not chunk:
                self.ended = True
                self.rec.event(self.label, "eof")
                continue
            self.held += chunk
        # A line that came whole is judged too, not only one still arriving
        # (CodeRabbit on #844): its newline can come in the read that passed
        # the bound, or behind an earlier line.
        if at > bound:
            raise TooLong(f"{self.label}: a line past {bound} bytes")
        data = bytes(self.held[:at + 1])
        del self.held[:at + 1]
        self.scanned = 0
        self.rec.bytes(self.label, "recv", data)
        return data[:-1]

    def quiet(self, seconds):
        """True where nothing arrives for `seconds`; the bytes that did stay held."""
        if self.held or self.ended:
            return False
        self.sock.settimeout(seconds)
        try:
            chunk = self.sock.recv(READ)
        except socket.timeout:
            return True
        if not chunk:
            self.ended = True
            self.rec.event(self.label, "eof")
            return False
        self.held += chunk
        return False

    def shut(self):
        """Shut the writing side: the service reads the connection's end."""
        self.sock.shutdown(socket.SHUT_WR)
        self.rec.event(self.label, "shut")

    def close(self):
        self.sock.close()
        self.rec.event(self.label, "close")


def answer(raw):
    """Read the service's answer to an opening: ("open", version, instance) or
    ("refused", word, body)."""
    value = json.loads(raw)
    if isinstance(value, dict) and len(value) == 1:
        (key, body), = value.items()
        if key == "open" and isinstance(body, dict) and sorted(body) == ["instance", "version"]:
            return ("open", body["version"], body["instance"])
        if key == "refused" and isinstance(body, dict) and isinstance(body.get("word"), str):
            return ("refused", body["word"], body)
    raise ValueError(f"no answer to an opening: {raw[:200]!r}")
