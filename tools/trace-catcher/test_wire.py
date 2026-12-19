#!/usr/bin/env python3
"""The wire's own tests, with no service: a socket pair stands for it, and each read
is checked against what the far end wrote and how it closed.

Run: `python3 tools/trace-catcher/test_wire.py`. Standard library alone.
"""

import os
import socket
import sys
import threading
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import fixture  # noqa: E402
import wire  # noqa: E402


def pair(case):
    near, far = socket.socketpair(socket.AF_UNIX, socket.SOCK_STREAM)
    case.addCleanup(near.close)
    case.addCleanup(far.close)
    rec = fixture.Recorder("X00", "wire", "-")
    return wire.Conn(near, "c1", rec), far, rec


class Lines(unittest.TestCase):
    def test_the_opening_and_an_ask_are_exact(self):
        self.assertEqual(wire.opening(11, "trace", "cta1"),
                         b'{"weaver_admin":{"version":11,"purpose":"trace","agent":"cta1"}}\n')
        self.assertEqual(wire.ask("from", n=1), b'{"from":{"n":1}}\n')
        self.assertEqual(wire.ask("taken", n=17), b'{"taken":{"n":17}}\n')

    def test_lines_split_across_reads_and_joined_in_one(self):
        conn, far, rec = pair(self)
        far.sendall(b'{"a":1}\n{"b"')
        self.assertEqual(conn.line(1), b'{"a":1}')
        far.sendall(b':2}\n{"c":3}\n')
        self.assertEqual(conn.line(1), b'{"b":2}')
        self.assertEqual(conn.line(1), b'{"c":3}')
        far.close()
        self.assertIs(conn.line(1), wire.EOF)
        self.assertEqual([s["dir"] for s in rec.steps], ["recv", "recv", "recv", "eof"])

    def test_a_partial_line_before_the_close_is_kept_and_eof_answered(self):
        conn, far, rec = pair(self)
        far.sendall(b'{"partial"')
        far.close()
        self.assertIs(conn.line(1), wire.EOF)
        self.assertEqual(rec.steps[-1]["len"], len(b'{"partial"'))

    def test_silence_is_named(self):
        conn, far, _ = pair(self)
        far.sendall(b'{"no newline"')
        with self.assertRaises(wire.Silent):
            conn.line(0.2)
        far.sendall(b"}\n")
        self.assertEqual(conn.line(1), b'{"no newline"}')

    def test_a_line_past_the_bound(self):
        conn, far, _ = pair(self)
        far.sendall(b"x" * 5000)
        with self.assertRaises(wire.TooLong):
            conn.line(1, bound=4096)

    def test_a_whole_line_past_the_bound(self):
        """A line whose newline came in the read that passed the bound is too
        long as well. Perturbation: judge only a line still arriving, and it
        is returned."""
        conn, far, _ = pair(self)
        far.sendall(b"x" * 5000 + b"\n")
        with self.assertRaises(wire.TooLong):
            conn.line(1, bound=4096)

    def test_an_8_mib_line_read_whole(self):
        conn, far, rec = pair(self)
        data = b'{"e":"' + fixture.pattern(8 * 1024 * 1024) + b'"}\n'
        writer = threading.Thread(target=far.sendall, args=(data,))
        writer.start()
        self.assertEqual(conn.line(10), data[:-1])
        writer.join()
        self.assertEqual(fixture.decode(rec.steps[-1]["segments"]), data)

    def test_quiet_holds_what_arrived(self):
        conn, far, _ = pair(self)
        self.assertTrue(conn.quiet(0.1))
        far.sendall(b'{"idle":{"next":1}}\n')
        self.assertFalse(conn.quiet(1))
        self.assertEqual(conn.line(1), b'{"idle":{"next":1}}')

    def test_send_is_recorded_as_given(self):
        conn, far, rec = pair(self)
        conn.send(b'{"from":{"n":1} \n')
        self.assertEqual(far.recv(100), b'{"from":{"n":1} \n')
        self.assertEqual(fixture.decode(rec.steps[-1]["segments"]), b'{"from":{"n":1} \n')


class PartSent(unittest.TestCase):
    """A send that raises part way records what reached the peer (CodeRabbit on
    #844). Perturbation: `Conn.send` back on `sendall`, recording nothing."""

    def test_the_bytes_before_a_closed_pipe_are_recorded(self):
        conn, far, rec = pair(self)
        near = conn.sock

        class Breaks:
            calls = 0

            def settimeout(self, seconds):
                pass

            def send(self, view):
                Breaks.calls += 1
                if Breaks.calls == 1:
                    return near.send(view[:3])
                raise BrokenPipeError

            def sendall(self, data):
                near.sendall(data[:3])
                raise BrokenPipeError

        conn.sock = Breaks()
        with self.assertRaises(BrokenPipeError):
            conn.send(b"abcdef\n")
        self.assertEqual(far.recv(16), b"abc")
        self.assertTrue(rec.steps, "the three bytes the peer read are not recorded")
        self.assertEqual(fixture.decode(rec.steps[-1]["segments"]), b"abc")

    def test_a_whole_send_is_recorded_once(self):
        conn, far, rec = pair(self)
        conn.send(b"abcdef\n")
        self.assertEqual(far.recv(16), b"abcdef\n")
        self.assertEqual(len(rec.steps), 1)
        self.assertEqual(fixture.decode(rec.steps[0]["segments"]), b"abcdef\n")


class Answers(unittest.TestCase):
    def test_open_and_refused(self):
        self.assertEqual(wire.answer(b'{"open":{"version":11,"instance":"0123456789abcdef"}}'),
                         ("open", 11, "0123456789abcdef"))
        word = wire.answer(b'{"refused":{"word":"full","detail":"x"}}')
        self.assertEqual(word[:2], ("refused", "full"))
        for bad in (b'{"open":{"version":11}}', b'{"hold":{}}', b"[]"):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                wire.answer(bad)


if __name__ == "__main__":
    unittest.main()
