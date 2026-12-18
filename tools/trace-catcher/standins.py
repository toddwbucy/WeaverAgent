#!/usr/bin/env python3
"""The stand-in files a test machine with no NVIDIA driver needs, on the
Planner's bounds of 2026-12-18.

The carried weaver-spu is linked against the driver's `libcuda.so.1`, and
`install-carry.sh` refuses a set whose SPU does not resolve (`ldd`), and a deploy copy
that names a program the machine lacks (`nvidia-smi` among them). The test machine has
neither. So:

- `stand-ins/libcuda.c` builds a shared object that defines nothing and carries the
  soname `libcuda.so.1`. Plain `ldd` resolves libraries and binds no symbol, so the
  soname alone answers it. The SPU is placed but never run: each test agent names the
  stub SPU, so nothing calls into the stand-in.
- `stand-ins/nvidia-smi` prints one fixed line, names no driver version, and exits 9.

Neither is ever part of a carry set. The driver's `place` step lays each one where the
checks look (the loader's default directory, and a directory on `PATH`). It refuses
where a file already stands there, so a real driver is never overwritten. Its `remove`
step takes away only the files whose sha256 is the one placed. Each run's fixture
header names them with their sha256.

Standard library alone. The build needs `gcc`, on the machine that builds the set.
"""

import hashlib
import os
import shlex
import shutil
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
SOURCES = os.path.join(HERE, "stand-ins")

# Each stand-in's name, and where the test machine's checks look for it.
PLACES = {
    "libcuda.so.1": "/usr/lib64/libcuda.so.1",
    "nvidia-smi": "/usr/local/bin/nvidia-smi",
}
MODES = {"libcuda.so.1": "0644", "nvidia-smi": "0755"}
GCC = ["gcc", "-shared", "-fPIC", "-O0", "-Wl,-soname,libcuda.so.1", "-Wl,--build-id=none"]


def sha256(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def build(out):
    """Build the stand-ins into the directory `out`; answer {name: sha256}."""
    os.makedirs(out, exist_ok=True)
    lib = os.path.join(out, "libcuda.so.1")
    # The source is named relative to its own directory, so no build path enters
    # the object.
    subprocess.run(GCC + ["-o", lib, "libcuda.c"], cwd=SOURCES, check=True)
    smi = os.path.join(out, "nvidia-smi")
    shutil.copyfile(os.path.join(SOURCES, "nvidia-smi"), smi)
    os.chmod(smi, 0o755)
    return {name: sha256(os.path.join(out, name)) for name in PLACES}


def place_step(sums, src, root="/"):
    """The shell text that lays each stand-in from the directory `src` where the checks
    look, under `root`, refusing where a file stands there already."""
    lines = ["set -eu"]
    for name, target in PLACES.items():
        dest = os.path.join(root, target.lstrip("/"))
        q, s = shlex.quote(dest), shlex.quote(os.path.join(src, name))
        lines += [
            f"if [ -e {q} ] || [ -L {q} ]; then",
            f"  echo 'a file stands at {target} already: the stand-in is not placed' >&2",
            "  exit 1",
            "fi",
            f"[ \"$(sha256sum < {s} | cut -d' ' -f1)\" = {sums[name]} ] "
            f"|| {{ echo 'the {name} stand-in is not the one built' >&2; exit 1; }}",
            f"install -m {MODES[name]} {s} {q}",
        ]
    return "\n".join(lines) + "\n"


def remove_step(sums, root="/"):
    """The shell text that removes each stand-in under `root`, where it is still the
    file placed; a file changed since is left and named."""
    lines = ["set -u", "rc=0"]
    for name, target in PLACES.items():
        dest = os.path.join(root, target.lstrip("/"))
        q = shlex.quote(dest)
        lines += [
            f"if [ -f {q} ] && [ ! -L {q} ]; then",
            f"  if [ \"$(sha256sum < {q} | cut -d' ' -f1)\" = {sums[name]} ]; then rm -f {q};",
            f"  else echo 'the file at {target} is not the stand-in placed: left' >&2; rc=1; fi",
            "fi",
        ]
    lines.append("exit $rc")
    return "\n".join(lines) + "\n"
