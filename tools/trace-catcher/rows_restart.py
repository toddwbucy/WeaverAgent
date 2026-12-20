#!/usr/bin/env python3
"""The rows that restart the service, kept together so a session restarts it in one
block, last: N04, a restart while cta1 is loaded, and T13, the service's
`--trace-buffer` at three values. Each row's ID, name and assertion are the clause
list's; `CLAUSES` names the sections of `weaver-admin-operator-contract` each row reads.

- **N04** restarts the service with cta1 serving and its catcher taking nothing. The
  trace connection ends; the run's unclean end is on the next load's `load` event, its
  `reset` naming the prior run `no-clean-unload` (`weaver-trace-Spec` section 2), and
  the next feed starts again at 1 with the new instance (section 8.5.5).
- **T13** lays a root drop-in on the service's unit naming the ceiling (`dropin.py`),
  restarts the service and reads it back: `trace_full` names the ceiling and an unset
  agent's size as the flag, a size one past it is refused `buffer_refused` naming it,
  and a run's `run` names it. The drop-in is removed when the row ends, whatever its
  end, by its sha256, and the service restarted at its defaults.

Not here: N05, an install refused while an agent is loaded, which needs a built
checkout on the test machine (the act's brief).

Run only through `live.py`, as root on the test machine.
"""

import time

import dropin
import live
import pump
import turns
from live import AGENT1, AGENT2, CEILING
from rows_buffer import find_reset

# How long the agent may read other than unloaded once its record has failed.
ENDS_WITHIN = 30


class Restart(live.Row):
    CLAUSES = {
        "N04": "8.5.5 a restart ends a loaded run, 8.5.1 feed",
        "T13": "8.5.2 the ceiling, 8.5.4 buffer_refused",
    }

    @classmethod
    def tearDownClass(cls):
        live.settle_after((AGENT1, AGENT2))

    def test_N04_restart_ends_loaded_run(self):
        self.fresh()
        agent = live.Agent(self, AGENT1)
        agent.load()
        turns.Turns(self, AGENT1).turn()
        tail = pump.Tail(self, live.Trace(self, AGENT1))
        self.assertIsNotNone(tail.wait("turn.closed", timeout=30))
        at = tail.mark()
        old = tail.trace.instance
        new = self.restart()
        self.assertNotEqual(new, old)
        self.assertTrue(tail.wait_eof(40), f"no EOF on the trace connection: {tail.error}")
        after = [(item, label) for item, label in tail.since(at) if item[0] == "feed"]
        self.assertLessEqual({label for _, label in after}, {"end"}, after)
        for item, _ in after:
            self.assertEqual(pump.body_of(item), {"reason": "stopping"})
        agent = live.Agent(self, AGENT1)
        self.rec.note(f"cta1 after the restart: {agent.show()}")
        # The worker stands until its next record, which its run's intake no longer
        # reads: a turn drives one, so the run ends by its own failed record. **No
        # verb may be needed**: an agent that answers the turn, or still reads other
        # than unloaded after it, served on past the restart, and fails the row.
        pending = pump.Pending(turns.Turns(self, AGENT1), pad=0, timeout=60)
        self.assertTrue(pending.done(70), "the turn after the restart did not end")
        self.rec.note(f"the turn after the restart: {pending.answer or pending.error!r}")
        self.assertIsNone(pending.answer,
                          f"cta1 answered a turn after the restart: {pending.answer!r}")
        deadline = time.monotonic() + ENDS_WITHIN
        while (state := agent.show().get("state")) not in ("unloaded", "absent"):
            self.assertLess(time.monotonic(), deadline,
                            f"cta1 still {state} {ENDS_WITHIN} s after its failed record")
            time.sleep(0.5)
        self.assertEqual(agent.settle(), [], "a verb was needed after the restart")
        agent.load()
        again = pump.Tail(self, live.Trace(self, AGENT1))
        first = again.wait(lambda pair: pair[0][0] == "feed", timeout=30)
        self.assertIsNotNone(first)
        self.assertEqual((first[1][1], first[1][2]), (1, "feed"))
        self.assertEqual(pump.body_of(first[1])["instance"], new)
        load = again.wait("load", timeout=30)
        self.assertIsNotNone(load, "the new run has no load event")
        reset = find_reset(pump.body_of(load[1]))
        self.assertEqual((reset or {}).get("reason"), "no-clean-unload", reset)

    def defaults(self):
        """The drop-in removed by the sha256 laid, and the service at its defaults.
        **The removal stands in a `finally`**, so a settle that fails leaves no drop-in
        laid behind it."""
        try:
            live.Agent(self, AGENT1).settle()
        finally:
            if dropin.remove(laid=self.laid):
                self.rec.note("the drop-in removed")
            live.systemctl("daemon-reload")
        self.restart()
        got = live.Control(self, AGENT1).trace_full()
        self.assertEqual(got["ceiling"], CEILING, got)

    def test_T13_ceiling_from_flag(self):
        binary = dropin.unit_binary()
        self.rec.note(f"the unit runs {binary.rsplit('/', 1)[-1]}")
        self.laid = None
        self.addCleanup(self.defaults)
        for value in dropin.VALUES:
            live.Agent(self, AGENT1).settle()
            self.laid = dropin.lay(binary, value)
            live.systemctl("daemon-reload")
            self.restart()
            control = live.Control(self, AGENT1)
            got = control.trace_full()
            self.assertEqual((got["ceiling"], got["buffer"]), (value, value), got)
            raw, answer = control.ask("trace_full", buffer=value + 1)
            refused = answer.get("refused", {})
            self.assertEqual(refused.get("word"), "buffer_refused", raw[:300])
            self.assertEqual(refused.get("ceiling"), value, raw[:300])
            self.assertEqual(control.trace_full(buffer=value)["buffer"], value)
            agent = live.Agent(self, AGENT1)
            agent.load()
            tail = pump.Tail(self, live.Trace(self, AGENT1))
            run = tail.wait("run", timeout=30)
            self.assertIsNotNone(run)
            self.assertEqual(pump.body_of(run[1])["buffer"], value)
            agent.unload()
