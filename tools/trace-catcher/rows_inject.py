#!/usr/bin/env python3
"""The injector's rows: root's own intake, which the contract opens for any name that
passes the rule (`weaver-admin-operator-contract` sections 8.1 and 8.5.3), writes the
lines a worker would, byte for byte as each row needs them, and reads or leaves unread
the service's `hold` and `go`. No worker is changed and no agent is loaded. A row that
needs no setting writes under its own name of no agent (`ct-i01`, ...). I06, I07 and
I10 set `trace_full`, which the service refuses `agent_unknown` for a name of no agent
(section 8.5.4), so they write under `cta1`, made and never loaded, each after a
restart of the service, so each meets a feed of its own at 1, under `hold`, with no
connection standing from an earlier row.

These are the plan's rows I01 to I10 for the clauses no loaded agent can reach. I04 is
conditional: it stands only where the kernel fails the service's read of a connection
closed with bytes it never read, and it says so and skips where it does not.

Run only through `live.py`, as root on the test machine.
"""

import fcntl
import hashlib
import json
import select
import subprocess
import termios
import time

import feed
import fixture
import live
import wire
from live import AGENT1, CEILING, OWN_ROOM

MIB = 1024 * 1024
MARK = CEILING - 8 * MIB
HALF = CEILING // 2
HOLD, GO = b'{"hold":{}}', b'{"go":{}}'


def big(i, length):
    """A worker's line of `length` bytes, one JSON object, its bulk the pattern. The
    number is a string of four digits: as a JSON number, `0001` would not parse, and
    every line would be `malformed`, never an `event` (the first live session's
    rows, 2026-12-19)."""
    head = b'{"i":"%04d","p":"' % i
    return head + fixture.pattern(length - len(head) - 2) + b'"}'


class Intake:
    """Root's intake for one name, as the worker's end of a run."""

    def __init__(self, row, agent):
        self.row = row
        self.conn = row.opened("intake", agent, who="root")
        self.pending = None
        # **A line left part written is recorded at the row's end** (CodeRabbit
        # on #844): cleanups run last in, first out, so this runs before the
        # row's finish writes the fixture, which then holds the bytes sent.
        row.addCleanup(self.flush)

    def flush(self):
        """Record the part of a pending line already sent, and drop the rest."""
        if self.pending is not None:
            data, sent = self.pending
            self.pending = None
            if sent:
                self.conn.rec.bytes(self.conn.label, "send", data[:sent])

    def write(self, line):
        self.conn.send(line + b"\n")

    def flow(self, timeout):
        """The next flow line, or None where none arrives within `timeout`."""
        try:
            return self.conn.line(timeout=timeout)
        except wire.Silent:
            return None

    def write_within(self, line, seconds):
        """Write as much of the line as the service reads within `seconds`; answers
        True once the whole line is written. The rest stays pending for the next
        call, and a part still pending at the row's end is recorded by `flush`."""
        if self.pending is None:
            self.pending = [line + b"\n", 0]
        data, sent = self.pending
        sock = self.conn.sock
        deadline = time.monotonic() + seconds
        sock.setblocking(False)
        try:
            while sent < len(data):
                left = deadline - time.monotonic()
                if left <= 0:
                    break
                _, ready, _ = select.select([], [sock], [], left)
                if ready:
                    try:
                        sent += sock.send(memoryview(data)[sent:])
                    except BlockingIOError:
                        pass
                    # **Each send's progress is kept as it lands** (CodeRabbit on
                    # #844): a later send that raises, a closed pipe above all, then
                    # leaves `flush` recording every byte that reached the service.
                    self.pending[1] = sent
        finally:
            sock.setblocking(True)
        if sent < len(data):
            return False
        self.pending = None
        self.conn.rec.bytes(self.conn.label, "send", data)
        return True

    def unread(self):
        """Bytes the service sent that this end has not read."""
        return int.from_bytes(fcntl.ioctl(self.conn.sock.fileno(), termios.FIONREAD,
                                          b"\0\0\0\0"), "little")


def body(raw):
    return feed.split_line(raw)[3]


class Inject(live.Row):
    CLAUSES = {
        "I01": "8.5.1 event byte for byte",
        "I02": "8.5.1 malformed",
        "I03": "8.5.1 malformed past 16,777,216 bytes, 8.7",
        "I04": "8.5.1 end broken",
        "I05": "8.5.2 hold at the mark, go at half; harness contract 5",
        "I06": "8.5.4 a change to mark_gap sends go, back to hold sends hold",
        "I07": "8.5.2 a flow line not taken closes the intake",
        "I08": "8.5.2 the service stops reading past the room",
        "I09": "8.2 stopping, 8.5.5",
        "I10": "8.5.1 gap, 8.5.2 mark_gap",
    }

    def fill_to_hold(self, intake, trace):
        """Write lines of 1 MiB until `hold` arrives, judging the moment against the
        held bytes; answers the lines written."""
        trace.until("run")
        written = []
        for i in range(1, 90):
            written.append(big(i, MIB))
            intake.write(written[-1])
            trace.until("event")
            flow = intake.flow(0.3)
            if flow is None and trace.held() > MARK:
                flow = intake.flow(2.0)
                self.assertIsNotNone(flow, f"no hold with {trace.held()} bytes held")
            if flow is not None:
                self.assertEqual(flow, HOLD)
                self.assertGreater(trace.held(), MARK)
                self.rec.note(f"hold with {trace.held()} bytes held")
                return written
        self.fail("no hold after 89 MiB")

    def test_I01_event_bytes_verbatim(self):
        odd = b'{ "z" : 1,"a":[1, 2 ] ,"s":"\\u00e9" }'
        intake = Intake(self, "ct-i01")
        intake.write(odd)
        intake.conn.close()
        trace = live.Trace(self, "ct-i01")
        events = [feed.event_bytes(g[3]) for g in trace.until("end") if g[2] == "event"]
        self.assertEqual(events, [odd])
        trace.take_all()

    def test_I02_non_json_is_malformed(self):
        bad = [b"not json", b"[1,2]", b'"a string"']
        intake = Intake(self, "ct-i02")
        for line in bad:
            intake.write(line)
        intake.conn.close()
        trace = live.Trace(self, "ct-i02")
        got = [g for g in trace.until("end") if g[2] == "malformed"]
        self.assertEqual([json.loads(body(g[3])) for g in got],
                         [{"bytes": len(b), "sha256": hashlib.sha256(b).hexdigest()}
                          for b in bad])
        trace.take_all()

    def test_I03_line_past_16mib_is_malformed(self):
        over, whole = big(1, 16777217), big(2, 16777216)
        intake = Intake(self, "ct-i03")
        intake.write(over)
        intake.write(whole)
        intake.conn.close()
        trace = live.Trace(self, "ct-i03")
        got = [g for g in trace.until("end", timeout=60) if g[2] in ("event", "malformed")]
        self.assertEqual([g[2] for g in got], ["malformed", "event"])
        self.assertEqual(json.loads(body(got[0][3])),
                         {"bytes": 16777217,
                          "sha256": hashlib.sha256(over).hexdigest()})
        self.assertEqual(feed.event_bytes(got[1][3]), whole)
        trace.take_all()

    def test_I04_failed_read_is_broken(self):
        intake = Intake(self, "ct-i04")
        for i in range(1, 60):
            intake.write(big(i, MIB))
        deadline = time.monotonic() + 5
        while intake.unread() == 0 and time.monotonic() < deadline:
            time.sleep(0.1)
        self.assertGreater(intake.unread(), 0, "no hold waiting unread")
        intake.conn.send(b'{"ct":')
        intake.conn.close()
        trace = live.Trace(self, "ct-i04")
        end = trace.until("end", timeout=60)[-1][3]
        trace.take_all()
        if end.endswith(b'"end":{"reason":"closed"}}'):
            self.rec.note("the service's read did not fail: end closed. The row does not "
                          "stand on this kernel")
            self.skipTest("the kernel did not fail the read; the conditional row does not "
                          "stand")
        self.assertTrue(end.endswith(b'"end":{"reason":"broken"}}'), end[-80:])

    def test_I05_hold_at_mark_go_at_half_on_the_intake(self):
        intake = Intake(self, "ct-i05")
        trace = live.Trace(self, "ct-i05")
        self.fill_to_hold(intake, trace)
        for n in sorted(trace.lines):
            trace.take(n)
            flow = intake.flow(0.3)
            if flow is None and trace.held() <= HALF:
                flow = intake.flow(2.0)
                self.assertIsNotNone(flow, f"no go with {trace.held()} bytes held")
            if flow is not None:
                self.assertEqual(flow, GO)
                self.assertLessEqual(trace.held(), HALF)
                self.rec.note(f"go with {trace.held()} bytes held")
                break
        else:
            self.fail("no go with every line taken")
        intake.conn.close()
        trace.until("end")
        trace.take_all()

    def test_I06_mark_gap_switch_sends_go(self):
        self.restart()
        intake = Intake(self, AGENT1)
        trace = live.Trace(self, AGENT1)
        self.fill_to_hold(intake, trace)
        control = live.Control(self, AGENT1)
        self.assertEqual(control.trace_full(on_full="mark_gap")["on_full"], "mark_gap")
        self.assertEqual(intake.flow(3.0), GO)
        self.assertEqual(body(trace.until("on_full")[-1][3]), b'"mark_gap"')
        self.assertEqual(control.trace_full(on_full="hold")["on_full"], "hold")
        self.assertEqual(intake.flow(3.0), HOLD)
        self.assertEqual(body(trace.until("on_full")[-1][3]), b'"hold"')
        intake.conn.close()
        trace.until("end")
        trace.take_all()

    def test_I07_flow_line_untaken_closes_intake(self):
        self.restart()
        intake = Intake(self, AGENT1)
        trace = live.Trace(self, AGENT1)
        self.fill_to_hold(intake, trace)
        control = live.Control(self, AGENT1)
        began, end = time.monotonic(), None
        for i in range(2000):
            control.trace_full(on_full="mark_gap" if i % 2 == 0 else "hold")
            if i % 50 == 49:
                ends = [g for g in trace.drain(quiet=0.2) if g[2] == "end"]
                if ends:
                    end = ends[-1][3]
                    break
        if end is None:
            end = trace.until("end", timeout=40)[-1][3]
        took = time.monotonic() - began
        self.assertTrue(end.endswith(b'"end":{"reason":"closed"}}'), end[-80:])
        # The changes fill the intake's socket within a few seconds, and the flow line
        # that does not fit is given 10 seconds (8.5.2): the end follows well inside 20.
        self.assertLess(took, 20.0, f"end closed only {took:.1f} s after the first change")
        # The service closed the intake: its unread flow lines are each hold or go, and
        # then the intake reads EOF.
        flows = 0
        while (raw := intake.conn.line(timeout=10)) is not wire.EOF:
            self.assertIn(raw, (HOLD, GO))
            flows += 1
        self.rec.note(f"end closed {int(took * 1000)} ms after the first change; the "
                      f"intake then read {flows} flow lines and EOF")
        control.trace_full(on_full="hold")
        trace.drain(quiet=0.5)
        trace.take_all()

    def test_I08_stops_reading_past_the_room(self):
        intake = Intake(self, "ct-i08")
        trace = live.Trace(self, "ct-i08")
        trace.until("run")
        written, stalled = [], False
        for i in range(1, 120):
            line = big(i, MIB)
            done = intake.write_within(line, 3.0)
            trace.drain(quiet=0.2)
            if not done:
                written.append(line)
                stalled = True
                break
            written.append(line)
        self.assertTrue(stalled, "the service read every line")
        trace.drain(quiet=1.0)
        # The stall comes past the mark, with `hold` sent there and not yet read, and
        # within the buffer and the service's own room.
        self.assertGreater(trace.held(), MARK)
        self.assertLessEqual(trace.held(), CEILING + OWN_ROOM)
        self.rec.note(f"the service stopped reading with {trace.held()} bytes held")
        self.assertEqual(intake.flow(2.0), HOLD)
        trace.take_all()
        self.assertTrue(intake.write_within(None, 10.0), "the write did not resume")
        for i in range(len(written) + 1, len(written) + 3):
            written.append(big(i, MIB))
            self.assertTrue(intake.write_within(written[-1], 10.0))
        intake.conn.close()
        trace.until("end", timeout=60)
        lines = [trace.lines[n] for n in sorted(trace.lines)]
        self.assertNotIn("gap", [feed.split_line(raw)[2] for raw in lines])
        events = [feed.event_bytes(r) for r in lines if feed.split_line(r)[2] == "event"]
        self.assertEqual(events, written)
        trace.take_all()

    def test_I09_intake_while_stopping(self):
        intake = Intake(self, "ct-i09")
        for i in range(1, 4):
            intake.write(b'{"ct":"i09","i":%d}' % i)
        trace = live.Trace(self, "ct-i09")
        trace.until("event")
        stop = subprocess.Popen(["systemctl", "stop", live.UNIT],
                                stdout=subprocess.DEVNULL)
        try:
            end = trace.until("end", timeout=10)[-1][3]
            self.assertTrue(end.endswith(b'"end":{"reason":"stopping"}}'), end[-80:])
            conn = self.dial("root", "intake")
            conn.send(wire.opening(live.VERSION, "intake", "ct-i09b"))
            self.refused(conn, "stopping")
            self.ends(conn)
            trace.take_all()
            began = time.monotonic()
            self.assertEqual(stop.wait(timeout=35), 0)
            self.rec.note(f"the service stopped {int((time.monotonic() - began) * 1000)} "
                          f"ms after every line was taken")
        finally:
            if stop.poll() is None:
                stop.wait(timeout=60)
            live.systemctl("start", live.UNIT)
            self.rec.note(f"the service started: instance {live.ready()}")

    def test_I10_gap_counts_exact(self):
        self.restart()
        control = live.Control(self, AGENT1)
        self.assertEqual(control.trace_full(on_full="mark_gap")["on_full"], "mark_gap")
        intake = Intake(self, AGENT1)
        written = [big(i, MIB + i) for i in range(1, 73)]
        for line in written:
            intake.write(line)
        time.sleep(1)
        trace = live.Trace(self, AGENT1)
        got = trace.drain(quiet=2.0)
        kept = [feed.event_bytes(g[3]) for g in got if g[2] == "event"]
        self.assertNotIn("gap", [g[2] for g in got])
        self.assertLess(len(kept), len(written))
        self.assertEqual(kept, written[:len(kept)])
        dropped = written[len(kept):]
        trace.take_all()
        intake.write(b'{"ct":"after"}')
        after = trace.until("event")
        self.assertEqual([g[2] for g in after], ["gap", "event"])
        self.assertEqual(json.loads(body(after[0][3])),
                         {"lines": len(dropped), "bytes": sum(len(d) for d in dropped)})
        intake.conn.close()
        trace.until("end")
        trace.take_all()
        self.assertEqual(control.trace_full(on_full="hold")["on_full"], "hold")
