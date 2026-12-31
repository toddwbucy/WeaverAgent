#!/usr/bin/env python3
"""The rows that need an agent's buffer full: the buffer (B01 to B14, B11 to B13
conditional, B14 optional) and the setting at a full room (T09 to T11). Each row's ID,
name and assertion are the clause list's, read against `weaver-admin-operator-contract`
section 8.5.2 as it stands; `CLAUSES` names the sections each row reads.

**Each row makes its own fill from a new instance** (`standing`): the agents
unloaded, the service restarted, the buffer's size and setting set by `trace_full`
before the load, so the run fixes them (section 8.5.4), then cta1 loaded, a catcher
that reads and never takes (`pump.Tail`) and a pump (`pump.Pump`). A row that starts
"from B02's state" makes B02's fill itself, so no row's result rests on another's.

**The service's `hold` is judged, not its latency**: the pump begins a turn only once
its predecessor's `turn.closed` was received, and gives `hold` a second to reach the
worker once the mark is passed (`pump.HOLD_SETTLE`).

**B01 runs through every row that fills**: each asserts at its end that the held
bytes the catcher counted never passed the largest size of its runs and 64 KiB.

**The current text settles what the clause list's ambiguities left open**: the marks
count the service's own lines (ambiguity 8); a run whose `load` was dropped opens with
the `gap` that counts it (9); a `gap` pending at a run's end comes before its `end`
(10); an intake the service closes ends `closed` (11); `mark_gap` to `hold` past the
mark sends `hold` at once (13). **B12 follows the ruling of 2026-12-18** (section
8.5.5): the service drops nothing, so an unload under `hold` past its deadline is
refused, the run's intake stands until lines are taken, and the next load is refused
until then.

**The conditional rows probe their condition**: B11 needs one turn whose lines pass
the 8 MiB room. The stub's budget bounds a turn's pad at under 8 MiB, so B11 lands a
fill just under the mark and sends the stub's largest turn, and where that turn
completes, the condition does not hold: B11, B12 and B13 skip, naming the bytes the
turn wrote.

Run only through `live.py`, as root on the test machine.
"""

import time
from types import SimpleNamespace

import live
import pump
import turns
from live import AGENT1, AGENT2, CEILING, MIN_BUFFER

ROOM = pump.ROOM
# How long a row waits to see that no turn begins, and for one that should.
NO_TURN = 15
# B10's small turns after the brim: each writes about 600 bytes of small lines.
BRIM_TURNS = 40
BRIM = 1024
BEGINS = 10
# How many on_full changes a row makes before the room must have filled.
TOGGLES = 20000
# A line small enough to take in landing T10's toggles (taking a pad line frees MiBs).
SMALL = 65536
# T09's `taken` frees at least this much: past one `on_full` line and the reserve for
# the run's `gap` and `end`, each under 200 bytes at its longest.
FREE = 4096
# How long T09 asks again for the change once lines are taken: nothing orders a
# `taken` on the trace connection before an ask on a control connection.
FREED_WITHIN = 10


def other(setting):
    return "mark_gap" if setting == "hold" else "hold"


def is_feed(label):
    return lambda pair: pair[0][0] == "feed" and pair[1] == label


def find_reset(value):
    """The `reset` member anywhere inside an event's value, or None."""
    if isinstance(value, dict):
        if "reset" in value:
            return value["reset"]
        for member in value.values():
            if (found := find_reset(member)) is not None:
                return found
    elif isinstance(value, list):
        for member in value:
            if (found := find_reset(member)) is not None:
                return found
    return None


class Buffer(live.Row):
    CLAUSES = {
        "B01": "8.5.2 the room above the size", "B02": "8.5.2 hold",
        "B03": "8.5.2 go at half", "B04": "8.5.2 nothing lost under hold",
        "B05": "8.5.2 mark_gap, 8.5.1 gap", "B06": "8.5.2 held from its start",
        "B07": "8.5.2 a smaller size under hold, held from its start",
        "B08": "8.5.2 a smaller size under mark_gap, 8.5.1 gap",
        "B09": "8.5.4 hold to mark_gap", "B10": "8.5.2 run and end always fit",
        "B11": "8.5.2 the reading stopped", "B12": "8.5.5 an unload under hold",
        "B13": "8.5.5 mark_gap before an unload", "B14": "8.5.2 each agent's buffer",
        "T09": "8.5.4 on_full and a full room, 8.2 buffer_full",
        "T10": "8.5.2 an intake with no room, 8.2 buffer_full",
        "T11": "8.5.4 a size alone at a full room",
    }

    @classmethod
    def tearDownClass(cls):
        live.settle_after((AGENT1, AGENT2))

    # -- the standing ------------------------------------------------------------------

    def standing(self, size=MIN_BUFFER, on_full="hold", agent=AGENT1, fresh=True):
        """A new instance, unless `fresh` is False, with `agent` loaded at `size` under
        `on_full`, its catcher reading from line 1 and taking nothing, and its pump."""
        if fresh:
            self.fresh((AGENT1, AGENT2))
        control = live.Control(self, agent)
        got = control.trace_full(buffer=size, on_full=on_full)
        self.assertEqual((got["buffer"], got["on_full"]), (size, on_full), got)
        stood = live.Agent(self, agent)
        stood.load()
        gate = turns.Turns(self, agent)
        tail = pump.Tail(self, live.Trace(self, agent))
        return SimpleNamespace(agent=stood, control=control, gate=gate, tail=tail,
                               pump=pump.Pump(self, gate, tail), size=size)

    def held_within(self, s, size=None):
        """B01: the held bytes never passed the size and the service's 64 KiB."""
        bound = (size or s.size) + ROOM
        self.rec.note(f"the most held at once: {s.tail.peak} bytes, bound {bound}")
        self.assertLessEqual(s.tail.peak, bound)

    def labels(self, s, at=0):
        return [(item, label) for item, label in s.tail.since(at) if item[0] == "feed"]

    def no_gap(self, s):
        self.assertNotIn("gap", [label for _, label in self.labels(s)])

    def held_b02(self, final=None, **standing):
        """B02's state: past the hold mark, `hold` sent, and a turn waiting in the gate
        where `pending` is asked."""
        s = self.standing(**standing)
        s.crossed = s.pump.fill(s.size, final=final)
        self.assertIsNotNone(s.crossed, "the fill never passed the mark")
        return s

    def wait_idle(self, s, at):
        got = s.tail.wait("idle", at, timeout=NO_TURN)
        self.assertIsNotNone(got, "the feed did not go quiet with idle")
        return got

    def take_to(self, s, level, side):
        """`taken` to the position just above `level` ("above") or at or below it ("at")."""
        above, at = pump.take_positions(s.tail.held_lines(), level)
        n = above if side == "above" else at
        self.assertIsNotNone(n, f"no line to take to {side} {level}")
        s.tail.take(n)
        self.rec.note(f"taken {n}: held {s.tail.held}, {side} {level}")
        return n

    # -- the rows ----------------------------------------------------------------------

    def test_B01_held_bound(self):
        s = self.held_b02()
        pending = pump.Pending(s.gate, pad=pump.PAD)
        self.assertEqual(s.control.trace_full(on_full="mark_gap")["on_full"], "mark_gap")
        self.assertTrue(pending.done(60), "the waiting turn did not run under mark_gap")
        s.pump.overflow(beyond=s.size)
        s.agent.unload()
        self.assertIsNotNone(s.tail.wait("end", timeout=60), "no end after the unload")
        self.held_within(s)

    def test_B02_hold_stops_new_turns(self):
        s = self.held_b02()
        at = s.tail.mark()
        pending = pump.Pending(s.gate, pad=pump.PAD)
        _, idle = self.wait_idle(s, at)
        self.assertEqual(idle[1], s.tail.last_n() + 1)
        self.assertFalse(pending.done(NO_TURN - 5), "a turn ran while the agent held")
        feed = self.labels(s)
        started = [item[1] for item, label in feed if label == "turn.started"]
        closed = [item[1] for item, label in feed if label == "turn.closed"]
        self.assertEqual([n for n in started if n > s.crossed], [],
                         "a turn began once the held bytes passed the mark")
        self.assertTrue([n for n in closed if n >= s.crossed],
                        "the turn running at the mark did not complete")
        self.no_gap(s)
        self.held_within(s)

    def test_B03_go_at_half(self):
        s = self.held_b02()
        pending = pump.Pending(s.gate, pad=0)
        self.wait_idle(s, s.tail.mark())
        self.take_to(s, pump.go_mark(s.size), "above")
        at = s.tail.mark()
        self.assertIsNone(s.tail.wait("turn.started", at, timeout=NO_TURN),
                          "a turn began with the held bytes above half")
        self.take_to(s, pump.go_mark(s.size), "at")
        self.assertIsNotNone(s.tail.wait("turn.started", at, timeout=BEGINS),
                             "no turn began with the held bytes at half")
        self.assertTrue(pending.done(60) and pending.answer is not None, pending.error)
        self.held_within(s)

    def test_B04_hold_loses_nothing(self):
        s = self.held_b02()
        pending = pump.Pending(s.gate, pad=pump.PAD)
        self.wait_idle(s, s.tail.mark())
        self.take_to(s, pump.go_mark(s.size), "at")
        self.assertTrue(pending.done(60) and pending.answer is not None, pending.error)
        s.agent.unload()
        self.assertIsNotNone(s.tail.wait("end", timeout=60))
        feed = self.labels(s)
        turned = [label for _, label in feed if label in ("turn.started", "turn.closed")]
        asked = [pump.request_of(item) for item, label in feed if label == "turn.started"]
        self.assertEqual(turned, ["turn.started", "turn.closed"] * len(asked), turned)
        # The driver's turns, each whole, then at most the graceful leave's own
        # wind-down turn (`weaver-coordinator-Spec` section 6), which no dialer asked.
        wound = [request.startswith(pump.WIND_DOWN) for request in asked]
        self.assertIn(wound, ([False] * s.gate.count, [False] * s.gate.count + [True]),
                      asked)
        numbers = [item[1] for item, _ in feed]
        self.assertEqual(numbers, list(range(1, len(numbers) + 1)))
        self.no_gap(s)
        self.held_within(s)

    def test_B05_mark_gap_drops_counts(self):
        s = self.standing(on_full="mark_gap")
        base = [s.pump.turn(pump.PAD) for _ in range(2)]
        full = s.pump.overflow(beyond=s.size + 2 * pump.EIGHT_MIB)
        self.rec.note(f"latency before the full {base}, at the full {full[-3:]}")
        self.assertLessEqual(max(full[-3:]), 2 * max(base) + 1.0,
                             "a turn waited under mark_gap")
        at = s.tail.mark()
        s.tail.take_all()
        s.pump.turn(0)
        self.assertIsNotNone(s.tail.wait("turn.closed", at, timeout=30),
                             "a turn's lines were not kept once room returned")
        feed = self.labels(s)
        gaps = [at for at, (_, label) in enumerate(feed) if label == "gap"]
        self.assertTrue(gaps, "lines dropped under mark_gap and no gap counted them")
        for at in gaps:
            item = feed[at][0]
            body = pump.body_of(item)
            self.assertGreaterEqual(body["lines"], 1, body)
            self.assertGreaterEqual(body["bytes"], 2 * body["lines"], body)
            self.assertEqual(item[1], feed[at - 1][0][1] + 1)
            following = feed[at + 1][1] if at + 1 < len(feed) else None
            self.assertNotIn(following, ("gap", None),
                             "a gap followed by another, or by nothing kept")
        self.held_within(s)

    def test_B06_run_held_from_start_past_mark(self):
        s = self.held_b02()
        s.agent.unload()
        got = s.tail.wait("end", timeout=60)
        self.assertIsNotNone(got, "run 1's drain did not fit")
        s.agent.load()
        run = s.tail.wait("run", got[0], timeout=30)
        self.assertIsNotNone(run, "run 2 has no run line")
        self.assertIsNotNone(s.tail.wait("load", run[0], timeout=30),
                             "run 2 has no load event")
        pending = pump.Pending(s.gate, pad=0)
        at = s.tail.mark()
        self.assertIsNone(s.tail.wait("turn.started", at, timeout=BEGINS),
                          "run 2 began a turn though it opened past the mark")
        self.take_to(s, pump.go_mark(s.size), "above")
        self.assertIsNone(s.tail.wait("turn.started", at, timeout=BEGINS))
        self.take_to(s, pump.go_mark(s.size), "at")
        self.assertIsNotNone(s.tail.wait("turn.started", at, timeout=BEGINS))
        self.assertTrue(pending.done(60), pending.error)
        self.held_within(s)

    def to_40_mib(self, s):
        while s.tail.held < 40 * pump.MIB:
            s.pump.closed_turn(pump.PAD)
        s.agent.unload()
        self.assertIsNotNone(s.tail.wait("end", timeout=60))
        self.assertEqual(s.control.trace_full(buffer=MIN_BUFFER)["buffer"], MIN_BUFFER)

    def run_two(self, s, at):
        """Run 2's lines from its `run`, until its `end` where `ended`."""
        got = s.tail.wait("run", at, timeout=30)
        self.assertIsNotNone(got, "run 2 has no run line")
        self.assertEqual(pump.body_of(got[1])["buffer"], MIN_BUFFER)
        return got[0]

    def test_B07_smaller_size_hold_load_stands(self):
        # The row as the planning seat changed it on 2026-12-18: the load's act records
        # pass the kernel's socket buffer though the service reads none, so the load
        # succeeds, and the refusal is I05's and I08's.
        s = self.standing(size=CEILING)
        self.to_40_mib(s)
        at = s.tail.mark()
        began = time.monotonic()
        code, answer = s.agent.run("load")
        took = time.monotonic() - began
        self.rec.note(f"the load answered in {int(took * 1000)} ms, "
                      f"{s.tail.held} bytes held")
        self.assertEqual(code, 0, answer)
        self.assertLess(took, 60)
        start = self.run_two(s, at)
        pending = pump.Pending(s.gate, pad=0)
        self.assertIsNone(s.tail.wait("turn.started", start, timeout=BEGINS),
                          "run 2 began a turn with the lines held past its size")
        self.take_to(s, pump.go_mark(MIN_BUFFER), "above")
        self.assertIsNone(s.tail.wait("turn.started", start, timeout=BEGINS),
                          "run 2 began a turn with more than 16 MiB held")
        self.take_to(s, pump.go_mark(MIN_BUFFER), "at")
        self.assertIsNotNone(s.tail.wait("turn.started", start, timeout=BEGINS))
        self.assertTrue(pending.done(60) and pending.answer is not None, pending.error)
        self.no_gap(s)
        self.held_within(s, CEILING)

    def test_B08_smaller_size_mark_gap_drops(self):
        s = self.standing(size=CEILING, on_full="mark_gap")
        self.to_40_mib(s)
        at = s.tail.mark()
        s.agent.load()
        start = self.run_two(s, at)
        s.tail.quiet(1.5)
        self.assertEqual([label for item, label in s.tail.since(start + 1)
                          if item[0] == "feed"], [], "run 2 kept a line past its size")
        s.tail.take_all()
        s.pump.turn(0)
        got = s.tail.wait("turn.closed", start, timeout=30)
        self.assertIsNotNone(got, "the turn's lines were not kept once room returned")
        kept = [(item, label) for item, label in s.tail.since(start + 1)
                if item[0] == "feed"]
        self.assertEqual(kept[0][1], "gap", [label for _, label in kept])
        self.assertGreaterEqual(pump.body_of(kept[0][0])["lines"], 1)
        self.held_within(s, CEILING)

    def test_B09_hold_to_mark_gap_releases(self):
        s = self.held_b02()
        pending = pump.Pending(s.gate, pad=0)
        self.wait_idle(s, s.tail.mark())
        at = s.tail.mark()
        self.assertEqual(s.control.trace_full(on_full="mark_gap")["on_full"], "mark_gap")
        self.assertTrue(pending.done(BEGINS) and pending.answer is not None,
                        "the held turn did not resume within seconds")
        s.pump.overflow(beyond=s.size)
        s.tail.quiet(1.5)
        feed = self.labels(s, at)
        self.assertEqual([pump.body_of(item) for item, label in feed
                          if label == "on_full"], ["mark_gap"])
        self.assertIn("gap", [label for _, label in feed], "later drops had no gap")
        self.held_within(s)

    def test_B10_run_and_end_always_fit(self):
        """**The room is filled to its brim first**: a fill toward the size, a turn
        padded to what the stub's budget left of it, then small turns, which find no
        room and are dropped. A 4 MiB overflow alone leaves up to 4 MiB free, where an
        `end` fits with no reserve."""
        s = self.standing(on_full="mark_gap")
        s.pump.fill(s.size, final=s.size)
        left = s.size - s.tail.held - s.pump.overhead
        if left > 0:
            s.pump.closed_turn(min(left, pump.MAX_PAD))
        at = s.tail.mark()
        for _ in range(BRIM_TURNS):
            s.pump.turn(0)
        s.tail.quiet(1.5)
        self.rec.note(f"held {s.tail.held} of {s.size} with the small turns sent")
        self.assertGreater(s.tail.held, s.size - BRIM,
                           "the small turns all found room: the brim was not reached")
        s.agent.unload()
        end = s.tail.wait("end", at, timeout=60)
        self.assertIsNotNone(end, "no end after the unload")
        self.assertEqual(pump.body_of(end[1]), {"reason": "closed"})
        # The gap precedes the next line kept, which may be a small one (`unload`).
        before = [label for _, label in s.tail.since(at)][:end[0] - at]
        self.assertIn("gap", before, "the dropped turns were not counted before the end")
        self.held_within(s)

    # -- the conditional rows ----------------------------------------------------------

    def stopped_mid_turn(self):
        """B11's state: a turn whose lines passed the 8 MiB room, with the feed stopped
        part way through it. Skips the row where the stub's largest turn completed."""
        s = self.standing()
        pad = s.pump.fill(s.size, final=s.size + pump.EIGHT_MIB, land=True)
        landed, at = s.tail.held, s.tail.mark()
        s.pending = pump.Pending(s.gate, pad=pad)
        if s.pending.done(30):
            self.assertIsNotNone(s.tail.wait("turn.closed", at, timeout=30),
                                 "the turn was answered and its turn.closed never came")
            # Under `hold` nothing is dropped: a turn that completed by dropping its
            # pad fails the row rather than skipping it.
            self.no_gap(s)
            wrote = s.tail.held - landed
            # A turn that completed by keeping none of its pad, and counting no gap,
            # lost it silently: it fails the row too.
            self.assertGreaterEqual(wrote, pad, f"the turn completed and its {pad}-byte "
                                    f"pad was not kept: {wrote} bytes written")
            self.rec.note(f"the condition does not hold: the stub's largest turn wrote "
                          f"{wrote} bytes and completed, from {landed} held")
            self.skipTest(f"one turn wrote {wrote} bytes, within the 8 MiB room")
        self.assertTrue(s.tail.quiet(10), "the feed did not stop")
        s.stopped_at = at
        return s

    def test_B11_stop_reading_last_8mib(self):
        s = self.stopped_mid_turn()
        self.assertNotIn("turn.closed", [label for _, label in self.labels(s, s.stopped_at)],
                         "the turn completed")
        self.no_gap(s)
        s.tail.take_all()
        self.assertTrue(s.pending.done(60), "the turn did not resume after a taken")
        self.assertIsNotNone(s.tail.wait("turn.closed", s.stopped_at, timeout=30))
        numbers = [item[1] for item, _ in self.labels(s)]
        self.assertEqual(numbers, list(range(1, len(numbers) + 1)))
        self.no_gap(s)

    def test_B12_unload_under_hold_away_forfeits(self):
        s = self.stopped_mid_turn()
        began = time.monotonic()
        code, answer = s.agent.run("unload", timeout=240)
        took = time.monotonic() - began
        self.rec.note(f"the unload answered in {int(took)} s")
        self.assertNotEqual(code, 0, answer)
        self.assertEqual(answer.get("kind"), pump.DESCRIPTORS_UNUSABLE, answer)
        self.assertLess(took, 200)
        last = s.tail.last_n()
        # The service drops nothing: a new connection is served the lines held.
        again = pump.Tail(self, live.Trace(self, AGENT1))
        self.assertIsNotNone(again.wait(lambda pair: pair[0][0] == "feed" and
                                        pair[0][1] == last, timeout=30))
        code, answer = live.Agent(self, AGENT1).run("load")
        self.assertNotEqual(code, 0, "a load ran while the run's intake stood")
        at = again.mark()
        again.take_all()
        end = again.wait("end", at, timeout=60)
        self.assertIsNotNone(end, "the run did not end once lines were taken")
        self.assertEqual(pump.body_of(end[1]), {"reason": "closed"})
        run_from = max(at for at, (item, label) in enumerate(again.since())
                       if label == "run")
        self.assertNotIn("unload", [label for _, label in again.since(run_from)])
        agent = live.Agent(self, AGENT1)
        agent.settle()
        agent.load()
        load = again.wait("load", end[0], timeout=30)
        self.assertIsNotNone(load)
        reset = find_reset(pump.body_of(load[1]))
        self.assertEqual((reset or {}).get("reason"), "no-clean-unload", reset)

    def test_B13_mark_gap_before_unload_drains(self):
        s = self.stopped_mid_turn()
        at = s.tail.mark()
        self.assertEqual(s.control.trace_full(on_full="mark_gap")["on_full"], "mark_gap")
        s.agent.unload()
        end = s.tail.wait("end", at, timeout=60)
        self.assertIsNotNone(end)
        self.assertEqual(pump.body_of(end[1]), {"reason": "closed"})
        order = [label for _, label in self.labels(s, at)]
        self.rec.note(f"after the switch: {order}")
        self.assertEqual(order[0], "on_full", order)
        self.assertIn("gap", order)
        self.assertEqual(order[-1], "end", order)

    def test_B14_per_agent_buffers(self):
        self.fresh((AGENT1, AGENT2))
        one = self.standing(fresh=False)
        two = self.standing(agent=AGENT2, fresh=False)
        for _ in range(3):
            two.pump.closed_turn(0)
        base = list(two.pump.latencies)
        one.pump.fill(one.size)
        pending = pump.Pending(one.gate, pad=0)
        for _ in range(3):
            two.pump.closed_turn(0)
        during = two.pump.latencies[len(base):]
        self.rec.note(f"cta2's latency before {base}, while cta1 held {during}")
        self.assertLessEqual(max(during), 2 * max(base) + 1.0)
        self.assertFalse(pending.done(1), "cta1 ran a turn while held")
        self.held_within(one)

    # -- the setting at a full room ----------------------------------------------------

    def full_room(self):
        """B02's state with the room near full: three small turns first, so T10 has
        small lines to take, then a fill whose crossing turn carries the stub's most."""
        s = self.standing()
        for _ in range(3):
            s.pump.closed_turn(0)
        s.crossed = s.pump.fill(s.size, final=s.size)
        return s

    def toggle(self, s, setting):
        """`on_full` changed again and again, nothing taken, until refused: answers the
        setting in force and the one refused."""
        for count in range(TOGGLES):
            want = other(setting)
            raw, value = s.control.ask("trace_full", on_full=want)
            if list(value) == ["trace_full"]:
                self.assertEqual(value["trace_full"]["on_full"], want, raw[:300])
                setting = want
                continue
            self.assertEqual(value.get("refused", {}).get("word"), "buffer_full", raw[:300])
            self.rec.note(f"refused buffer_full after {count} changes, {setting} in force")
            return setting, want
        self.fail(f"{TOGGLES} changes and the room never filled")

    def test_T09_on_full_buffer_full(self):
        s = self.full_room()
        setting, want = self.toggle(s, "hold")
        got = s.control.trace_full()
        self.assertEqual((got["on_full"], got["buffer"]), (setting, s.size), got)
        raw, value = s.control.ask("trace_full", on_full=want, buffer=CEILING)
        self.assertEqual(value.get("refused", {}).get("word"), "buffer_full", raw[:300])
        got = s.control.trace_full()
        self.assertEqual((got["on_full"], got["buffer"]), (setting, s.size), got)
        n, freed = None, 0
        for n, size in s.tail.held_lines():
            freed += size
            if freed >= FREE:
                break
        self.assertGreaterEqual(freed, FREE, "the room held too little to free")
        s.tail.take(n)
        deadline, asks = time.monotonic() + FREED_WITHIN, 0
        while True:
            asks += 1
            raw, value = s.control.ask("trace_full", on_full=want)
            if list(value) == ["trace_full"] or time.monotonic() > deadline:
                break
            self.assertEqual(value.get("refused", {}).get("word"), "buffer_full", raw[:300])
            time.sleep(0.1)
        self.rec.note(f"taken {n}, freeing {freed} bytes; the change asked {asks} times")
        self.assertEqual(list(value), ["trace_full"], raw[:300])
        self.assertEqual(value["trace_full"]["on_full"], want, raw[:300])

    def test_T10_intake_buffer_full_refuses_load(self):
        s = self.full_room()
        setting, _ = self.toggle(s, "hold")
        small = iter(s.tail.held_lines())
        while setting != "mark_gap":
            n, size = next(small)
            self.assertLess(size, SMALL, "no small line was left to take")
            s.tail.take(n)
            raw, value = s.control.ask("trace_full", on_full="mark_gap")
            if list(value) == ["trace_full"]:
                setting, _ = self.toggle(s, "mark_gap")
        s.agent.unload()
        end = s.tail.wait("end", timeout=60)
        self.assertIsNotNone(end)
        at = s.tail.mark()
        code, answer = s.agent.run("load")
        self.assertNotEqual(code, 0, answer)
        self.assertEqual(answer.get("kind"), pump.DESCRIPTORS_UNUSABLE, answer)
        self.assertIsNone(s.tail.wait("run", at, timeout=3), "a run opened with no room")

    def test_T11_buffer_only_when_room_full(self):
        s = self.full_room()
        self.toggle(s, "hold")
        self.assertEqual(s.control.trace_full(buffer=CEILING)["buffer"], CEILING)
        self.assertEqual(s.control.trace_full(buffer=s.size)["buffer"], s.size)
