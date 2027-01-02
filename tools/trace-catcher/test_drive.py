#!/usr/bin/env python3
"""The driver's tests, with no target: its local checks, its plan, and its acting
order with every command answered here, so nothing reaches ssh, scp or sudo.

Run: `python3 tools/trace-catcher/test_drive.py`.
"""

import contextlib
import hashlib
import io
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import unittest.mock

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
            argv += ["--apply", "--target", "op@test", "--key", self.key, "--log", self.log]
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
        argv = drive.ssh("op@test", self.key, "true")
        self.assertIn("StrictHostKeyChecking=yes", argv)
        self.assertIn("BatchMode=yes", argv)
        self.assertEqual(argv[1:3], ["-F", "none"])
        self.assertEqual(drive.scp_to("op@test", self.key, ["/a"], "/b")[3:5],
                         ["-F", "none"])

    def test_a_clean_run_takes_down_the_stand_ins_last(self):
        self.answer()
        code, out, _ = self.main(self.args(apply=True))
        self.assertEqual(code, 0)
        done = [line[3:] for line in out.splitlines() if line.startswith("== ")]
        self.assertEqual(done[-4:], ["remove the row's drop-in", "take the stack down",
                                     "remove the stub SPU", "remove the stand-ins"])
        self.assertTrue(os.path.isfile(os.path.join(self.fixtures, "A01-x.ndjson")))

    def test_the_drop_in_is_removed_first_where_the_rows_ran(self):
        """T13 lays its drop-in inside the rows' step, so a run whose rows ran removes
        it before the stack, by the module's own guard, and reloads systemd; a run
        stopped before the rows removes none. Perturbation: leave the rows' part out
        of what is laid and the clean run removes no drop-in."""
        self.answer()
        code, out, _ = self.main(self.args(apply=True))
        removal = [c[-1] for c in self.calls if "dropin.py" in c[-1]]
        self.assertEqual(len(removal), 1)
        self.assertIn("sudo python3 -I catcher/dropin.py --remove && "
                      "sudo systemctl daemon-reload", removal[0])
        self.calls.clear()
        self.answer(fail=("install-carry.sh",))
        self.main(self.args(apply=True))
        self.assertEqual([c for c in self.calls if "dropin.py" in c[-1]], [])

    def test_a_run_keeps_its_fixtures_outside_the_tree(self):
        """Where none is named, a run's fixtures go to a folder of that run's own,
        outside the repository, and the plan says which. Perturbation: put the default
        back beside `drive.py` and the next live run fills the tree again."""
        argv = self.args(apply=True)
        at = argv.index("--fixtures")
        del argv[at:at + 2]
        self.answer()
        tree = os.path.dirname(os.path.dirname(drive.HERE))
        with unittest.mock.patch.object(drive, "RUN_PARENT", self.scratch.name):
            code, out, err = self.main(argv)
        self.assertEqual(code, 0, err)
        named = [line.removeprefix("fixtures  ") for line in out.splitlines()
                 if line.startswith("fixtures  ")]
        self.assertEqual(len(named), 2, out)
        named = named[1:]
        self.assertEqual(os.path.dirname(named[0]), self.scratch.name)
        self.assertNotEqual(os.path.commonpath([tree, drive.RUN_PARENT]), tree)
        self.assertEqual(os.stat(named[0]).st_mode & 0o777, 0o700)
        self.assertEqual(os.listdir(named[0]), ["A01-x.ndjson"])

    def test_failed_rows_still_bring_their_fixtures_and_take_down(self):
        self.answer(rows=1)
        code, out, _ = self.main(self.args(apply=True))
        self.assertEqual(code, 1)
        self.assertTrue(os.path.isfile(os.path.join(self.fixtures, "A01-x.ndjson")))
        self.assertIn("== remove the stand-ins", out)

    def done(self, out):
        return [line[3:] for line in out.splitlines() if line.startswith("== ")]

    def test_a_failed_install_takes_down_only_what_was_laid(self):
        # The stack counts from its step's start, so a part-made install is taken
        # down; the stub, never begun, is not.
        self.answer(fail=("install-carry.sh",))
        code, out, err = self.main(self.args(apply=True))
        self.assertEqual(code, 1)
        self.assertEqual(self.done(out)[-3:], ["install the carry set",
                                               "take the stack down",
                                               "remove the stand-ins"])
        self.assertNotIn("remove the stub SPU", self.done(out))
        self.assertIn("'install the carry set' failed", err)

    def test_a_failed_stand_in_step_still_removes_the_stand_ins(self):
        # place.sh lays one file at a time, so a step that fails may leave one laid.
        self.answer(fail=("stand-ins/place.sh",))
        code, out, err = self.main(self.args(apply=True))
        self.assertEqual(code, 1)
        self.assertEqual(self.done(out)[-2:], ["place the stand-ins",
                                               "remove the stand-ins"])
        self.assertNotIn("take the stack down", self.done(out))

    def test_a_failed_stub_step_still_removes_the_stub(self):
        # The lay step's own text: the check before it names the stub's place too.
        self.answer(fail=("sha256sum < spu-stub",))
        code, out, _ = self.main(self.args(apply=True))
        self.assertEqual(code, 1)
        self.assertEqual(self.done(out)[-4:], ["lay the stub SPU", "take the stack down",
                                               "remove the stub SPU",
                                               "remove the stand-ins"])

    def test_ssh_and_scp_read_no_user_config_and_reach_only_the_target(self):
        # A local path with a colon would be a host to scp: each is made absolute.
        here = os.getcwd()
        os.chdir(self.scratch.name)
        try:
            os.rename(self.set, os.path.join(self.scratch.name, "h:set"))
            self.answer()
            argv = ["--set", "h:set", "--manifest", self.sha, "--stub", self.stub,
                    "--fixtures", "h:fixtures", "--apply", "--target", "op@test",
                    "--key", "key", "--log", "h:rows.log"]
            code, _, err = self.main(argv)
            self.assertEqual(code, 0, err)
        finally:
            os.chdir(here)
        for call in self.calls:
            self.assertIn(call[0], ("ssh", "scp"))
            at = call.index("-F")
            self.assertEqual(call[at + 1], "none", call)
            if call[0] == "ssh":
                self.assertEqual(call[-2], "op@test")
                continue
            ends = [a for a in call[call.index("StrictHostKeyChecking=yes") + 1:]]
            for end in ends:
                self.assertTrue(end.startswith(("/", "op@test:")), end)
        # The set travels as its tar file, packed beside it, by an absolute path.
        self.assertTrue(any(c[0] == "scp" and c[-1].endswith("/set.tar")
                            and c[-2].startswith(self.scratch.name + os.sep)
                            for c in self.calls), self.calls)

    def test_the_run_folder_is_neutral(self):
        self.answer()
        _, out, _ = self.main(self.args())
        self.assertRegex(out, r"mkdir -m 0700 /var/tmp/ct-run-\d{8}T\d{6}Z")
        self.assertNotIn("~", out)

    def sh(self, text, cwd):
        return subprocess.run(["sh", "-c", text], cwd=cwd, capture_output=True, text=True)

    def test_a_target_that_already_holds_a_part_is_refused_before_any_is_laid(self):
        """A stack, stub or stand-in already standing refuses the run before any part
        is laid, so its take-down removes nothing this run did not lay (CodeRabbit on
        #844). Perturbation: drop the check, and install-carry's refusal of a standing
        stack is followed by the take-down's decommission of that stack."""
        root = os.path.join(self.scratch.name, "root")
        os.makedirs(root)
        step = drive.nothing_stands_step(root)
        self.assertEqual(self.sh(step, root).returncode, 0)
        for place in ("/etc/weaver/stack", "/opt/weaver/lib", drive.STUB,
                      *drive.standins.PLACES.values(), drive.dropin.path()):
            at = os.path.join(root, place.lstrip("/"))
            os.makedirs(os.path.dirname(at), exist_ok=True)
            open(at, "w").close()
            said = self.sh(step, root)
            self.assertEqual(said.returncode, 1, place)
            self.assertIn("stands on the target already", said.stderr)
            os.remove(at)
        self.answer(fail=("stands on the target already",))
        code, out, err = self.main(self.args(apply=True))
        self.assertEqual(code, 1)
        self.assertEqual(self.done(out)[-1], "check nothing the run lays stands")
        names = self.names(out)
        self.assertLess(names.index("check nothing the run lays stands"),
                        names.index("place the stand-ins"))

    def test_a_copy_back_that_fails_still_takes_down(self):
        """A local error bringing the fixtures back still takes down what was laid
        (CodeRabbit on #844). Perturbation: copy back outside the guard, and the
        error escapes with the stack, the stub and the stand-ins standing."""
        os.makedirs(os.path.join(self.fixtures, "A01-x.ndjson"))
        self.answer()
        code, out, err = self.main(self.args(apply=True))
        self.assertEqual(code, 1)
        self.assertEqual(self.done(out)[-3:], ["take the stack down", "remove the stub SPU",
                                               "remove the stand-ins"])
        self.assertIn("the fixtures could not be brought back", err)

    def test_a_take_down_step_that_cannot_start_leaves_the_others_running(self):
        self.answer()
        answered = drive.execute

        def run(argv):
            if "decommission.sh" in argv[-1]:
                raise FileNotFoundError("ssh")
            return answered(argv)
        drive.execute = run
        code, out, err = self.main(self.args(apply=True))
        self.assertEqual(code, 1)
        self.assertEqual(self.done(out)[-2:], ["remove the stub SPU", "remove the stand-ins"])
        self.assertIn("'take the stack down' failed", err)

    def test_a_plan_beside_a_set_folder_it_cannot_write_in(self):
        """A plan makes no folder beside the set, and a run that cannot is refused,
        not raised (CodeRabbit on #844)."""
        ro = os.path.join(self.scratch.name, "ro")
        os.makedirs(os.path.join(ro, "set"))
        shutil.copyfile(os.path.join(self.set, "MANIFEST"), os.path.join(ro, "set", "MANIFEST"))
        self.set = os.path.join(ro, "set")
        self.answer()
        os.chmod(ro, 0o555)
        try:
            code, _, err = self.main(self.args())
            self.assertEqual((code, err), (0, ""))
            if os.geteuid() != 0:
                code, _, err = self.main(self.args(apply=True))
                self.assertEqual(code, 1)
                self.assertIn("the set could not be packed", err)
                self.assertEqual(self.calls, [])
        finally:
            os.chmod(ro, 0o755)

    def test_an_account_the_run_writes_itself_is_refused(self):
        self.answer()
        argv = [a.replace("op@test", "ct@test") for a in self.args(apply=True)]
        code, _, err = self.main(argv)
        self.assertEqual(code, 1)
        self.assertIn("a word the run itself writes", err)

    def test_the_set_is_judged_on_the_target_before_anything_is_placed(self):
        run = os.path.join(self.scratch.name, "run")
        os.makedirs(os.path.join(run, "set"))
        with open(os.path.join(run, "set", "MANIFEST"), "w") as f:
            f.write("a carry set's manifest\n")
        with open(os.path.join(run, "BUNDLE.sha256"), "w") as f:
            f.write(f"{self.sha}  set/MANIFEST\n")
        self.assertEqual(self.sh(drive.check_step(self.sha), run).returncode, 0)
        # A set whose manifest is not the one named is refused, though the bundle
        # passes.
        said = self.sh(drive.check_step("0" * 64), run)
        self.assertEqual(said.returncode, 1)
        self.assertIn("not the one --manifest names", said.stderr)
        self.answer()
        _, out, _ = self.main(self.args())
        names = self.names(out)
        self.assertLess(names.index("check the bundle and the set"),
                        names.index("place the stand-ins"))

    def test_the_agents_names_pass_create_agents_own_rule(self):
        """The driver makes its two agents with the installed create-agent.sh, whose
        name rule is stricter than the service's: letters and digits, no `-` (the
        first live session refused `ct-a1`, 2026-12-19). The rule is read from the
        script itself. Perturbation: name an agent `ct-a1` and this fails."""
        script = os.path.join(HERE, os.pardir, os.pardir, "deploy", "create-agent.sh")
        with open(script) as f:
            found = re.findall(r'\[\[ "\$NAME" =~ (\S+) \]\]', f.read())
        self.assertEqual(len(found), 1, found)
        for name in drive.AGENTS:
            self.assertRegex(name, found[0])

    def test_the_set_travels_with_its_links(self):
        """`scp -r` follows a link and writes the file it names, so a set copied that
        way reaches the target with its library links as files, and the set's own
        install refuses it (the first live session, 2026-12-19). The set travels as
        one tar file instead, unpacked by the target's tar. Perturbation: pack it
        with `dereference=True` and the link arrives as a file."""
        lib = os.path.join(self.set, "lib")
        os.makedirs(lib)
        with open(os.path.join(lib, "libx.so.1.2"), "w") as f:
            f.write("the library\n")
        os.chmod(os.path.join(lib, "libx.so.1.2"), 0o755)
        os.symlink("libx.so.1.2", os.path.join(lib, "libx.so.1"))
        run = os.path.join(self.scratch.name, "run")
        os.makedirs(run)
        drive.set_archive(self.set, os.path.join(run, "set.tar"))
        said = self.sh(drive.unpack_step(), run)
        self.assertEqual(said.returncode, 0, said.stderr)
        link = os.path.join(run, "set", "lib", "libx.so.1")
        self.assertTrue(os.path.islink(link))
        self.assertEqual(os.readlink(link), "libx.so.1.2")
        self.assertEqual(os.stat(os.path.join(run, "set", "lib", "libx.so.1.2")).st_mode & 0o777,
                         0o755)
        with open(os.path.join(run, "set", "MANIFEST")) as f:
            self.assertEqual(f.read(), "a carry set's manifest\n")
        self.assertFalse(os.path.exists(os.path.join(run, "set.tar")))

    def test_the_set_is_copied_as_its_tar_and_unpacked_before_its_check(self):
        self.answer()
        _, out, _ = self.main(self.args())
        names = self.names(out)
        self.assertLess(names.index("copy the set"), names.index("unpack the set"))
        self.assertLess(names.index("unpack the set"), names.index("check the bundle and the set"))
        # The plan packs nothing: no tar file stands beside the set.
        self.assertEqual(sorted(os.listdir(self.scratch.name)),
                         sorted(["set", "weaver-spu-stub", "key"]))
        self.answer()
        packed = []

        def run(argv, inner=drive.execute):
            if argv[0] == "scp" and argv[-1].endswith("/set.tar"):
                packed.append((argv[-2], os.path.isfile(argv[-2])))
            return inner(argv)
        drive.execute = run
        code, _, err = self.main(self.args(apply=True))
        self.assertEqual(code, 0, err)
        self.assertEqual(len(packed), 1)
        source, stood = packed[0]
        self.assertTrue(source.endswith(os.sep + "set.tar") and stood, packed)
        # The tar file goes with the run.
        self.assertFalse(os.path.exists(source))

    def test_the_stub_is_laid_on_an_empty_place_and_removed_only_where_its_own(self):
        run = os.path.join(self.scratch.name, "run")
        os.makedirs(run)
        with open(os.path.join(run, "spu-stub"), "w") as f:
            f.write("the stub\n")
        sha = hashlib.sha256(b"the stub\n").hexdigest()
        stub = os.path.join(self.scratch.name, "libexec", "weaver-ct", "weaver-spu-stub")
        lay = drive.lay_stub_step(sha, stub, owner="")
        remove = drive.remove_stub_step(sha, stub)
        self.assertEqual(self.sh(lay, run).returncode, 0)
        # A second lay finds the file standing and changes nothing.
        said = self.sh(lay, run)
        self.assertEqual(said.returncode, 1)
        self.assertIn("stands", said.stderr)
        # A file that is not the stub laid is left, and named.
        with open(stub, "a") as f:
            f.write("changed\n")
        said = self.sh(remove, run)
        self.assertEqual(said.returncode, 1)
        self.assertTrue(os.path.isfile(stub))
        os.remove(stub)
        self.assertEqual(self.sh(lay, run).returncode, 0)
        self.assertEqual(self.sh(remove, run).returncode, 0)
        self.assertFalse(os.path.lexists(os.path.dirname(stub)))
        # Nothing there is no fault.
        self.assertEqual(self.sh(remove, run).returncode, 0)
        # A staged file that is not the one hashed is not laid.
        with open(os.path.join(run, "spu-stub"), "a") as f:
            f.write("changed\n")
        self.assertEqual(self.sh(lay, run).returncode, 1)
        self.assertFalse(os.path.lexists(stub))

    def test_what_comes_back_names_no_account_host_or_address(self):
        run = os.path.join(self.scratch.name, "run")
        os.makedirs(os.path.join(run, "fixtures"))
        with open(os.path.join(run, "rows.log"), "w") as f:
            f.write("ok A01\n")
        with open(os.path.join(run, "fixtures", "A01-x.ndjson"), "w") as f:
            f.write("{}\n")
        self.assertEqual(self.sh(drive.CLEAN, run).returncode, 0)
        me = subprocess.run(["id", "-un"], capture_output=True, text=True).stdout.strip()
        home = os.path.expanduser("~")
        host = subprocess.run(["hostname"], capture_output=True, text=True).stdout.strip()
        for where, word in (("rows.log", f'File "{home}/x.py"'),
                            ("fixtures/A01-x.ndjson", me), ("rows.log", host)):
            with open(os.path.join(run, where), "a") as f:
                f.write(word + "\n")
            said = self.sh(drive.CLEAN, run)
            self.assertEqual(said.returncode, 1, where)
            self.assertNotIn(word, said.stderr)
            with open(os.path.join(run, where), "w") as f:
                f.write("{}\n")
        # Each word matches whole (CodeRabbit on #844): an account `ct` is no match
        # inside `connect`. Perturbation: match substrings, and this refuses.
        fake = os.path.join(self.scratch.name, "fake-bin")
        os.makedirs(fake)
        for name, text in (("id", "echo ct"), ("hostname", "echo h-one")):
            with open(os.path.join(fake, name), "w") as f:
                f.write(f"#!/bin/sh\n{text}\n")
            os.chmod(os.path.join(fake, name), 0o755)
        with open(os.path.join(run, "fixtures", "A01-x.ndjson"), "w") as f:
            f.write('{"step":"connect"}\n')
        said = subprocess.run(["sh", "-c", drive.CLEAN], cwd=run, capture_output=True,
                              text=True, env={**os.environ, "PATH": fake + ":/usr/bin:/bin",
                                              "HOME": "/nonexistent-home"})
        self.assertEqual(said.returncode, 0, said.stderr)
        self.answer()
        _, out, _ = self.main(self.args())
        names = self.names(out)
        self.assertEqual(names.index("check what comes back") + 1,
                         names.index("bring the fixtures back"))



class Bundle(unittest.TestCase):
    """What the bundle carries, staged with the stand-ins' build answered here."""

    def test_the_bundle_carries_every_module_and_the_echo_loop_by_its_sum(self):
        """The loaded rows lay the harness's echo wires through `install_loop`, so the
        bundle carries them byte for byte, named in `BUNDLE.sha256` and so judged on
        the target. Perturbation: drop the loop's copy from `stage`, and this fails."""
        import standins
        with tempfile.TemporaryDirectory(prefix="ct-stage-") as d:
            stub = os.path.join(d, "stub")
            with open(stub, "w") as f:
                f.write("#!/bin/sh\n")
            stage = os.path.join(d, "stage")
            os.makedirs(stage)

            def build(where):
                os.makedirs(where)
                return {name: "0" * 64 for name in standins.PLACES}
            real, standins.build = standins.build, build
            try:
                drive.stage(stage, stub)
            finally:
                standins.build = real
            with open(os.path.join(stage, "BUNDLE.sha256")) as f:
                named = dict(reversed(line.rstrip("\n").split("  ", 1)) for line in f)
            for name in drive.CATCHER:
                self.assertIn(f"catcher/{name}", named)
            for name in ("rows_loaded.py", "turns.py", "pump.py", "rows_buffer.py",
                         "rows_restart.py", "dropin.py"):
                self.assertIn(name, drive.CATCHER)
            with open(drive.LOOP_SOURCE, "rb") as f:
                loop = f.read()
            with open(os.path.join(stage, "catcher", drive.LOOP_AS), "rb") as f:
                self.assertEqual(f.read(), loop)
            self.assertEqual(named[f"catcher/{drive.LOOP_AS}"],
                             hashlib.sha256(loop).hexdigest())
            self.assertIn(b"def on_turn(board, text):", loop)


if __name__ == "__main__":
    unittest.main()
