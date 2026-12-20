#!/usr/bin/env python3
"""The rows that need an agent loaded and serving: the instance (A12), the feed's lines
(F02 to F11), the exchange (E01 to E05, E07 to E14, E16), the connector's lines (M01 to
M04, M06), the stop and the intake (P01, P02), and the setting and the size during a
run (T03, T06, the second half of T07, T08). Each row's ID, name and assertion are the
clause list's; `CLAUSES` names the sections of `weaver-admin-operator-contract` each row
reads.

**Each row starts from a new instance** (`live.Row.fresh`): cta1 unloaded, then the
service restarted, so its first load writes a feed of its own and the settings are at
their defaults. The agent is stood up by the repository's verbs (`live.Agent`) and
turned through its gate as gate-con (`turns.Turns`), the stub SPU answering.

**What a live session settles is read, not assumed.** F02 notes which event is the
load's first line and asserts only that line 3 is an `event` and that the run's first
event is a `load`; the load notes every answer, so a refusal names what it needed; F10
asserts what section 8.5.1 fixes, that `started` falls within the load, from the
second it was asked to the second it answered, and notes the distance from the ask as
the probe. Each fixture pins the rest.

**A feed item is `("feed", n, body name, raw)`** (`live.Trace.read`), and a line's
`prev` is read off its bytes (`feed.split_line`). **The rows run offline** against
`service_double.py` (`test_rows.py`), so a row that misreads what it receives fails
there before a live session.

**The class cleanup settles cta1** (`live.settle_after`), so the last row, or one that
failed, leaves no agent loaded for the take-down.

Not here, and why: N04 and the rows that need the buffer full (B01 to B14, T09 to T11)
or the service restarted with another size (T13) are CT4's.

Run only through `live.py`, as root on the test machine.
"""

import calendar
import json
import math
import os
import select
import signal
import threading
import time

import feed
import live
import turns
import wire
from live import AGENT1, CEILING, MIN_BUFFER

# A turn whose `model.request` is padded past what a Unix stream socket queues, so a
# reader that takes nothing holds the service's write of that line (E16, E12). On
# AF_UNIX the queue is bounded by the writer's send buffer, a few hundred KiB, and the
# reader's SO_RCVBUF bounds nothing, so the pad alone stalls the write.
STALL_PAD = 4 * 1024 * 1024
# A `model.request` of 1 MiB and more (M06).
LARGE_PAD = 1024 * 1024 + 4096


def body_of(raw):
    """A feed line's body as a value."""
    _, _, name, body = feed.split_line(raw)
    return name, feed.strict(body)


def kinds(items):
    """The kind each `event` line names, and the body's name for any other line."""
    out = []
    for item in items:
        name, value = body_of(item[3])
        out.append(value.get("kind") if name == "event" else name)
    return out


class Loaded(live.Row):
    CLAUSES = {
        "A12": "8.2 the opening's instance, 8.5.1 feed",
        "F02": "8.5.1 the feed's first lines", "F03": "8.5.1 a line's bytes",
        "F04": "8.5.1 numbers", "F05": "8.5.1 the chain", "F06": "8.5.1, 8.5.3 resend",
        "F07": "8.5.1 runs, one feed", "F08": "8.5.1 end closed",
        "F09": "8.5.1 end, 8.5.5 a worker's death", "F10": "8.5.1 run's started",
        "F11": "8.5.1 run, 8.5.4 the settings",
        "E01": "8.5.3 from", "E02": "8.5.3 from", "E03": "8.5.3 from next, idle",
        "E04": "8.5.3 from above next, 8.2 ask_malformed", "E05": "8.5.3 gone",
        "E07": "8.5.3 from sent again", "E08": "8.5.3 taken is the agent's",
        "E09": "8.5.3 taken below the last", "E10": "8.5.3 taken above the sent",
        "E11": "8.5.3 taken on a new connection", "E12": "8.5.3 nothing freed unless taken",
        "E13": "8.5.3 idle", "E14": "8.5.3 replacement", "E16": "8.5.3 written whole",
        "M01": "8.5.3 a connector's line, 8.7", "M02": "8.5.3 from or taken alone",
        "M03": "8.5.3 the number's shape", "M04": "8.5.3 a member twice",
        "M06": "8.5.1 event, 8.5.2 the carry bound",
        "P01": "8.5.5 the service's stop", "P02": "8.5.3 intake, 8.2 busy",
        "T03": "8.5.4 trace_full runs nothing", "T06": "8.5.1 on_full, 8.5.4",
        "T07": "8.5.4 before a feed, 8.5.1 run", "T08": "8.5.4 the buffer's size",
    }

    @classmethod
    def tearDownClass(cls):
        live.settle_after((AGENT1,))

    def up(self, turns_=0, **sizes):
        """A new instance with cta1 loaded, and `turns_` turns through its gate."""
        self.fresh()
        agent = live.Agent(self, AGENT1)
        agent.load()
        gate = turns.Turns(self, AGENT1)
        for _ in range(turns_):
            gate.turn(**sizes)
        return agent, gate

    def caught_up(self, trace, quiet=1.5):
        """Every feed line until `quiet` seconds pass with none: (items, last n)."""
        items = trace.drain(quiet=quiet)
        last = max(trace.lines) if trace.lines else 0
        return items, last

    def until_end(self, trace, timeout=60):
        return trace.until("end", timeout=timeout)

    # -- the instance --------------------------------------------------------------

    def test_A12_instance_one_per_start(self):
        agent, _ = self.up()
        named = {self.opened(p, AGENT1).instance for p in ("control", "log", "trace")}
        trace = live.Trace(self, AGENT1)
        first = trace.until("feed")[0]
        named.add(body_of(first[3])[1]["instance"])
        named.add(trace.instance)
        self.assertEqual(len(named), 1, named)
        old = named.pop()
        agent.unload()
        new = self.restart()
        self.assertNotEqual(new, old)
        again = {self.opened(p, AGENT1).instance for p in ("control", "log", "trace")}
        self.assertEqual(again, {new})

    # -- the feed ------------------------------------------------------------------

    def test_F02_first_lines_feed_run_load(self):
        self.up()
        trace = live.Trace(self, AGENT1)
        items, _ = self.caught_up(trace)
        self.assertGreaterEqual(len(items), 3, items)
        (_, n1, name1, raw1), (_, n2, name2, _), (_, n3, name3, raw3) = items[:3]
        self.assertEqual((n1, name1, n2, name2, n3, name3),
                         (1, "feed", 2, "run", 3, "event"))
        self.assertTrue(raw1.startswith(b'{"n":1,"prev":"' + b"0" * 64 + b'","feed":'))
        body = body_of(raw1)[1]
        self.assertEqual(body, {"agent": AGENT1, "instance": trace.instance})
        events = [k for k in kinds(items[2:]) if k not in ("end",)]
        self.rec.note(f"the load's lines: {events}")
        self.rec.note(f"line 3's event names kind {body_of(raw3)[1].get('kind')!r}")
        self.assertEqual(events[0], "load", "the run's first event is not the load's")

    def test_F03_line_bytes_exact_shape(self):
        agent, _ = self.up(turns_=3)
        agent.unload()
        trace = live.Trace(self, AGENT1)
        items = self.until_end(trace)
        for _, n, name, raw in items:
            self.assertRegex(raw, feed.HEAD, f"line {n}")
            self.assertTrue(raw.endswith(b"}"), f"line {n}")
            self.assertIn(name, feed.BODIES, f"line {n}")
            whole = feed.strict(raw)
            self.assertEqual(list(whole), ["n", "prev", name], f"line {n}")
            if name == "event":
                self.assertIsInstance(whole["event"], dict, f"line {n}")
        self.rec.note(f"{len(items)} lines, bodies {sorted({i[2] for i in items})}")

    def test_F04_numbers_contiguous(self):
        agent, gate = self.up(turns_=1)
        agent.unload()
        control = live.Control(self, AGENT1)
        control.trace_full(on_full="mark_gap")
        control.trace_full(on_full="hold")
        agent.load()
        gate.turn()
        agent.unload()
        trace = live.Trace(self, AGENT1)
        items = trace.until("end")
        items += trace.until("end")
        numbers = [i[1] for i in items]
        self.assertEqual(numbers, list(range(1, len(numbers) + 1)))
        self.assertEqual([i[2] for i in items].count("run"), 2)
        self.assertEqual([i[2] for i in items].count("on_full"), 2)

    def test_F05_chain_on_raw_bytes(self):
        agent, _ = self.up(turns_=2)
        agent.unload()
        trace = live.Trace(self, AGENT1)
        items = self.until_end(trace)
        self.assertGreater(len(items), 2)
        for (_, _, _, before), (_, n, _, raw) in zip(items, items[1:]):
            self.assertEqual(feed.split_line(raw)[1], feed.digest(before), f"line {n}")
        recoded = 0
        for (_, _, _, before), (_, _, _, raw) in zip(items, items[1:]):
            again = json.dumps(json.loads(before), separators=(",", ":")).encode()
            recoded += feed.digest(again) != feed.split_line(raw)[1]
        self.rec.note(f"lines whose re-serialization hashes otherwise: {recoded}")

    def test_F06_resend_bytes_identical(self):
        agent, _ = self.up(turns_=2)
        trace = live.Trace(self, AGENT1)
        first, last = self.caught_up(trace)
        seen = {n: raw for _, n, _, raw in first}
        trace.conn.send(wire.ask("from", n=1))
        again = []
        while len(again) < last:
            item = trace.read(timeout=10)
            self.assertIsNotNone(item)
            if item[0] == "feed":
                again.append(item)
        self.assertEqual([(i[1], i[3]) for i in again], sorted(seen.items()))
        other = live.Trace(self, AGENT1)
        third, _ = self.caught_up(other)
        self.assertEqual([(i[1], i[3]) for i in third[:last]], sorted(seen.items()))

    def test_F07_run_brackets_and_one_feed(self):
        agent, gate = self.up(turns_=3)
        agent.unload()
        agent.load()
        agent.unload()
        trace = live.Trace(self, AGENT1)
        items = trace.until("end")
        items += trace.until("end")
        names = [i[2] for i in items]
        self.assertEqual(names.count("feed"), 1)
        self.assertEqual(names.count("run"), 2)
        self.assertEqual(names.count("end"), 2)
        runs, current = [], None
        for item, kind in zip(items, kinds(items)):
            if item[2] == "run":
                current = []
            elif item[2] == "end":
                runs.append(current)
                current = None
            elif current is not None:
                current.append(kind)
            else:
                self.assertIn(item[2], ("feed", "on_full"), f"line {item[1]} outside a run")
        for at, run in enumerate(runs, start=1):
            self.rec.note(f"run {at}: {run}")
            self.assertEqual(run[0], "load", f"run {at}")
            self.assertEqual(run[-1], "unload", f"run {at}")
        self.assertEqual([i[1] for i in items], list(range(1, len(items) + 1)))

    def test_F08_end_closed_clean_unload(self):
        agent, _ = self.up()
        agent.unload()
        trace = live.Trace(self, AGENT1)
        items = self.until_end(trace)
        self.assertEqual(body_of(items[-1][3]), ("end", {"reason": "closed"}))
        self.assertEqual(kinds(items[-2:-1]), ["unload"])

    def test_F09_end_closed_on_worker_kill(self):
        agent, gate = self.up(turns_=2)
        trace = live.Trace(self, AGENT1)
        before, last = self.caught_up(trace)
        pid = agent.worker()
        os.kill(pid, signal.SIGKILL)
        self.rec.note("root sent SIGKILL to the run's worker")
        after = self.until_end(trace)
        self.assertEqual(body_of(after[-1][3]), ("end", {"reason": "closed"}))
        run = before + after
        self.assertNotIn("unload", kinds(run))
        again = live.Trace(self, AGENT1)
        replay = again.until("end")
        self.assertEqual([(i[1], i[3]) for i in replay[:len(run)]],
                         [(i[1], i[3]) for i in run])
        self.rec.note(f"{last} lines before the kill, {len(after)} after it")

    def test_F10_run_started_wall_time(self):
        self.fresh()
        agent = live.Agent(self, AGENT1)
        agent.lay_loop()
        began = time.time()
        agent.load()
        answered = time.time()
        trace = live.Trace(self, AGENT1)
        run = trace.until("run")[-1]
        started = body_of(run[3])[1]["started"]
        self.assertRegex(started, feed.STARTED)
        at = calendar.timegm(time.strptime(started, "%Y-%m-%dT%H:%M:%SZ"))
        # Section 8.5.1: the run's wall time to the second, written within the load.
        # It is truncated to its second, so the ask is compared by its own second and
        # the answer by the second after it began.
        self.rec.note(f"started {at - began:.3f} s after the load was asked, and the "
                      f"load answered {answered - began:.3f} s after it, by this clock")
        self.assertGreaterEqual(at, math.floor(began), "started before the load was asked")
        self.assertLessEqual(at, math.ceil(answered), "started after the load answered")

    def test_F11_run_names_settings_in_force(self):
        self.up()
        trace = live.Trace(self, AGENT1)
        run = trace.until("run")[-1]
        body = body_of(run[3])[1]
        self.assertEqual((body["on_full"], body["buffer"]), ("hold", CEILING))

    # -- the exchange --------------------------------------------------------------

    def test_E01_from_1_replays_then_live(self):
        _, gate = self.up(turns_=2)
        trace = live.Trace(self, AGENT1)
        items, last = self.caught_up(trace)
        self.assertEqual([i[1] for i in items], list(range(1, last + 1)))
        gate.turn()
        live_ = trace.drain(quiet=1.5)
        self.assertTrue(live_)
        self.assertEqual([i[1] for i in live_], list(range(last + 1, last + 1 + len(live_))))

    def test_E02_from_k_starts_at_k(self):
        self.up(turns_=2)
        trace = live.Trace(self, AGENT1)
        _, last = self.caught_up(trace)
        for k in (1, 2, last // 2, last):
            other = live.Trace(self, AGENT1, start=k)
            item = other.read(timeout=10)
            self.assertEqual(item[:2], ("feed", k))

    def test_E03_from_next_waits(self):
        _, gate = self.up(turns_=1)
        trace = live.Trace(self, AGENT1)
        _, last = self.caught_up(trace)
        waiting = live.Trace(self, AGENT1, start=last + 1)
        began = time.monotonic()
        self.assertTrue(waiting.conn.quiet(4.0), "a line arrived before 4 s")
        self.assertEqual(waiting.read(timeout=3), ("idle", last + 1))
        self.rec.note(f"idle after {time.monotonic() - began:.1f} s")
        gate.turn()
        item = waiting.read(timeout=10)
        self.assertEqual(item[:2], ("feed", last + 1))

    def test_E04_from_above_next_malformed(self):
        self.up(turns_=1)
        trace = live.Trace(self, AGENT1)
        _, last = self.caught_up(trace)
        conn = self.opened("trace", AGENT1)
        conn.send(wire.ask("from", n=last + 2))
        self.refused(conn, "ask_malformed")
        self.ends(conn)
        again = live.Trace(self, AGENT1)
        self.assertEqual(again.read(timeout=10)[:2], ("feed", 1))

    def test_E05_from_below_oldest_gone(self):
        self.up(turns_=2)
        trace = live.Trace(self, AGENT1)
        items, last = self.caught_up(trace)
        t = last // 2
        trace.take(t)
        time.sleep(0.5)
        other = live.Trace(self, AGENT1)
        self.assertEqual(other.read(timeout=10), ("gone", t + 1))
        item = other.read(timeout=10)
        self.assertEqual(item[:2], ("feed", t + 1))
        self.assertEqual(feed.split_line(item[3])[1], feed.digest(trace.lines[t]))

    def test_E07_from_resent_midstream(self):
        _, gate = self.up(turns_=1)
        trace = live.Trace(self, AGENT1)
        _, last = self.caught_up(trace)
        seen = dict(trace.lines)
        gate.turn()
        k = 2
        trace.conn.send(wire.ask("from", n=k))
        got = trace.drain(quiet=1.5)
        at = [i[1] for i in got].index(k)
        ahead = [i[1] for i in got[:at]]
        self.rec.note(f"{len(ahead)} lines arrived whole before the rewind's line {k}")
        self.assertEqual(ahead, list(range(last + 1, last + 1 + len(ahead))))
        resent = got[at:]
        self.assertEqual([i[1] for i in resent], list(range(k, k + len(resent))))
        for _, n, _, raw in resent:
            if n in seen:
                self.assertEqual(raw, seen[n], f"line {n}")
        # Forward: a `from` above the last line sent and at most next.
        _, last = self.caught_up(trace)
        trace.conn.send(wire.ask("from", n=last + 1))
        gate.turn()
        self.assertEqual(trace.drain(quiet=1.5)[0][:2], ("feed", last + 1))

    def test_E08_taken_frees_for_agent(self):
        self.up(turns_=1)
        trace = live.Trace(self, AGENT1)
        _, last = self.caught_up(trace)
        t = last - 1
        trace.take(t)
        trace.conn.close()
        other = live.Trace(self, AGENT1)
        self.assertEqual(other.read(timeout=10), ("gone", t + 1))

    def test_E09_taken_below_last_ignored(self):
        self.up(turns_=3)
        trace = live.Trace(self, AGENT1)
        _, last = self.caught_up(trace)
        self.assertGreaterEqual(last, 10)
        trace.take(10)
        trace.take(5)
        item = trace.read(timeout=7)
        self.assertEqual(item[0], "idle", "the connection did not stand quietly")
        other = live.Trace(self, AGENT1)
        self.assertEqual(other.read(timeout=10), ("gone", 11))

    def test_E10_taken_above_sent_malformed(self):
        self.up(turns_=1)
        trace = live.Trace(self, AGENT1)
        _, last = self.caught_up(trace)
        trace.conn.send(wire.ask("taken", n=last + 1))
        self.refused(trace.conn, "ask_malformed")
        self.ends(trace.conn)
        again = live.Trace(self, AGENT1)
        self.assertEqual(again.read(timeout=10)[:2], ("feed", 1))

    def test_E11_taken_before_resend_on_new_connection(self):
        self.up(turns_=1)
        first = live.Trace(self, AGENT1)
        _, last = self.caught_up(first)
        second = self.opened("trace", AGENT1)
        second.send(wire.ask("taken", n=last))
        self.refused(second, "ask_malformed")
        self.ends(second)
        third = live.Trace(self, AGENT1)
        self.assertEqual(third.read(timeout=10)[:2], ("feed", 1))

    def test_E12_not_freed_by_send_close_replace(self):
        _, gate = self.up(turns_=1)
        trace = live.Trace(self, AGENT1)
        self.caught_up(trace)
        trace.conn.close()
        after_close = live.Trace(self, AGENT1)
        self.assertEqual(after_close.read(timeout=10)[:2], ("feed", 1))
        self.caught_up(after_close)
        replacing = live.Trace(self, AGENT1)
        self.assertEqual(replacing.read(timeout=10)[:2], ("feed", 1))
        self.caught_up(replacing)
        stalled = self.stalled_reader()
        gate.turn(request=STALL_PAD)
        self.assertTrue(self.closed_within(stalled, 30), "the stalled reader stood")
        after_stall = live.Trace(self, AGENT1)
        self.assertEqual(after_stall.read(timeout=10)[:2], ("feed", 1))

    def stalled_reader(self):
        """A trace connection that sends `from` 1 and reads nothing more: what holds
        the service's write is the line past what the socket queues (`STALL_PAD`)."""
        conn = self.dial(purpose="stalled")
        conn.send(wire.opening(live.VERSION, "trace", AGENT1))
        kind, _, instance = wire.answer(conn.line(timeout=11))
        self.assertEqual(kind, "open")
        conn.send(wire.ask("from", n=1))
        return conn

    def closed_within(self, conn, seconds):
        """Wait for the service's close of a connection the row does not read, by its
        hang-up, which the kernel reports whatever stands unread: answers the seconds
        it took, or None."""
        poll = select.poll()
        poll.register(conn.sock.fileno(), select.POLLHUP | select.POLLRDHUP)
        began = time.monotonic()
        events = poll.poll(seconds * 1000)
        return (time.monotonic() - began) if events else None

    def test_E13_idle_after_5s_quiet(self):
        _, gate = self.up(turns_=1)
        trace = live.Trace(self, AGENT1)
        self.caught_up(trace, quiet=0.5)
        # The quiet is measured from the last line received, the service's last send
        # as near as this side reads it: a turn's lines come at the start of its 2 s.
        last_at = time.monotonic()
        # Lines flowing: a turn each 2 s, and no idle among them.
        for _ in range(4):
            gate.turn()
            began = time.monotonic()
            while time.monotonic() - began < 2.0:
                try:
                    item = trace.read(timeout=max(0.05, 2.0 - (time.monotonic() - began)))
                except wire.Silent:
                    break
                self.assertNotEqual(item[0], "idle", "idle while lines flowed")
                last_at = time.monotonic()
        seen = []
        while len(seen) < 2:
            item = trace.read(timeout=8)
            self.assertIsNotNone(item, "EOF where idle was due")
            now = time.monotonic()
            if item[0] == "feed":
                self.assertEqual(seen, [], f"line {item[1]} between the two idles")
                last_at = now
                continue
            self.assertEqual(item, ("idle", max(trace.lines) + 1))
            seen.append(now - last_at)
        self.rec.note(f"idle at {seen[0]:.2f} s and {seen[1]:.2f} s after the last line")
        self.assertLessEqual(abs(seen[0] - 5.0), 0.5)
        self.assertLessEqual(abs(seen[1] - seen[0] - 5.0), 0.5)

    def test_E14_replacement_closes_older(self):
        self.up(turns_=1)
        older = live.Trace(self, AGENT1)
        self.caught_up(older)
        newer = live.Trace(self, AGENT1)
        self.assertEqual(newer.read(timeout=10)[:2], ("feed", 1))
        self.ends(older.conn)

    def test_E16_stalled_write_closed_10s(self):
        _, gate = self.up(turns_=1)
        keeper = live.Trace(self, AGENT1)
        self.caught_up(keeper)
        keeper.conn.close()
        stalled = self.stalled_reader()
        asked = time.monotonic()
        gate.turn(request=STALL_PAD)
        # Turns go on while the buffer holds less than its mark.
        gate.turn()
        took = self.closed_within(stalled, 40)
        self.assertIsNotNone(took, "the service did not close the stalled reader")
        closed_after = time.monotonic() - asked
        self.rec.note(f"the stalled reader was closed {closed_after:.1f} s after the "
                      f"padded turn was asked")
        self.assertGreaterEqual(closed_after, 9.0)
        self.assertLessEqual(closed_after, 20.0)
        again = live.Trace(self, AGENT1)
        items, _ = self.caught_up(again)
        self.assertEqual([i[1] for i in items], list(range(1, len(items) + 1)))
        self.assertTrue(any(len(i[3]) > STALL_PAD for i in items), "the padded line is lost")

    # -- the connector's lines -----------------------------------------------------

    def test_M01_connector_line_over_4096(self):
        self.up()
        for size, served in ((4097, False), (4096, True)):
            conn = self.opened("trace", AGENT1)
            ask = b'{"from":{"n":1}}'
            line = ask[:-1] + b" " * (size - len(ask) - 1) + b"}\n"
            self.assertEqual(len(line), size)
            conn.send(line)
            if served:
                raw = conn.line(timeout=10)
                self.assertTrue(raw.startswith(b'{"n":1,'), raw[:200])
            else:
                self.refused(conn, "ask_malformed")
                self.ends(conn)

    def test_M02_not_from_or_taken(self):
        self.up()
        for line in (b'{"trace_full":{}}', b'{"grants":{}}', b'{"idle":{"next":1}}', b'"x"',
                     b"[]", b"{}"):
            conn = self.opened("trace", AGENT1)
            conn.send(line + b"\n")
            self.refused(conn, "ask_malformed")
            self.ends(conn)

    def test_M03_bad_number_shapes(self):
        self.up()
        for line in (b'{"from":{"n":"1"}}', b'{"from":{"n":1.5}}', b'{"from":{"n":-1}}',
                     b'{"from":{"n":null}}', b'{"from":{"n":true}}', b'{"from":{}}',
                     b'{"from":{"n":1},"taken":{"n":1}}'):
            conn = self.opened("trace", AGENT1)
            conn.send(line + b"\n")
            self.refused(conn, "ask_malformed")
            self.ends(conn)

    def test_M04_duplicate_member(self):
        self.up()
        conn = self.opened("trace", AGENT1)
        conn.send(b'{"from":{"n":1,"n":5}}\n')
        self.refused(conn, "ask_malformed")
        self.ends(conn)
        trace = live.Trace(self, AGENT1)
        self.caught_up(trace)
        trace.conn.send(b'{"taken":{"n":1},"taken":{"n":2}}\n')
        self.refused(trace.conn, "ask_malformed")
        self.ends(trace.conn)

    def test_M06_large_event_carried_whole(self):
        _, gate = self.up()
        gate.turn(request=LARGE_PAD)
        trace = live.Trace(self, AGENT1)
        items, _ = self.caught_up(trace, quiet=3.0)
        large = [i for i in items if len(i[3]) > LARGE_PAD]
        self.assertTrue(large, "no line carries the padded request")
        for _, n, name, raw in large:
            self.assertEqual(name, "event", f"line {n}")
            self.assertEqual(body_of(raw)[1].get("kind"), "model.request", f"line {n}")
        self.rec.note(f"the padded request: {len(large[0][3])} bytes as line {large[0][1]}")

    # -- the stop and the intake ---------------------------------------------------

    def test_P01_trace_eof_at_service_stop(self):
        self.up(turns_=1)
        trace = live.Trace(self, AGENT1)
        self.caught_up(trace)
        # A catcher that takes every line within 30 seconds receives the run's `end`
        # `stopping` (section 8.5.5): this one takes each line as it reads it.
        trace.take_all()
        stopping = threading.Thread(target=live.systemctl, args=("stop", live.UNIT))
        stopping.start()
        try:
            tail = []
            while (item := trace.read(timeout=40)) is not None:
                tail.append(item)
                if item[0] == "feed":
                    trace.take(item[1])
            stopping.join(timeout=60)
            self.rec.note(f"before the EOF: {[t[0] if t[0] != 'feed' else t[2] for t in tail]}")
            for item in tail:
                if item[0] == "feed":
                    self.assertEqual(body_of(item[3]), ("end", {"reason": "stopping"}))
                else:
                    self.assertEqual(item[0], "idle", item)
            self.assertIn(("end", {"reason": "stopping"}),
                          [body_of(t[3]) for t in tail if t[0] == "feed"],
                          "the catcher took every line and received no end stopping")
        finally:
            live.systemctl("start", live.UNIT)
            live.ready()

    def test_P02_intake_busy_root(self):
        self.up()
        conn, (kind, word, body) = self.opening("intake", AGENT1, who="root")
        self.assertEqual((kind, word), ("refused", "busy"), body)
        self.assertNotIn("run", body)
        self.ends(conn)

    # -- the setting and the size during a run -------------------------------------

    def test_T03_trace_full_no_run_no_grant(self):
        agent, _ = self.up()
        log = agent.territory_file("admin.log")
        before = os.stat(log).st_size
        control = live.Control(self, AGENT1)
        began = time.monotonic()
        control.conn.send(wire.ask("trace_full"))
        raw = control.conn.line(timeout=10)
        took = time.monotonic() - began
        self.assertTrue(raw.startswith(b'{"trace_full":'), raw[:300])
        self.assertTrue(control.conn.quiet(1.0), "a line followed trace_full's answer")
        self.assertEqual(os.stat(log).st_size, before, "admin.log grew")
        self.rec.note(f"trace_full answered in {int(took * 1000)} ms while cta1 served")
        self.assertLess(took, 1.0)
        # During a load: after the load's `started` and before its `ran`, another
        # connection's trace_full is answered.
        agent.unload()
        loading = live.Control(self, AGENT1)
        loading.send_verb("load")
        self.assertEqual(loading.first()[0], "started")
        self.assertEqual(sorted(control.trace_full()), ["buffer", "ceiling", "on_full"])
        self.assertTrue(loading.conn.quiet(0.05),
                        "the load's ran came before trace_full was answered")
        kind, body = loading.last()
        self.assertEqual(live.outcome(kind, body)[0], 0, body)

    def test_T06_on_full_change_one_line(self):
        self.up()
        control = live.Control(self, AGENT1)
        trace = live.Trace(self, AGENT1)
        self.caught_up(trace)
        for setting, lines in (("mark_gap", 1), ("mark_gap", 0), ("hold", 1)):
            self.assertEqual(control.trace_full(on_full=setting)["on_full"], setting)
            got = trace.drain(quiet=1.5)
            self.assertEqual(len(got), lines, got)
            for item in got:
                self.assertEqual(body_of(item[3]), ("on_full", setting))

    def test_T07_on_full_before_feed_no_line(self):
        self.fresh()
        control = live.Control(self, AGENT1)
        self.assertEqual(control.trace_full(on_full="mark_gap")["on_full"], "mark_gap")
        trace = live.Trace(self, AGENT1)
        self.assertEqual(trace.read(timeout=7), ("idle", 1))
        self.assertEqual(control.trace_full(on_full="hold")["on_full"], "hold")
        self.assertEqual(trace.read(timeout=7), ("idle", 1))
        # The second half: set again with no feed, then the first run names it.
        self.assertEqual(control.trace_full(on_full="mark_gap")["on_full"], "mark_gap")
        live.Agent(self, AGENT1).load()
        got = trace.until("run")
        self.assertEqual([i[2] for i in got], ["feed", "run"])
        self.assertEqual(body_of(got[1][3])[1]["on_full"], "mark_gap")

    def test_T08_buffer_change_next_run(self):
        agent, _ = self.up()
        control = live.Control(self, AGENT1)
        trace = live.Trace(self, AGENT1)
        items, _ = self.caught_up(trace)
        self.assertEqual(body_of(items[1][3])[1]["buffer"], CEILING)
        self.assertEqual(control.trace_full(buffer=MIN_BUFFER)["buffer"], MIN_BUFFER)
        self.assertEqual(trace.drain(quiet=1.5), [])
        agent.unload()
        agent.load()
        run = trace.until("run")[-1]
        self.assertEqual(body_of(run[3])[1]["buffer"], MIN_BUFFER)
