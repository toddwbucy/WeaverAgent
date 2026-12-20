#!/usr/bin/env python3
"""The turn driver, tested with no gate: its text and its line, the door's path, and
one turn against a gate double in this process.

Run: `python3 tools/trace-catcher/test_turns.py`.
"""

import json
import os
import socket
import sys
import tempfile
import threading
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import fixture  # noqa: E402
import live  # noqa: E402
import turns  # noqa: E402
import wire  # noqa: E402


class Text(unittest.TestCase):
    def test_the_stub_reads_the_sizes_the_text_names(self):
        self.assertEqual(turns.text(20, tag="turn-1"), "turn-1 size:20")
        self.assertEqual(turns.text(request=4096), "request:4096")
        self.assertEqual(turns.text(10, 30, tag="t"), "t size:10 request:30")
        self.assertEqual(turns.text(tag="turn-2"), "turn-2")

    def test_an_emission_past_the_answer_or_a_pad_past_the_budget_is_refused(self):
        with self.assertRaises(ValueError):
            turns.text(turns.EMISSION_MAX + 1)
        with self.assertRaises(ValueError):
            turns.text(request=turns.STUB_BUDGET)
        turns.text(request=turns.STUB_BUDGET - 64)

    def test_the_line_is_compact_and_bounded(self):
        self.assertEqual(turns.line("a b"), b'{"text":"a b"}\n')
        with self.assertRaises(ValueError):
            turns.line("x" * turns.LINE_BOUND)


class GatePath(unittest.TestCase):
    def test_the_door_is_under_the_agents_coordination_root(self):
        with tempfile.TemporaryDirectory() as base:
            os.makedirs(os.path.join(base, "cta1"))
            with open(os.path.join(base, "cta1", "coordination-root"), "w") as f:
                f.write("/run/weaver-cta1\n")
            self.assertEqual(turns.gate_path("cta1", base),
                             "/run/weaver-cta1/weaver.run/cta1/gate/gate.sock")
            with open(os.path.join(base, "cta1", "coordination-root"), "w") as f:
                f.write("\n")
            with self.assertRaises(ValueError):
                turns.gate_path("cta1", base)


class GateRow:
    """The part of a row the driver uses: its recorder, its dial and its asserts."""

    def __init__(self, case):
        self.case = case
        self.rec = fixture.Recorder("Z99", "turns", "")
        self.conns = []

    def dial(self, who, purpose, path):
        sock = live.dial_as(1, None, path)[0]
        conn = wire.Conn.connected(sock, f"c{len(self.conns) + 1}", self.rec)
        self.conns.append((conn, purpose))
        return conn

    def __getattr__(self, name):
        return getattr(self.case, name)


class Gate(unittest.TestCase):
    """A gate double: reads one line per connection and answers it, or closes."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(prefix="ct-gate-")
        self.path = os.path.join(self.dir.name, "gate.sock")
        self.server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.server.bind(self.path)
        self.server.listen(8)
        self.got, self.answer = [], b'{"text":"0123456789abcdef0123"}\n'
        self.stop = False
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()

    def tearDown(self):
        # A close does not wake an accept in another thread: a connect does.
        self.stop = True
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as wake:
            wake.connect(self.path)
        self.thread.join(timeout=5)
        self.server.close()
        self.dir.cleanup()

    def serve(self):
        while True:
            try:
                peer, _ = self.server.accept()
            except OSError:
                return
            if self.stop:
                peer.close()
                return
            with peer:
                data = b""
                while not data.endswith(b"\n"):
                    chunk = peer.recv(65536)
                    if not chunk:
                        break
                    data += chunk
                self.got.append(data)
                if self.answer:
                    peer.sendall(self.answer)

    def test_one_line_in_and_one_line_out_every_byte_recorded(self):
        row = GateRow(self)
        gate = turns.Turns(row, "cta1", who="root", path=self.path)
        got = gate.turn(20)
        self.assertEqual(got, {"text": "0123456789abcdef0123"})
        self.assertEqual(self.got, [b'{"text":"turn-1 size:20"}\n'])
        sent = [s for s in row.rec.steps if s.get("dir") == "send"]
        recv = [s for s in row.rec.steps if s.get("dir") == "recv"]
        self.assertEqual(fixture.decode(sent[0]["segments"]), self.got[0])
        self.assertEqual(fixture.decode(recv[0]["segments"]), self.answer)
        self.assertEqual(row.conns[0][1], "gate")
        self.assertEqual(live.global_faults(self.answer, "gate"), [])
        gate.turn()
        self.assertEqual(self.got[1], b'{"text":"turn-2"}\n')

    def test_a_gate_that_closes_unanswered_fails_the_turn(self):
        self.answer = b""
        row = GateRow(self)
        gate = turns.Turns(row, "cta1", who="root", path=self.path)
        with self.assertRaises(AssertionError):
            gate.send("x")

    def test_an_answer_with_no_text_is_no_turn_answered(self):
        self.answer = json.dumps({"refused": "x"}).encode() + b"\n"
        row = GateRow(self)
        gate = turns.Turns(row, "cta1", who="root", path=self.path)
        self.assertEqual(gate.send("x"), {"refused": "x"})
        with self.assertRaises(AssertionError):
            gate.turn()


if __name__ == "__main__":
    unittest.main()
