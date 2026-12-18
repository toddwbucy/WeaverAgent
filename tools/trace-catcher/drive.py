#!/usr/bin/env python3
"""The contract test's driver: lays a carry set on a throwaway test machine, runs the
live rows there and brings their fixtures back. It plans by default and acts only with
`--apply`.

Standard library alone. It runs where the carry set was built, as the operator, and
reaches the test machine by ssh alone: the target is named by `--target` or
`CT_TARGET` (`user@host`), and its key by `--key` or `CT_SSH_KEY`. Neither is ever
written into this repository. ssh is run with `StrictHostKeyChecking=yes`, so the
target's host key must already be known, checked by hand at the first connect.

The steps, in order, each named for what it does:

1. **judge the set**: the carry set's `MANIFEST` has the sha256 named by `--manifest`,
   and the stub SPU (`tools/spu-stub`, built with `cargo build --release --locked`)
   stands.
2. **build the stand-ins** (`standins.py`) and **stage the bundle**: the stand-ins,
   their sums, the stub SPU and the catcher's modules, every file named with its
   sha256 in `BUNDLE.sha256`. The carry set travels beside it, judged by its own
   manifest at the install.
3. **make the run's folder** on the target, `ct-run-<UTC time>` in its user's home,
   refused where it stands, and **copy the bundle and the set** into it.
4. **check the bundle** there against `BUNDLE.sha256`.
5. **place the stand-ins**: root lays them where the install's checks look, refusing
   where a file stands.
6. **install the carry set** with the set's own `install-carry.sh`.
7. **lay the stub SPU** as root's, outside the prefix, and **make the agents** `ct-a1`
   and `ct-a2` with the installed `create-agent.sh`, naming the stub as their SPU and
   a placeholder model no row reads.
8. **run the rows** (`live.py`, as root), their console kept as `rows.log`.
9. **bring the fixtures back** into `--fixtures`, and the console into `--log`.
10. **take down**, unless `--keep`: the stack by the set's own `decommission.sh`
    (archive, then purge), the stub SPU, and **the stand-ins last**. The run's folder,
    with the archive and the console, stays for the machine's rollback.

A step that fails stops the run, and the take-down still removes what this run laid.
"""

import argparse
import hashlib
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import standins  # noqa: E402

CATCHER = ("feed.py", "fixture.py", "wire.py", "live.py", "rows_service.py",
           "rows_inject.py")
TARGET = re.compile(r"\A[a-z_][a-z0-9_-]{0,31}@[A-Za-z0-9.:-]{1,253}\Z")
SHA = re.compile(r"\A[0-9a-f]{64}\Z")
PREFIX = "/opt/weaver"
STUB_DIR = "/usr/local/libexec/weaver-ct"
STUB = STUB_DIR + "/weaver-spu-stub"
AGENTS = ("ct-a1", "ct-a2")
# A placeholder model binding: no row of this child loads, and a load names no model
# file the stub reads.
PLACEHOLDER = PREFIX + "/models/ct-placeholder.gguf"
PLACEHOLDER_SHA = hashlib.sha256(b"").hexdigest()


def execute(argv):
    """Run one step's command; the tests answer it in its place."""
    return subprocess.run(argv)


def ssh_base(target, key):
    return ["-i", key, "-o", "BatchMode=yes", "-o", "IdentitiesOnly=yes",
            "-o", "StrictHostKeyChecking=yes"]


def ssh(target, key, command):
    return ["ssh", *ssh_base(target, key), target, command]


def scp_to(target, key, sources, dest):
    return ["scp", "-r", "-q", *ssh_base(target, key), *sources, f"{target}:{dest}"]


def scp_from(target, key, source, dest):
    return ["scp", "-r", "-q", *ssh_base(target, key), f"{target}:{source}", dest]


def sha256(path):
    return standins.sha256(path)


def judge(args):
    """The local checks: answers the reasons a run would be refused, none where clean."""
    reasons = []
    manifest = os.path.join(args.set, "MANIFEST")
    if not os.path.isfile(manifest):
        reasons.append(f"the set has no MANIFEST: {args.set}")
    elif sha256(manifest) != args.manifest:
        reasons.append("the set's MANIFEST is not the one --manifest names")
    if not SHA.match(args.manifest or ""):
        reasons.append("--manifest is not 64 lowercase hex digits")
    if not (os.path.isfile(args.stub) and os.access(args.stub, os.X_OK)):
        reasons.append(f"no stub SPU built at {args.stub}")
    if shutil.which("gcc") is None:
        reasons.append("no gcc to build the stand-ins")
    if args.apply:
        if not args.target:
            reasons.append("no target: name it with --target or CT_TARGET")
        elif not TARGET.match(args.target):
            reasons.append("the target is not user@host")
        if not args.key:
            reasons.append("no key: name it with --key or CT_SSH_KEY")
        elif not os.path.isfile(args.key):
            reasons.append("the key named is not a file")
        if not args.log:
            reasons.append("no --log for the rows' console")
    return reasons


def stage(stage_dir, stub):
    """Build the stand-ins and stage the bundle; answers the stand-ins' sums."""
    sums = standins.build(os.path.join(stage_dir, "stand-ins"))
    with open(os.path.join(stage_dir, "stand-ins", "SUMS.json"), "w") as f:
        json.dump(sums, f, sort_keys=True)
    for name, text in scripts(sums).items():
        with open(os.path.join(stage_dir, "stand-ins", name), "w") as f:
            f.write(text)
    os.makedirs(os.path.join(stage_dir, "catcher"))
    for name in CATCHER:
        shutil.copyfile(os.path.join(HERE, name), os.path.join(stage_dir, "catcher", name))
    shutil.copyfile(stub, os.path.join(stage_dir, "spu-stub"))
    os.chmod(os.path.join(stage_dir, "spu-stub"), 0o755)
    lines = []
    for top, _, files in sorted(os.walk(stage_dir)):
        for name in sorted(files):
            path = os.path.join(top, name)
            if name != "BUNDLE.sha256":
                lines.append(f"{sha256(path)}  {os.path.relpath(path, stage_dir)}\n")
    with open(os.path.join(stage_dir, "BUNDLE.sha256"), "w") as f:
        f.writelines(lines)
    return sums


def scripts(sums):
    """The stand-ins' place and remove steps, as the scripts the bundle carries."""
    return {"place.sh": standins.place_step(sums, "stand-ins"),
            "remove.sh": standins.remove_step(sums)}


def steps(args, run, sums):
    """The run's steps after staging: (name, part, argv). `part` is "lay", "rows",
    "back" or a take-down part, so a failure runs the take-down of what was laid."""
    t, k = args.target or "<target>", args.key or "<key>"
    q = shlex.quote
    agents = [
        f"{PREFIX}/deploy/create-agent.sh {a} --artifact {PLACEHOLDER} "
        f"--sha256 {PLACEHOLDER_SHA} --file-type bf16 --spu {STUB} --apply"
        for a in AGENTS]
    ids = " ".join(q(i) for i in args.ids)
    rows = (f"set -o pipefail; cd {run} && sudo python3 -I catcher/live.py --out fixtures "
            f"--stand-ins stand-ins/SUMS.json {ids} 2>&1 | tee rows.log")
    return [
        ("make the run's folder", "lay", ssh(t, k, f"mkdir {run}")),
        ("copy the bundle", "lay", scp_to(t, k, [os.path.join(args.stage, x)
                                                for x in sorted(os.listdir(args.stage))]
                                          if os.path.isdir(args.stage) else ["<bundle>"],
                                          run + "/")),
        ("copy the set", "lay", scp_to(t, k, [args.set.rstrip("/")], run + "/set")),
        ("check the bundle", "lay",
         ssh(t, k, f"cd {run} && sha256sum --quiet --strict -c BUNDLE.sha256")),
        ("place the stand-ins", "stand-ins",
         ssh(t, k, f"cd {run} && sudo sh stand-ins/place.sh")),
        ("install the carry set", "stack",
         ssh(t, k, f"cd {run} && set/deploy/install-carry.sh set {args.manifest} --install")),
        ("lay the stub SPU", "stub",
         ssh(t, k, f"cd {run} && sudo install -D -o root -g root -m 0755 spu-stub {STUB}")),
        *[("make the agent " + a, "stack", ssh(t, k, c)) for a, c in zip(AGENTS, agents)],
        ("run the rows", "rows", ssh(t, k, f"bash -c {q(rows)}")),
        ("own the fixtures", "back",
         ssh(t, k, f"cd {run} && sudo chown -R \"$(id -u):$(id -g)\" fixtures")),
        ("bring the fixtures back", "back",
         scp_from(t, k, f"{run}/fixtures", os.path.join(args.stage, "back"))),
        ("bring the console back", "back", scp_from(t, k, f"{run}/rows.log", args.log or
                                                    "<log>")),
    ]


def take_down(args, run, sums, laid):
    """The take-down of what `laid` names, the stand-ins last."""
    t, k = args.target or "<target>", args.key or "<key>"
    out = []
    if "stack" in laid:
        out.append(("take the stack down", ssh(
            t, k, f"cd {run} && sudo set/deploy/decommission.sh --archive archive && "
                  f"sudo set/deploy/decommission.sh --purge archive")))
    if "stub" in laid:
        out.append(("remove the stub SPU", ssh(t, k, f"sudo rm -f {STUB} && sudo rmdir "
                                                    f"{STUB_DIR}")))
    if "stand-ins" in laid:
        out.append(("remove the stand-ins", ssh(
            t, k, f"cd {run} && sudo sh stand-ins/remove.sh")))
    return out


def show(argv, stage_dir):
    return " ".join(shlex.quote(a.replace(stage_dir, "<bundle>")) for a in argv)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--set", required=True, help="the carry set's directory")
    parser.add_argument("--manifest", required=True, help="its MANIFEST's sha256")
    parser.add_argument("--stub", default=os.path.join(
        HERE, "..", "spu-stub", "target", "release", "weaver-spu-stub"))
    parser.add_argument("--target", default=os.environ.get("CT_TARGET"))
    parser.add_argument("--key", default=os.environ.get("CT_SSH_KEY"))
    parser.add_argument("--fixtures", default=os.path.join(HERE, "fixtures"))
    parser.add_argument("--log")
    parser.add_argument("--keep", action="store_true",
                        help="leave the stack, the stub and the stand-ins laid")
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("ids", nargs="*", help="rows to run, every row where none")
    args = parser.parse_args(argv)
    run = "ct-run-" + time.strftime("%Y%m%dT%H%M%SZ", time.gmtime())
    reasons = judge(args)
    print(f"target    {args.target or '(none named)'}")
    print(f"set       {args.set}  manifest {args.manifest}")
    print(f"rows      {' '.join(args.ids) or 'every row'}")
    print(f"run       ~/{run} on the target")
    with tempfile.TemporaryDirectory(prefix="ct-bundle-") as stage_dir:
        args.stage = stage_dir
        sums = {}
        if not reasons:
            try:
                sums = stage(stage_dir, args.stub)
            except (OSError, subprocess.CalledProcessError) as err:
                reasons.append(f"the bundle could not be staged: {err}")
        if not sums:
            sums = {name: "<sha256>" for name in standins.PLACES}
        plan = steps(args, run, sums)
        down = take_down(args, run, sums, {"stack", "stub", "stand-ins"})
        print("stand-ins " + ", ".join(f"{n} {s}" for n, s in sorted(sums.items())))
        for at, (name, _, argv_) in enumerate(plan, start=1):
            print(f"{at:2}. {name}\n    {show(argv_, stage_dir)}")
        if not args.keep:
            for at, (name, argv_) in enumerate(down, start=len(plan) + 1):
                print(f"{at:2}. {name}\n    {show(argv_, stage_dir)}")
        for name, text in scripts(sums).items():
            print(f"stand-ins/{name}, as root:")
            print("".join(f"    | {line}\n" for line in text.splitlines()), end="")
        for reason in reasons:
            print(f"refused: {reason}", file=sys.stderr)
        if reasons:
            return 1
        if not args.apply:
            print("plan only: rerun with --apply to act")
            return 0
        laid, failed, rows_rc = set(), None, None
        for name, part, argv_ in plan:
            print(f"== {name}", flush=True)
            code = execute(argv_).returncode
            if part == "rows":
                # A row that fails is the run's result, not the driver's: the
                # fixtures still come back.
                rows_rc = code
                continue
            if code != 0:
                failed = name
                break
            if part in ("stand-ins", "stack", "stub"):
                laid.add(part)
        back = os.path.join(stage_dir, "back")
        if os.path.isdir(back):
            os.makedirs(args.fixtures, exist_ok=True)
            for name in sorted(os.listdir(back)):
                if name.endswith(".ndjson"):
                    shutil.copyfile(os.path.join(back, name),
                                    os.path.join(args.fixtures, name))
                    print(f"fixture   {name}")
        if rows_rc is not None:
            print(f"rows      exit {rows_rc}")
        if args.keep and failed is None:
            print("kept: the stack, the stub SPU and the stand-ins stand on the target")
            return 0 if rows_rc == 0 else 1
        down_failed = []
        for name, argv_ in take_down(args, run, sums, laid):
            print(f"== {name}", flush=True)
            if execute(argv_).returncode != 0:
                down_failed.append(name)
        if failed:
            print(f"refused: the step '{failed}' failed", file=sys.stderr)
        for name in down_failed:
            print(f"refused: the take-down step '{name}' failed; it stands on the target",
                  file=sys.stderr)
        return 1 if failed or down_failed or rows_rc != 0 else 0


if __name__ == "__main__":
    sys.exit(main())
