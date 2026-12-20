#!/usr/bin/env python3
"""T13's drop-in: what it lays, what it refuses to overwrite, and what it removes,
in a temporary folder. No test reaches systemd: the unit's ExecStart is given as
text.

Run: `python3 tools/trace-catcher/test_dropin.py`. Standard library alone.
"""

import contextlib
import io
import os
import stat
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import dropin  # noqa: E402

BINARY = "/opt/weaver/bin/weaver-admin-service"
SHOW = ("{ path=/opt/weaver/bin/weaver-admin-service ; argv[]=/opt/weaver/bin/"
        "weaver-admin-service ; ignore_errors=no ; start_time=[n/a] ; stop_time=[n/a] ; "
        "pid=0 ; code=(null) ; status=0/0 }\n")


class DropIn(unittest.TestCase):
    def setUp(self):
        self.scratch = tempfile.TemporaryDirectory(prefix="ct-dropin-")
        self.dir = os.path.join(self.scratch.name, "weaver-admin.service.d")

    def tearDown(self):
        self.scratch.cleanup()

    def test_the_text_clears_and_names_the_ceiling(self):
        """systemd adds an ExecStart to a unit's own unless an empty one clears it."""
        self.assertEqual(dropin.text(BINARY, 33554432),
                         dropin.HEAD + "[Service]\nExecStart=\n"
                         f"ExecStart={BINARY} --trace-buffer 33554432\n")
        with self.assertRaises(ValueError):
            dropin.text(BINARY, 33554433)
        with self.assertRaises(ValueError):
            dropin.text("/opt/weaver bin/x", 33554432)

    def test_lay_writes_the_text_at_0644_and_answers_its_sum(self):
        laid = dropin.lay(BINARY, dropin.VALUES[0], self.dir)
        at = dropin.path(self.dir)
        with open(at, "rb") as f:
            data = f.read()
        self.assertEqual(data, dropin.text(BINARY, dropin.VALUES[0]).encode())
        self.assertEqual(laid, dropin.sha256(data))
        self.assertEqual(stat.S_IMODE(os.stat(at).st_mode), 0o644)
        self.assertEqual(os.listdir(self.dir), [dropin.NAME])

    def test_lay_replaces_its_own_and_refuses_another(self):
        """Perturbation: drop the `ours` check and the stranger's file is replaced."""
        dropin.lay(BINARY, dropin.VALUES[0], self.dir)
        dropin.lay(BINARY, dropin.VALUES[1], self.dir)
        at = dropin.path(self.dir)
        with open(at, "wb") as f:
            f.write(b"[Service]\nLimitNOFILE=1\n")
        with self.assertRaises(ValueError):
            dropin.lay(BINARY, dropin.VALUES[2], self.dir)
        with open(at, "rb") as f:
            self.assertEqual(f.read(), b"[Service]\nLimitNOFILE=1\n")

    def test_remove_takes_only_what_was_laid(self):
        """By its sum, a file of another sum is left and named; with no sum, a text
        this module lays is removed and any other left.

        Perturbation: remove without comparing and the stranger's file goes."""
        self.assertFalse(dropin.remove(self.dir))
        laid = dropin.lay(BINARY, dropin.VALUES[0], self.dir)
        with self.assertRaises(ValueError):
            dropin.remove(self.dir, laid="0" * 64)
        self.assertTrue(os.path.exists(dropin.path(self.dir)))
        self.assertTrue(dropin.remove(self.dir, laid=laid))
        self.assertFalse(os.path.exists(self.dir), "the folder it made is left empty")
        dropin.lay(BINARY, dropin.VALUES[2], self.dir)
        self.assertTrue(dropin.remove(self.dir))
        os.makedirs(self.dir)
        for stranger in (b"[Service]\nLimitNOFILE=1\n",
                         dropin.text(BINARY, dropin.VALUES[0]).encode() + b"\n",
                         dropin.text(BINARY, dropin.VALUES[0]).replace(
                             str(dropin.VALUES[0]), "1").encode()):
            with open(dropin.path(self.dir), "wb") as f:
                f.write(stranger)
            with self.assertRaises(ValueError):
                dropin.remove(self.dir)
            self.assertTrue(os.path.exists(dropin.path(self.dir)))

    def test_a_folder_with_another_drop_in_stays(self):
        dropin.lay(BINARY, dropin.VALUES[0], self.dir)
        other = os.path.join(self.dir, "10-other.conf")
        with open(other, "w") as f:
            f.write("[Service]\n")
        self.assertTrue(dropin.remove(self.dir))
        self.assertEqual(os.listdir(self.dir), ["10-other.conf"])

    def test_a_link_is_refused(self):
        os.makedirs(self.dir)
        target = os.path.join(self.scratch.name, "elsewhere")
        with open(target, "w") as f:
            f.write(dropin.text(BINARY, dropin.VALUES[0]))
        os.symlink(target, dropin.path(self.dir))
        with self.assertRaises(ValueError):
            dropin.remove(self.dir)
        with self.assertRaises(ValueError):
            dropin.lay(BINARY, dropin.VALUES[0], self.dir)
        self.assertTrue(os.path.islink(dropin.path(self.dir)))

    def test_the_units_binary_is_read_from_its_execstart(self):
        self.assertEqual(dropin.unit_binary(SHOW), BINARY)
        with self.assertRaises(ValueError):
            dropin.unit_binary("")

    def test_main_answers_0_where_none_or_its_own_stood_and_1_where_another(self):
        saved = dropin.DIR
        dropin.DIR = self.dir
        try:
            def main():
                out, err = io.StringIO(), io.StringIO()
                with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                    return dropin.main(["--remove"]), out.getvalue(), err.getvalue()
            self.assertEqual(main()[:2], (0, "no drop-in of the row's stood\n"))
            dropin.lay(BINARY, dropin.VALUES[1], self.dir)
            self.assertEqual(main()[:2], (0, "removed the row's drop-in\n"))
            os.makedirs(self.dir)
            with open(dropin.path(self.dir), "w") as f:
                f.write("[Service]\n")
            code, _, err = main()
            self.assertEqual(code, 1)
            self.assertIn("is not the drop-in the row laid", err)
        finally:
            dropin.DIR = saved


if __name__ == "__main__":
    unittest.main()
