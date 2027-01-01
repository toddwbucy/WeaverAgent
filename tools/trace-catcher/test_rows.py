#!/usr/bin/env python3
"""Every loaded, buffer and restart row's body, run offline against the service double
(`service_double.py`), with its class cleanup.

The rows run as they run live, through `live.Row`'s connections, `live.Agent`'s verbs,
`live.Trace`, `pump.Tail` and `turns.Turns`, and their global checks judge what they
received. What stands in: each connection is dialed as this process (no uid is
taken), the unit's stop, start and restart and systemd's daemon-reload are the
double's, the drop-in's folder is the double's own, and so are the admin root, the
loop and the worker, in a temporary directory. A row that misreads what it receives
fails here: the four rows that unpacked a feed item as `(n, prev, name, raw)` failed
against a correct feed before the live session could.

The double keeps the contract's own times (5 seconds to `idle`, 10 seconds to write a
line whole, 10 seconds for a load's records), which the rows assert, but for a
service's stop, which waits 3 seconds for a catcher here rather than 30, and a leave's
deadline, 3 seconds rather than 150. **B11 to B13 run twice**: against the double as
the stub's record stands, where one turn stays within the 8 MiB room and they skip,
and with its pad written twice (`TWICE_PAST`), where the condition holds. The suite
takes about ten minutes.

Run: `python3 tools/trace-catcher/test_rows.py`. Standard library alone.
"""

import io
import os
import socket
import sys
import tempfile
import threading
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import dropin  # noqa: E402
import live  # noqa: E402
import pump  # noqa: E402
import rows_buffer  # noqa: E402
import rows_loaded  # noqa: E402
import rows_restart  # noqa: E402
import service_double  # noqa: E402
import wire  # noqa: E402

BINARY = "/opt/weaver/bin/weaver-admin-service"
# The double's times shortened here: a stop's wait for a catcher, a leave's deadline.
QUICK = {"STOP_WAITS": 3.0, "UNLOAD_BOUND": 3.0}


class Stood:
    """The live module's reach to the machine, stood in by the double, and put back."""

    def __init__(self, service, loop):
        self.service, self.loop, self.saved = service, loop, {}

    def dial_as(self, count, who=None, path=wire.SOCKET):
        path = self.service.path if path == wire.SOCKET else path
        socks = []
        try:
            for _ in range(count):
                sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                sock.connect(path)
                socks.append(sock)
        except OSError:
            for sock in socks:
                sock.close()
            raise
        return socks

    def __enter__(self):
        own = (os.getuid(), os.getgid(), [os.getgid()])
        for name, value in (("dial_as", self.dial_as),
                            ("ids_of", lambda account, groups=False: own),
                            ("systemctl", self.service.systemctl),
                            ("ready", self.service.ready),
                            ("ADMIN_ROOT", self.service.admin_root),
                            ("LOOP", self.loop)):
            self.saved[name] = getattr(live, name)
            setattr(live, name, value)
        self.saved["laid"] = set(live.Agent.laid)
        live.Agent.laid.clear()
        self.dropin = {"DIR": dropin.DIR, "unit_binary": dropin.unit_binary}
        dropin.DIR = self.service.dropin_dir
        dropin.unit_binary = lambda show=None: BINARY
        return self

    def __exit__(self, *exc):
        laid = self.saved.pop("laid")
        for name, value in self.saved.items():
            setattr(live, name, value)
        for name, value in self.dropin.items():
            setattr(dropin, name, value)
        live.Agent.laid.clear()
        live.Agent.laid.update(laid)


class Knobs:
    """The double's module constants set for one run, and put back."""

    def __init__(self, knobs):
        self.knobs, self.saved = knobs or {}, {}

    def __enter__(self):
        for name, value in self.knobs.items():
            self.saved[name] = getattr(service_double, name)
            setattr(service_double, name, value)
        return self

    def __exit__(self, *exc):
        for name, value in self.saved.items():
            setattr(service_double, name, value)


def loaded_suite(ids=None, classes=(rows_loaded.Loaded,)):
    """The rows of `classes`, in the order `live.main` gives them."""
    pairs = [(live.ROW.match(case._testMethodName).group(1), case)
             for cls in classes
             for case in unittest.TestLoader().loadTestsFromTestCase(cls)]
    return unittest.TestSuite(case for row, case in live.ordered(pairs)
                              if ids is None or row in ids)


def run_rows(ids=None, classes=(rows_loaded.Loaded,), knobs=None):
    """Run rows against a new double: (the result, the names run in order, the
    double's agents' states after the class cleanup, what stands in the drop-in's
    folder)."""
    with tempfile.TemporaryDirectory(prefix="wa-rows-") as root:
        loop = os.path.join(root, "loop-echo.py")
        with open(loop, "wb") as f:
            f.write(b"# the echo loop the double lays\n")
        dropins = os.path.join(root, "weaver-admin.service.d")
        with Knobs(knobs):
            service = service_double.Service(root, dropin_dir=dropins)
            try:
                with Stood(service, loop):
                    suite = loaded_suite(ids, classes)
                    order = [case._testMethodName for case in suite]
                    result = unittest.TextTestRunner(stream=io.StringIO(),
                                                     verbosity=0).run(suite)
                    states = {name: agent.state for name, agent in service.agents.items()}
            finally:
                service.close()
            left = sorted(os.listdir(dropins)) if os.path.isdir(dropins) else []
    return result, order, states, left


def faults_of(result):
    return [f"{case._testMethodName}:\n{text[-2500:]}"
            for case, text in result.errors + result.failures]


class Rows(unittest.TestCase):
    """Every loaded row passes against a correct feed, and the class cleanup leaves no
    agent loaded."""

    @classmethod
    def setUpClass(cls):
        cls.result, cls.order, cls.states, _ = run_rows()

    def test_every_loaded_row_passes_against_the_double(self):
        faults = [f"{case._testMethodName}:\n{text[-1500:]}"
                  for case, text in self.result.errors + self.result.failures]
        self.assertEqual(faults, [], "\n\n".join(faults))
        self.assertEqual(self.result.testsRun, len(rows_loaded.Loaded.CLAUSES))

    def test_p01_and_p02_run_last(self):
        self.assertEqual([live.ROW.match(n).group(1) for n in self.order[-2:]],
                         ["P01", "P02"])

    def test_the_class_cleanup_leaves_no_agent_loaded(self):
        self.assertEqual(self.states["cta1"], "unloaded")


class TakenInTheWrite(unittest.TestCase):
    """**A `taken` may name the line that the service is still writing** (8.5.3): the
    lines before it go at once, and that line once it is written whole. Where the write
    fails it stays held. One above it is malformed.

    Perturbations: judge a `taken` by the lines written whole, and the first is refused;
    free the line at once, and the failed write has lost it."""

    def told(self, n, whole):
        held = {"lines": {k: b"x" for k in (1, 2, 3)}, "sizes": {1: 1, 2: 1, 3: 1},
                "held": 3, "oldest": 1, "next": 4}

        class Alone:
            cond, feeds, agents, traces = threading.Condition(), {"cta1": held}, {}, {}

        seen = []

        class Writing(service_double.Trace):
            def whole(self, data):
                if data != b"x\n" or self.begun < 2:
                    return True
                with self.service.cond:
                    self.act("taken", n)
                    seen.append(sorted(held["lines"]))
                return whole and not self.closing

        ours, theirs = socket.socketpair()
        with ours, theirs:
            trace = Writing(Alone, ours, None, "cta1")
            held["lines"].pop(3)
            trace.cursor = 1
            if whole:
                # One pass of the writer after line 2, and it ends.
                threading.Timer(0.2, trace.end).start()
            trace.write()
        return seen, sorted(held["lines"]), trace.closing

    def test_the_line_in_hand_goes_once_it_is_written(self):
        self.assertEqual(self.told(2, whole=True), ([[2]], [], False))

    def test_a_write_that_fails_keeps_the_line(self):
        self.assertEqual(self.told(2, whole=False), ([[2]], [2], False))

    def test_one_above_the_line_in_hand_is_malformed(self):
        self.assertEqual(self.told(3, whole=True), ([[1, 2]], [1, 2], True))


class Cleanup(unittest.TestCase):
    """**The class cleanup settles an agent a failed row left loaded.** A row that
    fails after its load would leave cta1 serving, and the take-down refuse.

    Perturbation: empty `Loaded.tearDownClass` and cta1 stays idle."""

    def test_a_failed_row_leaves_no_agent_loaded(self):
        saved = rows_loaded.Loaded.test_F11_run_names_settings_in_force

        def fails(row):
            row.up()
            row.fail("a row that fails while cta1 serves")

        rows_loaded.Loaded.test_F11_run_names_settings_in_force = fails
        try:
            result, _, states, _ = run_rows(ids=("F11",))
        finally:
            rows_loaded.Loaded.test_F11_run_names_settings_in_force = saved
        self.assertEqual(len(result.failures), 1)
        self.assertEqual(states["cta1"], "unloaded")


CONDITIONAL = ("B11", "B12", "B13")


class BufferRows(unittest.TestCase):
    """Every buffer row passes against a correct buffer, the conditional rows skip as
    the stub's record stands, naming what one turn wrote, and the class cleanup leaves
    neither agent loaded."""

    @classmethod
    def setUpClass(cls):
        cls.result, cls.order, cls.states, _ = run_rows(
            classes=(rows_buffer.Buffer,), knobs=QUICK)

    def test_every_buffer_row_passes_against_the_double(self):
        faults = faults_of(self.result)
        self.assertEqual(faults, [], "\n\n".join(faults))
        self.assertEqual(self.result.testsRun, len(rows_buffer.Buffer.CLAUSES))

    def test_the_conditional_rows_skip_within_the_room(self):
        skipped = {live.ROW.match(case._testMethodName).group(1): why
                   for case, why in self.result.skipped}
        self.assertEqual(sorted(skipped), list(CONDITIONAL))
        for why in skipped.values():
            self.assertIn("within the 8 MiB room", why)

    def test_the_class_cleanup_leaves_no_agent_loaded(self):
        self.assertEqual(self.states, {"cta1": "unloaded", "cta2": "unloaded"})


class ConditionalRows(unittest.TestCase):
    """**B11 to B13 run where one turn passes the room**: the double writes a pad past
    4 MiB twice, so the stub's largest turn writes more than 8 MiB.

    Perturbation: leave `TWICE_PAST` unset and all three skip."""

    def test_the_conditional_rows_pass_where_the_condition_holds(self):
        result, _, states, _ = run_rows(ids=CONDITIONAL, classes=(rows_buffer.Buffer,),
                                        knobs=dict(QUICK, TWICE_PAST=pump.PAD))
        faults = faults_of(result)
        self.assertEqual(faults, [], "\n\n".join(faults))
        self.assertEqual((result.testsRun, len(result.skipped)), (3, 0))
        self.assertEqual(states["cta1"], "unloaded")


class RestartRows(unittest.TestCase):
    """N04 and T13 pass, and T13 leaves no drop-in, passing or failing."""

    def test_the_restart_rows_pass_and_leave_no_drop_in(self):
        result, order, states, left = run_rows(classes=(rows_restart.Restart,),
                                               knobs=QUICK)
        faults = faults_of(result)
        self.assertEqual(faults, [], "\n\n".join(faults))
        self.assertEqual([live.ROW.match(n).group(1) for n in order], ["N04", "T13"])
        self.assertEqual(left, [])
        self.assertEqual(states["cta1"], "unloaded")

    def test_a_failed_t13_removes_its_drop_in(self):
        """Perturbation: drop `addCleanup(self.defaults)` and the drop-in stands."""
        saved = dropin.lay

        def lay_another(binary, value, directory=None):
            # The second value's drop-in names the third's ceiling, so the row's own
            # assertion fails with a drop-in laid.
            if value == dropin.VALUES[1]:
                value = dropin.VALUES[2]
            return saved(binary, value, directory)

        dropin.lay = lay_another
        try:
            result, _, _, left = run_rows(ids=("T13",), classes=(rows_restart.Restart,),
                                          knobs=QUICK)
        finally:
            dropin.lay = saved
        self.assertEqual((len(result.failures), len(result.errors)), (1, 0),
                         faults_of(result))
        self.assertIn(str(dropin.VALUES[2]), faults_of(result)[0])
        self.assertEqual(left, [])

    def test_a_failed_settle_in_t13s_cleanup_removes_its_drop_in(self):
        """The cleanup's settle fails with the drop-in laid, as a restart that fails
        in a `--keep` session leaves it. Perturbation: remove the drop-in after the
        settle and outside the `finally`, and it stands."""
        saved_settle, saved_defaults = live.Agent.settle, rows_restart.Restart.defaults
        cleaning = []

        def settle(agent, timeout=120):
            if cleaning:
                raise AssertionError("the cleanup's settle failed")
            return saved_settle(agent, timeout)

        def defaults(row):
            cleaning.append(True)
            try:
                saved_defaults(row)
            finally:
                cleaning.clear()

        live.Agent.settle, rows_restart.Restart.defaults = settle, defaults
        try:
            result, _, _, left = run_rows(ids=("T13",), classes=(rows_restart.Restart,),
                                          knobs=QUICK)
        finally:
            live.Agent.settle, rows_restart.Restart.defaults = saved_settle, saved_defaults
        # An assertion raised in a cleanup is the row's failure.
        self.assertEqual((len(result.failures), len(result.errors)), (1, 0),
                         faults_of(result))
        self.assertIn("the cleanup's settle failed", faults_of(result)[0])
        self.assertEqual(left, [])


if __name__ == "__main__":
    unittest.main()
