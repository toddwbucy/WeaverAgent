#!/usr/bin/env python3
"""The driver's tests, with no target: its local checks, its plan, and its acting
order with every command answered here, so nothing reaches ssh, scp or sudo.

Run: `python3 tools/trace-catcher/test_drive.py`.
"""

import contextlib
import hashlib
import io
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import drive  # noqa: E402


class Done:
    def __init__(self, code):
        self.returncode = code


class Driver(unittest.TestCase):
    def setUp(self):
        self.scratch = tempfile.TemporaryDirectory(prefix="ct-drive-")
        d = self.scratch.name
        self.set = os.path.join(d, "set")
        os.makedirs(self.set)
        with open(os.path.join(self.set, "MANIFEST"), "w") as f:
            f.write("a carry set's manifest\n")
        self.sha = hashlib.sha256(b"a carry set's manifest\n").hexdigest()
        self.stub = os.path.join(d, "weaver-spu-stub")
        with open(self.stub, "w") as f:
            f.write("#!/bin/sh\n")
        os.chmod(self.stub, 0o755)
        self.key = os.path.join(d, "key")
        open(self.key, "w").close()
        self.log = os.path.join(d, "rows.log")
        self.fixtures = os.path.join(d, "fixtures")
        self.calls = []
        self.real_run = drive.execute

    def tearDown(self):
        drive.execute = self.real_run
        self.scratch.cleanup()

    def args(self, *more, apply=False):
        argv = ["--set", self.set, "--manifest", self.sha, "--stub", self.stub,
                "--fixtures", self.fixtures, *more]
        if apply:
            argv += ["--apply", "--target", "ct@test", "--key", self.key, "--log", self.log]
        return argv

    def main(self, argv):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = drive.main(argv)
        return code, out.getvalue(), err.getvalue()

    def answer(self, fail=(), rows=0):
        """Answer each command here: 1 for the steps named in `fail`, `rows` for the
        rows, and lay a fixture where the fixtures are brought back."""
        def run(argv):
            self.calls.append(argv)
            command = argv[-1]
            if argv[0] == "scp" and argv[-1].endswith(os.sep + "back"):
                os.makedirs(argv[-1])
                with open(os.path.join(argv[-1], "A01-x.ndjson"), "w") as f:
                    f.write("{}\n")
            if "live.py" in command:
                return Done(rows)
            return Done(1 if any(f in command for f in fail) else 0)
        drive.execute = run

    def names(self, out):
        return [line.split(". ", 1)[1] for line in out.splitlines()
                if line[:2].strip().isdigit() and ". " in line]

    def test_the_plan_names_every_step_in_order_and_acts_on_nothing(self):
        self.answer()
        code, out, err = self.main(self.args())
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(self.calls, [])
        names = self.names(out)
        self.assertEqual(names[0], "make the run's folder")
        self.assertLess(names.index("place the stand-ins"),
                        names.index("install the carry set"))
        self.assertEqual(names[-1], "remove the stand-ins")
        self.assertIn("plan only", out)
        self.assertIn("stand-ins/place.sh, as root:", out)

    def test_the_plan_without_the_take_down_where_kept(self):
        self.answer()
        _, out, _ = self.main(self.args("--keep"))
        self.assertNotIn("remove the stand-ins", self.names(out))

    def test_local_checks_refuse(self):
        self.answer()
        code, _, err = self.main(self.args()[:3] + ["0" * 64] + self.args()[4:])
        self.assertEqual(code, 1)
        self.assertIn("not the one --manifest names", err)
        os.remove(self.stub)
        code, _, err = self.main(self.args())
        self.assertIn("no stub SPU", err)
        self.assertEqual(self.calls, [])

    def test_acting_needs_a_target_a_key_and_a_log(self):
        self.answer()
        code, _, err = self.main(self.args("--apply"))
        self.assertEqual(code, 1)
        for want in ("no target", "no key", "no --log"):
            self.assertIn(want, err)
        code, _, err = self.main(self.args("--apply", "--target", "test; rm", "--key",
                                           self.key, "--log", self.log))
        self.assertIn("not user@host", err)
        self.assertEqual(self.calls, [])

    def test_ssh_checks_the_host_key(self):
        argv = drive.ssh("ct@test", self.key, "true")
        self.assertIn("StrictHostKeyChecking=yes", argv)
        self.assertIn("BatchMode=yes", argv)

    def test_a_clean_run_takes_down_the_stand_ins_last(self):
        self.answer()
        code, out, _ = self.main(self.args(apply=True))
        self.assertEqual(code, 0)
        done = [line[3:] for line in out.splitlines() if line.startswith("== ")]
        self.assertEqual(done[-3:], ["take the stack down", "remove the stub SPU",
                                     "remove the stand-ins"])
        self.assertTrue(os.path.isfile(os.path.join(self.fixtures, "A01-x.ndjson")))

    def test_failed_rows_still_bring_their_fixtures_and_take_down(self):
        self.answer(rows=1)
        code, out, _ = self.main(self.args(apply=True))
        self.assertEqual(code, 1)
        self.assertTrue(os.path.isfile(os.path.join(self.fixtures, "A01-x.ndjson")))
        self.assertIn("== remove the stand-ins", out)

    def test_a_failed_install_takes_down_only_what_was_laid(self):
        self.answer(fail=("install-carry.sh",))
        code, out, err = self.main(self.args(apply=True))
        self.assertEqual(code, 1)
        done = [line[3:] for line in out.splitlines() if line.startswith("== ")]
        self.assertEqual(done[-2:], ["install the carry set", "remove the stand-ins"])
        self.assertIn("'install the carry set' failed", err)


if __name__ == "__main__":
    unittest.main()
