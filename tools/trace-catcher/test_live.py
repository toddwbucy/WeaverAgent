#!/usr/bin/env python3
"""The live rows' common ground, tested with no service: the connection made by
another process and passed back, the global checks over bytes built here, and the
rows' own naming. The rows themselves run only on the test machine.

Run: `python3 tools/trace-catcher/test_live.py`.
"""

import hashlib
import json
import os
import re
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import fixture  # noqa: E402
import live  # noqa: E402
import rows_inject  # noqa: E402
import rows_service  # noqa: E402
import standins  # noqa: E402
import wire  # noqa: E402

ZEROS = "0" * 64
# The rows this child carries: the clause list's rows on the service alone, and the
# plan's injector rows.
SERVICE_ALONE = ["A01", "A02", "A03", "A04", "A05", "A06", "A07", "A08", "A09", "A10",
                 "A11", "A13", "A14", "A15", "E06", "E15", "F01", "M05", "N01", "N02",
                 "N03", "T01", "T02", "T04", "T05", "T07", "T12", "T14"]
INJECTOR = ["I%02d" % i for i in range(1, 11)]


def chain(*bodies, first=1, prev=ZEROS):
    """Feed lines of the contract's form for the bodies given, chained."""
    out = []
    for n, body in enumerate(bodies, start=first):
        raw = b'{"n":%d,"prev":"%s",%s}' % (n, prev.encode(), body)
        out.append(raw)
        prev = hashlib.sha256(raw).hexdigest()
    return out


FEED = chain(b'"feed":{"agent":"cta1","instance":"0123456789abcdef"}',
             b'"run":{"started":"2026-12-18T00:00:00Z","on_full":"hold","buffer":67108864}',
             b'"event":{"a":1}', b'"end":{"reason":"closed"}')
OPEN = b'{"open":{"version":11,"instance":"0123456789abcdef"}}'


def joined(lines):
    return b"".join(line + b"\n" for line in lines)


class DialAs(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(prefix="ct-live-")
        self.path = os.path.join(self.dir.name, "s")
        self.server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.server.bind(self.path)
        self.server.listen(512)

    def tearDown(self):
        self.server.close()
        self.dir.cleanup()

    def test_another_process_connects_and_passes_the_socket(self):
        socks = live.dial_as(3, None, self.path)
        self.assertEqual(len(socks), 3)
        for sock in socks:
            peer, _ = self.server.accept()
            pid, uid, _ = struct.unpack("3i", peer.getsockopt(
                socket.SOL_SOCKET, socket.SO_PEERCRED, struct.calcsize("3i")))
            # The kernel fixed the peer at the connect, in the child.
            self.assertNotEqual(pid, os.getpid())
            self.assertEqual(uid, os.getuid())
            sock.sendall(b"x")
            self.assertEqual(peer.recv(1), b"x")
            peer.close()
            sock.close()

    def test_more_than_one_batch(self):
        socks = live.dial_as(250, None, self.path)
        self.assertEqual(len(socks), 250)
        for sock in socks:
            self.server.accept()[0].close()
            sock.close()

    def test_a_failed_connect_is_its_own_error(self):
        with self.assertRaises(FileNotFoundError):
            live.dial_as(1, None, self.path + "-none")


class StandIns(unittest.TestCase):
    def test_the_header_names_the_files_measured_at_their_places(self):
        with tempfile.TemporaryDirectory() as d:
            src, root = os.path.join(d, "src"), os.path.join(d, "root")
            os.makedirs(src)
            built = {}
            for name, target in standins.PLACES.items():
                body = f"the {name} stand-in\n".encode()
                with open(os.path.join(src, name), "wb") as f:
                    f.write(body)
                built[name] = hashlib.sha256(body).hexdigest()
                os.makedirs(os.path.join(root, os.path.dirname(target).lstrip("/")))
            with self.assertRaises(ValueError):
                live.stand_ins_placed(built, root)
            for name, target in standins.PLACES.items():
                shutil.copyfile(os.path.join(src, name),
                                os.path.join(root, target.lstrip("/")))
            self.assertEqual(live.stand_ins_placed(built, root), built)
            with open(os.path.join(root, standins.PLACES["nvidia-smi"].lstrip("/")),
                      "ab") as f:
                f.write(b"changed\n")
            with self.assertRaises(ValueError):
                live.stand_ins_placed(built, root)


class GlobalChecks(unittest.TestCase):
    def test_agent_unknown_is_a_word_of_the_table(self):
        """The service's `agent_unknown` (#855) is a refusal word, not a fault.
        Perturbation: drop it from WORDS, and T14's refusals fault."""
        got = joined([b'{"refused":{"word":"agent_unknown","detail":"x"}}'])
        self.assertEqual(live.global_faults(got, None), [])

    def test_a_clean_trace(self):
        got = joined([OPEN] + FEED[:2] + [b'{"idle":{"next":3}}'] + FEED[2:])
        self.assertEqual(live.global_faults(got, "trace"), [])

    def test_a_refusal_of_another_word(self):
        got = joined([b'{"refused":{"word":"nope","detail":"x"}}'])
        self.assertEqual(len(live.global_faults(got, "trace")), 1)
        got = joined([b'{"refused":{"word":"full"}}'])
        self.assertEqual(len(live.global_faults(got, "trace")), 1)
        got = joined([b'{"refused":{"word":"full","detail":"past the bound"}}'])
        self.assertEqual(live.global_faults(got, None), [])

    def test_a_line_after_a_refusal_on_an_opened_trace(self):
        refusal = b'{"refused":{"word":"ask_malformed","detail":"x"}}'
        got = joined([OPEN] + FEED[:1] + [refusal])
        self.assertEqual(live.global_faults(got, "trace"), [])
        got = joined([OPEN] + FEED[:1] + [refusal] + FEED[1:2])
        faults = live.global_faults(got, "trace")
        self.assertEqual(len(faults), 1, faults)
        self.assertIn("after a refusal", faults[0])

    def test_a_line_after_a_refused_opening(self):
        got = joined([b'{"refused":{"word":"full","detail":"x"}}', b'{"idle":{"next":1}}'])
        self.assertEqual(len(live.global_faults(got, "trace")), 1)

    def test_a_trace_line_of_no_kind(self):
        got = joined([OPEN, b'{"hold":{}}'])
        self.assertEqual(len(live.global_faults(got, "trace")), 1)

    def test_a_partial_line(self):
        got = joined([OPEN]) + FEED[0][:20]
        self.assertEqual(len(live.global_faults(got, "trace")), 1)

    def test_a_number_skipped(self):
        got = joined([OPEN, FEED[0], FEED[2]])
        self.assertTrue(live.global_faults(got, "trace"))

    def test_a_rewind_starts_a_new_stretch(self):
        got = joined([OPEN] + FEED[:3] + FEED[1:])
        self.assertEqual(live.global_faults(got, "trace"), [])

    def test_a_rewound_line_that_changed(self):
        changed = FEED[2].replace(b'"a":1', b'"a":2')
        got = joined([OPEN] + FEED[:3] + [changed, FEED[3]])
        self.assertTrue(live.global_faults(got, "trace"))

    def test_an_intake_carries_hold_and_go_alone(self):
        self.assertEqual(live.global_faults(joined([OPEN, b'{"hold":{}}', b'{"go":{}}']),
                                            "intake"), [])
        self.assertEqual(len(live.global_faults(joined([OPEN, b'{"idle":{"next":1}}']),
                                                "intake")), 1)


class RunAsTheRowsModule(unittest.TestCase):
    """Run as a script, live.py fills the OUT the rows read: the folder their
    fixtures are written to. Perturbation: run main in `__main__` again and the rows'
    OUT names no folder."""

    def test_the_rows_read_the_folder_main_was_given(self):
        scratch = tempfile.mkdtemp(prefix="ct-live-run-")
        self.addCleanup(shutil.rmtree, scratch)
        sums = os.path.join(scratch, "SUMS.json")
        with open(sums, "w") as f:
            f.write("{}")
        out = os.path.join(scratch, "fixtures")
        here = os.path.dirname(os.path.abspath(__file__))
        code = (
            "import os, runpy, sys\n"
            f"sys.path.insert(0, {here!r})\n"
            "import live\n"
            "os.geteuid = lambda: 0\n"
            "live.stand_ins_placed = lambda built: {'libcuda.so.1': 'placed'}\n"
            f"sys.argv = ['live.py', '--out', {out!r}, '--stand-ins', {sums!r}, 'Z99']\n"
            "try:\n"
            f"    runpy.run_path({os.path.join(here, 'live.py')!r}, run_name='__main__')\n"
            "except SystemExit as e:\n"
            "    print('exit', e.code)\n"
            "print('dir', live.OUT['dir'], live.OUT['stand_ins'])\n")
        said = subprocess.run([sys.executable, "-I", "-c", code], capture_output=True,
                              text=True, timeout=60)
        # Z99 is no row: refused, with nothing run (CodeRabbit on #844).
        # Perturbation: let an unknown row through, and the empty suite exits 0.
        self.assertIn("exit 2", said.stdout, said.stdout + said.stderr)
        self.assertIn("no row Z99", said.stderr)
        self.assertIn(f"dir {out} {{'libcuda.so.1': 'placed'}}", said.stdout,
                      said.stdout + said.stderr)


class PartWritten(unittest.TestCase):
    """A line left part written when its row ends is recorded as far as it was
    sent (CodeRabbit on #844). Perturbation: flush records nothing, and the
    fixture's last step is the line before it."""

    def test_the_part_sent_is_recorded(self):
        near, far = socket.socketpair(socket.AF_UNIX, socket.SOCK_STREAM)
        self.addCleanup(near.close)
        self.addCleanup(far.close)
        rec = fixture.Recorder("X00", "part", "-")
        intake = rows_inject.Intake.__new__(rows_inject.Intake)
        intake.conn = wire.Conn(near, "i1", rec)
        intake.pending = [b"0123456789\n", 4]
        intake.flush()
        self.assertIsNone(intake.pending)
        self.assertEqual(fixture.decode(rec.steps[-1]["segments"]), b"0123")
        intake.flush()
        self.assertEqual(len(rec.steps), 1, "a second flush records nothing")

    def test_a_send_that_raises_keeps_the_part_already_sent(self):
        """Perturbation: the progress is kept only after the loop, and the fixture
        records nothing of the four bytes the first send delivered."""
        near, far = socket.socketpair(socket.AF_UNIX, socket.SOCK_STREAM)
        self.addCleanup(near.close)
        self.addCleanup(far.close)

        class Breaks:
            """The first send delivers four bytes, the second meets a closed pipe."""
            calls = 0

            def fileno(self):
                return near.fileno()

            def setblocking(self, flag):
                pass

            def send(self, view):
                Breaks.calls += 1
                if Breaks.calls == 1:
                    return near.send(view[:4])
                raise BrokenPipeError

        rec = fixture.Recorder("X00", "part", "-")
        intake = rows_inject.Intake.__new__(rows_inject.Intake)
        intake.conn = wire.Conn(near, "i1", rec)
        intake.conn.sock = Breaks()
        intake.pending = None
        with self.assertRaises(BrokenPipeError):
            intake.write_within(b"0123456789", 5)
        self.assertEqual(intake.pending[1], 4)
        intake.flush()
        self.assertEqual(fixture.decode(rec.steps[-1]["segments"]), b"0123")


class BigLines(unittest.TestCase):
    """The injection rows' lines are each one JSON object of the length asked for,
    so the service carries them as `event`. Perturbation: write the number as `%04d`
    unquoted and none parses."""

    def test_each_line_is_one_json_object_of_its_length(self):
        for i in (1, 12, 9999):
            for length in (64, 1024 * 1024, 16777216):
                line = rows_inject.big(i, length)
                self.assertEqual(len(line), length)
                self.assertIsInstance(json.loads(line), dict)
                self.assertNotIn(b"\n", line)


class StartedLimit(unittest.TestCase):
    """A13 notes the open-file limit from the service's last start line. A journal
    holds other lines, and a restart leaves more than one start line."""

    def test_the_last_start_line_names_the_limit(self):
        log = "\n".join([
            "not json",
            json.dumps({"event": "started", "nofile_soft": 1024, "nofile_hard": 524288}),
            json.dumps({"event": "open", "version": 11}),
            json.dumps({"event": "started", "nofile_soft": 8192, "nofile_hard": 8192}),
            "[1, 2]",
        ])
        self.assertEqual(live.started_limit(log), (8192, 8192))

    def test_no_start_line_is_none(self):
        self.assertIsNone(live.started_limit('{"event": "open"}\nplain text\n'))


class Naming(unittest.TestCase):
    def rows(self):
        found = []
        for module in (rows_service, rows_inject):
            for name in dir(module):
                cls = getattr(module, name)
                if isinstance(cls, type) and issubclass(cls, live.Row) and cls is not live.Row:
                    for method in dir(cls):
                        if method.startswith("test_"):
                            match = live.ROW.match(method)
                            self.assertIsNotNone(match, method)
                            self.assertIn(match.group(1), cls.CLAUSES, method)
                            found.append(match.group(1))
        return found

    def test_each_row_once_with_its_clauses(self):
        found = self.rows()
        self.assertEqual(len(found), len(set(found)))
        self.assertEqual(sorted(found), sorted(SERVICE_ALONE + INJECTOR))

    def test_only_t14_asks_trace_full_for_a_name_of_no_agent(self):
        """The service refuses `trace_full` for a name of no agent `agent_unknown`
        (section 8.5.4), so a row that sets one opens its control connection on a made
        agent; T14 alone opens one on a name of no agent, to be refused."""
        rows = {}
        for module in (rows_service, rows_inject):
            source = open(module.__file__).read()
            for name, body in re.findall(r"\n    def (test_\w+)\(self\):\n(.*?)(?=\n    def |\Z)",
                                         source, re.S):
                rows[name.split("_")[1]] = body
        self.assertIn("I10", rows)
        named = sorted(row for row, body in rows.items()
                       if re.search(r'Control\(self, "ct-', body))
        self.assertEqual(named, ["T14"])
        self.assertIn('Control(self, AGENT1)', rows["I10"])


if __name__ == "__main__":
    unittest.main()
