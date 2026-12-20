#!/usr/bin/env python3
"""Every loaded row's body, run offline against the service double
(`service_double.py`), with its class cleanup.

The rows run as they run live, through `live.Row`'s connections, `live.Agent`'s verbs,
`live.Trace` and `turns.Turns`, and their global checks judge what they received. What
stands in: each connection is dialed as this process (no uid is taken), the unit's
stop, start and restart are the double's, and the admin root, the loop and the worker
are the double's own, in a temporary directory. A row that misreads what it receives
fails here: the four rows that unpacked a feed item as `(n, prev, name, raw)` failed
against a correct feed before the live session could.

The double keeps the contract's own times (5 seconds to `idle`, 10 seconds to write a
line whole), which the rows assert, so the suite takes about three minutes.

Run: `python3 tools/trace-catcher/test_rows.py`. Standard library alone.
"""

import io
import os
import socket
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import live  # noqa: E402
import rows_loaded  # noqa: E402
import service_double  # noqa: E402
import wire  # noqa: E402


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
        return self

    def __exit__(self, *exc):
        laid = self.saved.pop("laid")
        for name, value in self.saved.items():
            setattr(live, name, value)
        live.Agent.laid.clear()
        live.Agent.laid.update(laid)


def loaded_suite(ids=None):
    """The loaded rows, P01 and P02 last as `live.main` orders them."""
    pairs = [(live.ROW.match(case._testMethodName).group(1), case)
             for case in unittest.TestLoader().loadTestsFromTestCase(rows_loaded.Loaded)]
    return unittest.TestSuite(case for row, case in live.ordered(pairs)
                              if ids is None or row in ids)


def run_rows(ids=None):
    """Run the loaded rows against a new double: (the result, the names run in order,
    the double's agents' states after the class cleanup)."""
    with tempfile.TemporaryDirectory(prefix="wa-rows-") as root:
        loop = os.path.join(root, "loop-echo.py")
        with open(loop, "wb") as f:
            f.write(b"# the echo loop the double lays\n")
        service = service_double.Service(root)
        try:
            with Stood(service, loop):
                suite = loaded_suite(ids)
                order = [case._testMethodName for case in suite]
                result = unittest.TextTestRunner(stream=io.StringIO(), verbosity=0).run(suite)
                states = {name: agent.state for name, agent in service.agents.items()}
        finally:
            service.close()
    return result, order, states


class Rows(unittest.TestCase):
    """Every loaded row passes against a correct feed, and the class cleanup leaves no
    agent loaded."""

    @classmethod
    def setUpClass(cls):
        cls.result, cls.order, cls.states = run_rows()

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
            result, _, states = run_rows(ids=("F11",))
        finally:
            rows_loaded.Loaded.test_F11_run_names_settings_in_force = saved
        self.assertEqual(len(result.failures), 1)
        self.assertEqual(states["cta1"], "unloaded")


if __name__ == "__main__":
    unittest.main()
