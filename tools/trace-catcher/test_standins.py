#!/usr/bin/env python3
"""The stand-ins' own tests, with no service and no root: the library carries the
soname alone and defines nothing, it builds the same bytes twice, a binary shaped like
the carried SPU (it needs `libcuda.so.1`, imports a driver symbol and binds now)
resolves under `ldd` against it as `install-carry.sh` reads it, the script prints its
line and names no driver, and the place and remove steps act under a scratch root as
the bounds say.

Needs `gcc`, `readelf` and `ldd`, as the machine that builds the set has them.
Run: `python3 tools/trace-catcher/test_standins.py`.
"""

import os
import re
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import standins  # noqa: E402

# decommission.sh's reading of a driver version from nvidia-smi's line.
DRIVER = re.compile(r", [0-9]+(\.[0-9]+)+$")
SPU_SHAPED = "int cuInit(unsigned int);\nint main(void) { return cuInit(0); }\n"


def run(*argv, **kw):
    return subprocess.run(argv, capture_output=True, text=True, **kw)


class Built(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.scratch = tempfile.TemporaryDirectory(prefix="ct-standins-")
        cls.dir = cls.scratch.name
        cls.sums = standins.build(os.path.join(cls.dir, "a"))
        cls.lib = os.path.join(cls.dir, "a", "libcuda.so.1")

    @classmethod
    def tearDownClass(cls):
        cls.scratch.cleanup()

    def test_the_soname_alone_and_no_symbol_defined(self):
        dyn = run("readelf", "-d", self.lib).stdout
        self.assertIn("Library soname: [libcuda.so.1]", dyn)
        syms = run("readelf", "--dyn-syms", "-W", self.lib).stdout
        defined = [line.split()[-1] for line in syms.splitlines()
                   if re.match(r"\s*\d+:", line) and " UND " not in line
                   and line.split()[-1].startswith("cu")]
        self.assertEqual(defined, [])

    def test_two_builds_are_the_same_bytes(self):
        again = standins.build(os.path.join(self.dir, "b"))
        self.assertEqual(again, self.sums)

    def test_a_binary_shaped_like_the_spu_resolves_against_it(self):
        src = os.path.join(self.dir, "spu.c")
        with open(src, "w") as f:
            f.write(SPU_SHAPED)
        spu = os.path.join(self.dir, "spu")
        built = run("gcc", "-o", spu, src, "-L" + os.path.dirname(self.lib), "-l:libcuda.so.1",
                    "-Wl,-z,now", "-Wl,--unresolved-symbols=ignore-all", "-Wl,--no-as-needed")
        self.assertEqual(built.returncode, 0, built.stderr)
        self.assertIn("libcuda.so.1", run("readelf", "-d", spu).stdout)
        env = {k: v for k, v in os.environ.items()
               if k not in ("LD_PRELOAD", "LD_AUDIT", "GLIBC_TUNABLES")}
        env["LD_LIBRARY_PATH"] = os.path.dirname(self.lib)
        said = run("ldd", spu, env=env)
        self.assertEqual(said.returncode, 0, said.stderr)
        self.assertNotIn("not found", said.stdout + said.stderr)
        self.assertIn("libcuda.so.1 => " + self.lib, said.stdout)
        # Without the stand-in, the same reading names it not found, as on the test
        # machine.
        env["LD_LIBRARY_PATH"] = self.dir
        self.assertIn("libcuda.so.1 => not found", run("ldd", spu, env=env).stdout)

    def test_the_script_names_no_driver(self):
        smi = os.path.join(self.dir, "a", "nvidia-smi")
        said = run(smi, "--query-gpu=name,driver_version", "--format=csv,noheader")
        self.assertEqual(said.returncode, 9)
        self.assertEqual(said.stdout.count("\n"), 1)
        self.assertIn("stand-in", said.stdout)
        self.assertIsNone(DRIVER.search(said.stdout.strip()))


class Steps(unittest.TestCase):
    def setUp(self):
        self.scratch = tempfile.TemporaryDirectory(prefix="ct-standins-")
        self.src = os.path.join(self.scratch.name, "src")
        self.root = os.path.join(self.scratch.name, "root")
        self.sums = standins.build(self.src)
        for target in (*standins.PLACES.values(), standins.DRIVER_FOLDER):
            os.makedirs(os.path.join(self.root, os.path.dirname(target).lstrip("/")),
                        exist_ok=True)

    def tearDown(self):
        self.scratch.cleanup()

    def sh(self, text):
        return run("sh", "-c", text)

    def target(self, name):
        return os.path.join(self.root, standins.PLACES[name].lstrip("/"))

    def test_place_then_remove(self):
        placed = self.sh(standins.place_step(self.sums, self.src, self.root))
        self.assertEqual(placed.returncode, 0, placed.stderr)
        for name, mode in (("libcuda.so.1", 0o644), ("nvidia-smi", 0o755)):
            self.assertEqual(standins.sha256(self.target(name)), self.sums[name])
            self.assertEqual(os.stat(self.target(name)).st_mode & 0o777, mode)
        removed = self.sh(standins.remove_step(self.sums, self.root))
        self.assertEqual(removed.returncode, 0, removed.stderr)
        for name in standins.PLACES:
            self.assertFalse(os.path.lexists(self.target(name)))

    def test_the_drivers_folder_is_laid_with_one_card_and_removed_as_laid(self):
        folder = os.path.join(self.root, standins.DRIVER_FOLDER.lstrip("/"))
        self.assertEqual(self.sh(standins.place_step(self.sums, self.src, self.root)).returncode, 0)
        self.assertTrue(os.path.isfile(os.path.join(folder, "version")))
        self.assertEqual(os.listdir(os.path.join(folder, "gpus")), ["0"])
        self.assertEqual(os.stat(folder).st_mode & 0o022, 0)
        self.assertEqual(self.sh(standins.remove_step(self.sums, self.root)).returncode, 0)
        self.assertFalse(os.path.lexists(folder))

    def test_a_version_changed_since_is_left_and_fails(self):
        """Perturbation: remove `version` without reading it, and it is gone."""
        folder = os.path.join(self.root, standins.DRIVER_FOLDER.lstrip("/"))
        version = os.path.join(folder, "version")
        self.assertEqual(self.sh(standins.place_step(self.sums, self.src, self.root)).returncode, 0)
        for text in ("a real driver\n", "stand-in\n\n"):
            with open(version, "w") as f:
                f.write(text)
            removed = self.sh(standins.remove_step(self.sums, self.root))
            self.assertEqual(removed.returncode, 1)
            self.assertIn("holds more than was placed", removed.stderr)
            with open(version) as f:
                self.assertEqual(f.read(), text)
        os.remove(version)
        os.symlink("elsewhere", version)
        self.assertEqual(self.sh(standins.remove_step(self.sums, self.root)).returncode, 1)
        self.assertTrue(os.path.islink(version))

    def test_place_lays_nothing_where_the_drivers_folder_stands(self):
        folder = os.path.join(self.root, standins.DRIVER_FOLDER.lstrip("/"))
        os.makedirs(folder)
        self.assertEqual(self.sh(standins.place_step(self.sums, self.src, self.root)).returncode, 1)
        for name in standins.PLACES:
            self.assertFalse(os.path.lexists(self.target(name)), name)

    def test_place_refuses_where_a_file_stands(self):
        with open(self.target("libcuda.so.1"), "w") as f:
            f.write("a real driver")
        placed = self.sh(standins.place_step(self.sums, self.src, self.root))
        self.assertNotEqual(placed.returncode, 0)
        self.assertIn("already", placed.stderr)
        with open(self.target("libcuda.so.1")) as f:
            self.assertEqual(f.read(), "a real driver")

    def test_place_lays_nothing_where_the_second_place_stands(self):
        # A file at the second place refuses the step before the first stand-in is
        # laid, so no stand-in is left where the remove step would not run.
        last = list(standins.PLACES)[-1]
        with open(self.target(last), "w") as f:
            f.write("a real one\n")
        placed = self.sh(standins.place_step(self.sums, self.src, self.root))
        self.assertEqual(placed.returncode, 1)
        for name in standins.PLACES:
            if name != last:
                self.assertFalse(os.path.lexists(self.target(name)), name)
        with open(self.target(last)) as f:
            self.assertEqual(f.read(), "a real one\n")

    def test_measured_hashes_the_files_at_their_places(self):
        self.assertEqual(standins.measured(self.root), {})
        placed = self.sh(standins.place_step(self.sums, self.src, self.root))
        self.assertEqual(placed.returncode, 0, placed.stderr)
        self.assertEqual(standins.measured(self.root), self.sums)
        with open(self.target("nvidia-smi"), "a") as f:
            f.write("changed\n")
        self.assertNotEqual(standins.measured(self.root)["nvidia-smi"],
                            self.sums["nvidia-smi"])

    def test_place_refuses_a_stand_in_not_the_one_built(self):
        with open(os.path.join(self.src, "nvidia-smi"), "a") as f:
            f.write("# changed\n")
        placed = self.sh(standins.place_step(self.sums, self.src, self.root))
        self.assertNotEqual(placed.returncode, 0)
        self.assertIn("not the one built", placed.stderr)

    def test_remove_leaves_a_file_changed_since(self):
        self.assertEqual(self.sh(standins.place_step(self.sums, self.src, self.root)).returncode, 0)
        with open(self.target("nvidia-smi"), "a") as f:
            f.write("# changed\n")
        removed = self.sh(standins.remove_step(self.sums, self.root))
        self.assertNotEqual(removed.returncode, 0)
        self.assertTrue(os.path.exists(self.target("nvidia-smi")))
        self.assertFalse(os.path.exists(self.target("libcuda.so.1")))


if __name__ == "__main__":
    unittest.main()
