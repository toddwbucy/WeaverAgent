#!/usr/bin/env python3
"""T13's drop-in on the service's unit: its ExecStart names `--trace-buffer`, the
service's ceiling (`weaver-admin-operator-contract` section 8.5.2, `weaver-admin-Spec`
section 1). Standard library alone.

- **What it lays is one text of three** (`text`): the unit's own binary, read from
  systemd before anything is laid (`unit_binary`), with one of the row's values. It is
  laid at `DIR/NAME`, and refused where a file of another text stands there.
- **What it removes is only what it laid**: the file's sha256 is the one laid, or, for
  the take-down, which knows no sha256, its text is one this module lays. Any other
  file is left and named.

The take-down runs it as root: `python3 -I dropin.py --remove`. It exits 0 where it
removed the drop-in or none stood, and 1 where it left one.
"""

import argparse
import hashlib
import os
import re
import subprocess
import sys

UNIT = "weaver-admin.service"
DIR = "/etc/systemd/system/weaver-admin.service.d"
NAME = "ct-trace-buffer.conf"
# The row's three ceilings: above the default, the floor, and the most.
VALUES = (268435456, 33554432, 1073741824)
HEAD = "# Laid by the contract test's row T13, and removed by it.\n"
SHAPE = re.compile(r"\A" + re.escape(HEAD) + r"\[Service\]\nExecStart=\n"
                   r"ExecStart=(/[A-Za-z0-9/._-]+) --trace-buffer ([0-9]+)\n\Z")


def text(binary, value):
    """The drop-in's text, naming the service's binary and the ceiling."""
    if value not in VALUES:
        raise ValueError(f"{value} is not one of the row's ceilings")
    if not re.fullmatch(r"/[A-Za-z0-9/._-]+", binary):
        raise ValueError(f"{binary!r} is no path the drop-in names unquoted")
    return f"{HEAD}[Service]\nExecStart=\nExecStart={binary} --trace-buffer {value}\n"


def ours(data):
    """True where `data` is a text this module lays."""
    try:
        decoded = data.decode("ascii")
    except UnicodeDecodeError:
        return False
    match = SHAPE.match(decoded)
    if match is None or int(match.group(2)) not in VALUES:
        return False
    return text(match.group(1), int(match.group(2))) == decoded


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def path(directory=None):
    return os.path.join(directory or DIR, NAME)


def read(at):
    """The file's bytes, or None where nothing stands there. A link is refused."""
    if os.path.islink(at):
        raise ValueError(f"{at} is a link: left")
    try:
        with open(at, "rb") as f:
            return f.read()
    except FileNotFoundError:
        return None


def lay(binary, value, directory=None):
    """Lay the drop-in for `value`: answers the sha256 laid. Refused where a file that
    this module does not lay stands at the place."""
    at = path(directory)
    standing = read(at)
    if standing is not None and not ours(standing):
        raise ValueError(f"{at} stands and is not the row's: nothing laid")
    data = text(binary, value).encode("ascii")
    os.makedirs(os.path.dirname(at), mode=0o755, exist_ok=True)
    temporary = at + ".ct-new"
    with open(temporary, "wb") as f:
        f.write(data)
    os.chmod(temporary, 0o644)
    os.replace(temporary, at)
    return sha256(data)


def remove(directory=None, laid=None):
    """Remove the drop-in where it is the one laid (`laid`, its sha256) or, with no
    sha256 named, where its text is one this module lays. Answers True where it removed
    one and False where none stood; raises ValueError where it left a file."""
    at = path(directory)
    standing = read(at)
    if standing is None:
        return False
    if (sha256(standing) != laid) if laid is not None else not ours(standing):
        raise ValueError(f"{at} is not the drop-in the row laid: left")
    os.unlink(at)
    try:
        os.rmdir(os.path.dirname(at))
    except OSError:
        pass
    return True


def unit_binary(show=None):
    """The binary the unit's ExecStart runs, as systemd reads it now."""
    out = show if show is not None else subprocess.run(
        ["systemctl", "show", "-p", "ExecStart", "--value", UNIT],
        capture_output=True, text=True, timeout=30, check=True).stdout
    match = re.search(r"\bpath=(/\S+)", out)
    if match is None:
        raise ValueError(f"the unit's ExecStart names no path: {out[:200]!r}")
    return match.group(1)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--remove", action="store_true", required=True)
    parser.parse_args(argv)
    try:
        removed = remove()
    except ValueError as err:
        print(err, file=sys.stderr)
        return 1
    print("removed the row's drop-in" if removed else "no drop-in of the row's stood")
    return 0


if __name__ == "__main__":
    sys.exit(main())
