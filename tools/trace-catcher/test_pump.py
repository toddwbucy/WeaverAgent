#!/usr/bin/env python3
"""The pump's marks, its landing and its positions, and the tail's counting, against a
fake feed: a gate whose every turn writes numbered, chained lines into a trace the
tail reads.

Run: `python3 tools/trace-catcher/test_pump.py`. Standard library alone.
"""

import os
import sys
import threading
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import feed  # noqa: E402
import fixture  # noqa: E402
import pump  # noqa: E402
import service_double  # noqa: E402
import turns  # noqa: E402
import wire  # noqa: E402

MIB = pump.MIB
SIZE = 32 * MIB


class FakeTrace:
    """A trace connection's reading side: feed lines numbered and chained as written,
    each read once, and every `taken` kept."""

    def __init__(self):
        self.cond = threading.Condition()
        self.queue, self.lines, self.taken, self.sent = [], {}, 0, []
        self.n, self.prev, self.closed = 0, feed.ZEROS, False

    def write(self, name, body):
        with self.cond:
            self.n += 1
            raw = service_double.line_bytes(self.n, self.prev, name, body)
            self.prev = feed.digest(raw)
            self.queue.append(raw)
            self.cond.notify_all()

    def close(self):
        with self.cond:
            self.closed = True
            self.cond.notify_all()

    def read(self, timeout=10):
        with self.cond:
            if not self.queue and not self.closed:
                self.cond.wait(timeout)
            if self.queue:
                raw = self.queue.pop(0)
                kind, value = feed.classify(raw)
                self.lines[value] = raw
                return ("feed", value, feed.split_line(raw)[2], raw)
            if self.closed:
                return None
        raise wire.Silent("nothing")

    def take(self, n):
        self.sent.append(n)
        self.taken = max(self.taken, n)


class FakeGate:
    """Each turn writes turn.started, a model.request of its pad and turn.closed."""

    def __init__(self, trace):
        self.trace, self.pads = trace, []

    def turn(self, emission=None, request=None, timeout=None):
        turns.text(emission, request)
        self.pads.append(request or 0)
        self.trace.write("event", {"kind": "turn.started"})
        self.trace.write("event", {"kind": "model.request",
                                   "pad": fixture.pattern(request or 0).decode()})
        self.trace.write("event", {"kind": "turn.closed"})
        return {"text": "ok"}


class Row(unittest.TestCase):
    """A test case standing in for the row the pump and the tail serve."""

    def setUp(self):
        self.rec = fixture.Recorder("Z99", "pump", "")
        self.trace = FakeTrace()
        self.gate = FakeGate(self.trace)
        self.saved = pump.HOLD_SETTLE
        pump.HOLD_SETTLE = 0
        self.tail = pump.Tail(self, self.trace)

    def tearDown(self):
        pump.HOLD_SETTLE = self.saved
        self.trace.close()
        self.tail.stop()


class Marks(unittest.TestCase):
    def test_the_marks_are_the_contracts(self):
        """`hold` past the size less 8 MiB, `go` at half (section 8.5.2).

        Perturbation: the hold mark at half the size, and this fails."""
        self.assertEqual(pump.hold_mark(SIZE), 24 * MIB)
        self.assertEqual(pump.go_mark(SIZE), 16 * MIB)
        self.assertEqual(pump.hold_mark(64 * MIB), 56 * MIB)

    def test_the_next_turn_pads_then_lands_then_crosses(self):
        mark, over = pump.hold_mark(SIZE), 2000
        self.assertIsNone(pump.next_turn(mark + 1, mark, over))
        self.assertEqual(pump.next_turn(mark, mark, over), ("pad", pump.PAD))
        self.assertEqual(pump.next_turn(0, mark, None, final=SIZE), ("pad", pump.PAD))
        self.assertEqual(pump.next_turn(0, mark, over, final=SIZE), ("pad", pump.PAD))
        held = mark - pump.PAD
        self.assertEqual(pump.next_turn(held, mark, over, final=SIZE),
                         ("land", pump.PAD - over - pump.GUARD))
        held = mark - pump.GUARD
        self.assertEqual(pump.next_turn(held, mark, over, final=SIZE),
                         ("cross", pump.MAX_PAD))
        self.assertEqual(pump.next_turn(held, mark, over, final=held + over + 10),
                         ("cross", 10))

    def test_take_positions_straddle_the_level(self):
        sizes = [(1, 10), (2, 20), (3, 30), (4, 40)]
        self.assertEqual(pump.take_positions(sizes, 50), (2, 3))
        self.assertEqual(pump.take_positions(sizes, 70), (1, 2))
        self.assertEqual(pump.take_positions(sizes, 100), (None, 1))
        self.assertEqual(pump.take_positions(sizes, 0), (3, 4))


class TailCounts(Row):
    def test_the_tail_counts_the_held_bytes_and_takes(self):
        """Every line received above the last `taken`, with its newline.

        Perturbation: count a line without its newline, and the sums are off."""
        for kind in ("turn.started", "message.user", "turn.closed"):
            self.trace.write("event", {"kind": kind})
        got = self.tail.wait("turn.closed", timeout=5)
        self.assertIsNotNone(got)
        sizes = [len(raw) + 1 for _, raw in sorted(self.trace.lines.items())]
        self.assertEqual(self.tail.held, sum(sizes))
        self.assertEqual(self.tail.peak, sum(sizes))
        self.tail.take(2)
        self.assertEqual(self.trace.sent, [2])
        self.assertEqual(self.tail.held, sizes[2])
        self.assertEqual(self.tail.peak, sum(sizes))
        self.assertEqual(self.tail.held_lines(), [(3, sizes[2])])
        self.assertEqual(self.tail.crossing(sizes[0]), 2)
        self.assertEqual([label for _, label in self.tail.since()],
                         ["turn.started", "message.user", "turn.closed"])

    def test_quiet_and_eof(self):
        self.assertTrue(self.tail.quiet(0.3))
        self.trace.write("on_full", "mark_gap")
        self.assertIsNotNone(self.tail.wait("on_full", timeout=5))
        self.trace.close()
        self.assertTrue(self.tail.wait_eof(5))


class Fill(Row):
    def test_a_fill_stops_once_the_mark_is_passed(self):
        """Turns of 4 MiB until the held bytes pass 24 MiB, every turn waited for in
        the feed: the crossing line is the first past the mark.

        Perturbation: stop the fill at the mark rather than past it, and it ends a
        turn early."""
        crossed = pump.Pump(self, self.gate, self.tail).fill(SIZE)
        self.assertGreater(self.tail.held, pump.hold_mark(SIZE))
        self.assertEqual(crossed, self.tail.crossing(pump.hold_mark(SIZE)))
        before = self.tail.held - len(self.trace.lines[crossed]) - 1 - sum(
            len(self.trace.lines[n]) + 1 for n in self.trace.lines if n > crossed)
        self.assertLessEqual(before, pump.hold_mark(SIZE))
        self.assertEqual(set(self.gate.pads), {pump.PAD})

    def test_a_fill_lands_under_the_mark_and_crosses_toward_its_level(self):
        """With a level named, the turn before the crossing lands within the guard
        under the mark, and the crossing turn carries the stub's most.

        Perturbation: land the turn at the mark itself and it crosses early."""
        pumped = pump.Pump(self, self.gate, self.tail)
        pumped.closed_turn(0)
        crossed = pumped.fill(SIZE, final=SIZE)
        self.assertIsNotNone(crossed)
        self.assertEqual(self.gate.pads[-1], pump.MAX_PAD)
        landed = self.tail.held - pump.MAX_PAD - pumped.overhead
        self.assertLessEqual(landed, pump.hold_mark(SIZE))
        self.assertGreater(landed, pump.hold_mark(SIZE) - 2 * pump.GUARD - pumped.overhead)
        self.assertLessEqual(self.tail.held, SIZE)

    def test_a_landing_fill_stops_before_its_crossing_turn(self):
        pumped = pump.Pump(self, self.gate, self.tail)
        pad = pumped.fill(SIZE, final=SIZE + pump.EIGHT_MIB, land=True)
        self.assertEqual(pad, pump.MAX_PAD)
        self.assertLessEqual(self.tail.held, pump.hold_mark(SIZE))
        self.assertNotIn(pump.MAX_PAD, self.gate.pads)


class Pending(unittest.TestCase):
    def test_a_pending_turn_keeps_its_answer_or_its_error(self):
        class Gate:
            def __init__(self, fail):
                self.fail = fail

            def turn(self, emission=None, request=None, timeout=None):
                time.sleep(0.1)
                if self.fail:
                    raise AssertionError("the gate closed without an answer")
                return {"text": "ok"}

        ok = pump.Pending(Gate(False), pad=0)
        self.assertFalse(ok.done(0))
        self.assertTrue(ok.done(5))
        self.assertEqual(ok.answer, {"text": "ok"})
        failed = pump.Pending(Gate(True))
        self.assertTrue(failed.done(5))
        self.assertIsNone(failed.answer)
        self.assertIsInstance(failed.error, AssertionError)


if __name__ == "__main__":
    unittest.main()
