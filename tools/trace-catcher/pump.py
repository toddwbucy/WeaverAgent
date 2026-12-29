#!/usr/bin/env python3
"""The buffer rows' machinery, built once: a catcher that reads and never takes, a pump
that keeps turns going until the held bytes pass a mark, and `taken` to a position.

Standard library alone, sharing no type with the service. Every byte goes through the
row's own connections (`live.Trace`, `turns.Turns`), so the row's recorder keeps it.

- **`Tail` reads one trace connection on its own thread**, from the moment it is made
  until the row ends, so the service's writes never wait on the row
  (`weaver-admin-operator-contract` section 8.5.3: a line not taken whole within 10
  seconds closes the connection). It counts the held bytes as the conventions say:
  every line received numbered above the last `taken`, with its newline. `peak` is
  the most it counted at once (B01). It takes nothing until the row asks, and at the
  row's end it takes every line received, so no row leaves its agent held or its
  reading stopped for the next row's unload.
- **`Pump` turns through the gate one at a time**, each waited for in the feed, until
  the held bytes pass a mark (`fill`): a turn begins only once its predecessor's
  `turn.closed` was received, so the service has numbered every line of it, and the
  pump waits `HOLD_SETTLE` once the mark is passed, so a row judges the service's
  `hold`, not the time it takes to reach the worker. **Where a fill is to end near a
  level**, the pump lands one turn just under the mark and sends the crossing turn
  with the pad that reaches the level, within the stub's budget (`next_turn`). Under
  `mark_gap` the pump waits for no line, since a turn's lines may be dropped
  (`overflow`).
- **`take_positions`** names where to take to: the last line whose taking leaves the
  held bytes above a level, and the first that leaves them at or below it.

The marks are section 8.5.2's: `hold` past the buffer's size less 8 MiB, `go` at half.
"""

import threading
import time

import feed
import turns
import wire

MIB = 1024 * 1024
EIGHT_MIB = 8 * MIB
ROOM = 65536
# The harness's wind-down request (`weaver-coordinator-Spec` section 6), its first words:
# a graceful leave's own turn, which no dialer asked.
WIND_DOWN = "The agent is unloading now."
# Admin's answer to a load or a leave its sink refused, as the floor writes
# `LifecycleRefusal::DescriptorsUnusable`.
DESCRIPTORS_UNUSABLE = "descriptors_unusable"
# A fill's ordinary turn: its `model.request` padded with 4 MiB of the stub's pattern.
PAD = 4 * MIB
# The largest pad the stub writes beside an emission of `EMISSION` bytes.
EMISSION = 64
MAX_PAD = turns.STUB_BUDGET - EMISSION
# How far under the mark a landing turn ends.
GUARD = 4096
# The time the pump gives `hold` to reach the worker once the mark is passed.
HOLD_SETTLE = 1.0
TURN_BOUND = 120


def hold_mark(size):
    return size - EIGHT_MIB


def go_mark(size):
    return size // 2


def next_turn(held, mark, overhead, final=None, pad=PAD, guard=GUARD, budget=MAX_PAD):
    """A fill's next turn, as (its kind, its pad), or None once `held` is past `mark`.

    `overhead` is the most a turn wrote beside its pad, or None before the first turn.
    With no `final`, every turn is a `pad` turn, and the one that passes the mark
    passes it by what it carries. With a `final`, a turn far from the mark carries
    `pad`, the turn that would come within `pad` of it lands `guard` under it, and the
    `cross` turn carries what reaches `final`, at most `budget`."""
    if held > mark:
        return None
    if final is None or overhead is None:
        return ("pad", pad)
    left = mark - held
    if left > pad + overhead + guard:
        return ("pad", pad)
    if left > overhead + 2 * guard:
        return ("land", left - overhead - guard)
    return ("cross", max(0, min(budget, final - held - overhead)))


def take_positions(sizes, level):
    """Over the lines held, ascending (n, bytes) pairs: (the last n whose taking leaves
    the held bytes above `level`, the first n whose taking leaves them at or below it).
    Either is None where there is no such line."""
    held = sum(size for _, size in sizes)
    above = at = None
    for n, size in sizes:
        held -= size
        if held > level:
            above = n
        else:
            at = n
            break
    return above, at


def label_of(item):
    """A tail item's label: an event's kind, another feed line's body name, or the
    exchange's word (`idle`, `gone`, `refused`)."""
    if item[0] != "feed":
        return item[0]
    if item[2] != "event":
        return item[2]
    value = feed.strict(feed.split_line(item[3])[3])
    return value.get("kind") if isinstance(value, dict) else None


def body_of(item):
    return feed.strict(feed.split_line(item[3])[3])


def request_of(item):
    """A `turn.started` event's request, the text that began the turn."""
    payload = body_of(item).get("payload")
    return payload.get("request", "") if isinstance(payload, dict) else ""


class Tail:
    """One trace connection read on its own thread, every item kept in order with its
    label, and the held bytes counted."""

    def __init__(self, row, trace):
        self.row, self.trace = row, trace
        self.cond = threading.Condition()
        self.items = []
        self.sizes = {}
        self.held = self.peak = self.taken = 0
        self.ended, self.eof, self.error, self.stopping = False, False, None, False
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()
        row.addCleanup(self.stop)

    def run(self):
        while not self.stopping:
            try:
                item = self.trace.read(timeout=0.5)
            except wire.Silent:
                continue
            except BaseException as err:  # noqa: B036 - kept for the row to judge
                with self.cond:
                    self.error, self.ended = err, True
                    self.cond.notify_all()
                return
            with self.cond:
                if item is None:
                    self.ended = self.eof = True
                    self.cond.notify_all()
                    return
                if item[0] == "feed":
                    n, size = item[1], len(item[3]) + 1
                    if n > self.taken and n not in self.sizes:
                        self.sizes[n] = size
                        self.held += size
                        self.peak = max(self.peak, self.held)
                self.items.append((item, label_of(item)))
                self.cond.notify_all()

    def stop(self):
        """At the row's end, every line received is taken where the connection stands,
        so no row leaves its agent held or its reading stopped for the next row's
        unload, then the reading ends."""
        if not self.ended:
            try:
                self.take_all()
                time.sleep(0.5)
            except OSError:
                pass
        self.stopping = True
        self.thread.join(timeout=5)

    def mark(self):
        with self.cond:
            return len(self.items)

    def last_n(self):
        with self.cond:
            return max(self.trace.lines, default=0)

    def held_lines(self):
        """The lines received above the last `taken`, ascending (n, bytes)."""
        with self.cond:
            return sorted(self.sizes.items())

    def since(self, at=0):
        with self.cond:
            return list(self.items[at:])

    def wait(self, want, at=0, timeout=60):
        """The first item from `at` whose label is `want` (or for which `want`, a
        callable over (item, label), is true): (index, item), or None where none
        arrived within `timeout` or the connection ended."""
        test = want if callable(want) else (lambda pair: pair[1] == want)
        deadline = time.monotonic() + timeout
        with self.cond:
            while True:
                for index in range(at, len(self.items)):
                    if test(self.items[index]):
                        return index, self.items[index][0]
                at = len(self.items)
                left = deadline - time.monotonic()
                if left <= 0 or self.ended:
                    return None
                self.cond.wait(min(left, 0.5))

    def wait_eof(self, timeout):
        """True once the service closed the connection, with no read error, within
        `timeout` seconds."""
        deadline = time.monotonic() + timeout
        with self.cond:
            while not self.ended:
                left = deadline - time.monotonic()
                if left <= 0:
                    return False
                self.cond.wait(min(left, 0.5))
            return self.eof

    def quiet(self, seconds, at=None):
        """True where no feed line arrived for `seconds` from now."""
        at = self.mark() if at is None else at
        return self.wait(lambda pair: pair[0][0] == "feed", at, seconds) is None

    def take(self, n):
        with self.cond:
            for k in [k for k in self.sizes if k <= n]:
                self.held -= self.sizes.pop(k)
            self.taken = max(self.taken, n)
        self.trace.take(n)

    def take_all(self):
        n = self.last_n()
        if n:
            self.take(n)
        return n

    def crossing(self, level):
        """The first line received whose numbering put the held bytes past `level`,
        counted from the first line received with nothing taken; None where none did."""
        held = 0
        with self.cond:
            for item, _ in self.items:
                if item[0] == "feed":
                    held += len(item[3]) + 1
                    if held > level:
                        return item[1]
        return None


class Pending:
    """One turn on its own thread, which may wait in the gate while the agent is held."""

    def __init__(self, gate, pad=None, emission=None, timeout=600):
        self.answer = self.error = self.answered = None
        self.began = time.monotonic()
        self.thread = threading.Thread(target=self.run, args=(gate, pad, emission, timeout),
                                       daemon=True)
        self.thread.start()

    def run(self, gate, pad, emission, timeout):
        try:
            self.answer = gate.turn(emission=emission, request=pad, timeout=timeout)
            self.answered = time.monotonic()
        except BaseException as err:  # noqa: B036 - kept for the row to judge
            self.error = err

    def done(self, timeout):
        self.thread.join(timeout)
        return not self.thread.is_alive()


class Pump:
    """Turns through one agent's gate, judged in its tail."""

    def __init__(self, row, gate, tail):
        self.row, self.gate, self.tail = row, gate, tail
        self.overhead = None
        self.latencies = []

    def turn(self, pad, emission=None):
        """One turn, answered: its latency in seconds."""
        began = time.monotonic()
        self.gate.turn(emission=emission, request=pad, timeout=TURN_BOUND)
        took = time.monotonic() - began
        self.latencies.append(took)
        return took

    def closed_turn(self, pad, emission=None):
        """One turn, answered, and its `turn.closed` received: the bytes it added."""
        at, before = self.tail.mark(), self.tail.held
        self.turn(pad, emission)
        got = self.tail.wait("turn.closed", at, timeout=60)
        self.row.assertIsNotNone(got, "a turn answered whose turn.closed never came")
        added = self.tail.held - before
        self.overhead = max(self.overhead or 0, added - (pad or 0))
        return added

    def fill(self, size, final=None, emission=None, land=False):
        """Turns until the held bytes pass the hold mark of `size`, the crossing turn
        sized toward `final` where one is named: answers the n of the line that passed
        the mark. Every turn's lines are kept, as under `hold` they are. **With `land`,
        the fill stops before its crossing turn** and answers the pad that turn would
        carry, so a row sends it itself."""
        mark = hold_mark(size)
        budget = turns.STUB_BUDGET - (emission or EMISSION)
        while (step := next_turn(self.tail.held, mark, self.overhead, final,
                                 budget=budget)) is not None:
            kind, pad = step
            if land and kind == "cross":
                self.row.rec.note(f"the fill landed at held {self.tail.held}, under "
                                  f"{mark}; overhead {self.overhead}")
                return pad
            self.closed_turn(pad, emission)
        if land:
            self.row.fail(f"the fill passed {mark} before its crossing turn")
        crossed = self.tail.crossing(mark)
        self.row.rec.note(f"the fill passed {mark} at n={crossed}; held {self.tail.held}")
        time.sleep(HOLD_SETTLE)
        return crossed

    def overflow(self, beyond, pad=PAD):
        """Turns, none waited for in the feed, until their pads sum past `beyond`, and
        then the tail caught up, a second with no line: answers their latencies."""
        sent, took = 0, []
        while sent <= beyond:
            took.append(self.turn(pad))
            sent += pad
        while not self.tail.quiet(1.0):
            pass
        return took
