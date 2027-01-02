#!/usr/bin/env python3
"""The contract test's driver: lays a carry set on a throwaway test machine, runs the
live rows there and brings their fixtures back. It plans by default and acts only with
`--apply`.

Standard library alone. It runs where the carry set was built, as the operator, and
reaches the test machine by ssh alone: the target is named by `--target` or
`CT_TARGET` (`user@host`), and its key by `--key` or `CT_SSH_KEY`. Neither is ever
written into this repository. ssh and scp run with `-F none`, so no user's ssh
configuration applies, and with `StrictHostKeyChecking=yes`, so the target's host key
must already be known, checked by hand at the first connect. Every local path is made
absolute, so scp never reads one as a host.

The steps, in order, each named for what it does:

1. **judge the set**: the carry set's `MANIFEST` has the sha256 named by `--manifest`,
   and the stub SPU (`tools/spu-stub`, built with `cargo build --release --locked`)
   stands.
2. **build the stand-ins** (`standins.py`) and **stage the bundle**: the stand-ins,
   their sums, the stub SPU, the catcher's modules and the echo loop the loaded rows
   lay (`crates/weaver-coordinator/tests/fixtures/loop-wires-echo.py`, carried as
   `catcher/loop-echo.py`), every file named with its sha256 in `BUNDLE.sha256`. The
   carry set travels beside it.
3. **make the run's folder** on the target, `/var/tmp/ct-run-<UTC time>`, a neutral
   place that names no account, refused where it stands, **copy the bundle and the
   set** into it, and **unpack the set** there. The set travels as one tar file,
   built beside it under `--apply` alone, because `scp -r` follows a link and writes
   the file it names: the set's library links would arrive as files, and the set's
   own install would refuse them.
4. **check the bundle and the set** there: the bundle against `BUNDLE.sha256`, and the
   set's `MANIFEST` against `--manifest`, before anything is placed.
5. **place the stand-ins**: root judges both places before it lays either, refusing
   where a file stands at one.
6. **install the carry set** with the set's own `install-carry.sh`.
7. **lay the stub SPU** as root's, outside the prefix, refused where a file stands
   there, and **make the agents** `cta1`
   and `cta2` with the installed `create-agent.sh`, naming the stub as their SPU and
   a placeholder model no row reads.
8. **run the rows** (`live.py`, as root), their console kept as `rows.log`.
9. **check what comes back**: neither the console nor a fixture names the target's
   account, home, host name or an address of its own, else both stay there; then
   **bring the fixtures back** into `--fixtures`, by default a folder of the run's own
   outside the repository, and the console into `--log`.
10. **take down**, unless `--keep`: **T13's drop-in on the service's unit first**,
    where the rows ran, removed only where its text is one the row lays
    (`dropin.py --remove`, then systemd's daemon-reload), so a row stopped part way
    leaves no ceiling behind; then the stack by the set's own `decommission.sh`
    (archive, then purge), the stub SPU where its sha256 is the one laid, and **the
    stand-ins last**, each where its sha256 is the one placed. The run's folder,
    with the archive and the console, stays for the machine's rollback.

A step that fails stops the run, and the take-down still removes what this run laid. A
part counts as laid from the moment its step starts, so a step that fails part way is
taken down too; each removal is guarded by the sha256 laid.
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
import tarfile
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import dropin  # noqa: E402
import standins  # noqa: E402

CATCHER = ("feed.py", "fixture.py", "wire.py", "live.py", "rows_service.py",
           "rows_inject.py", "rows_loaded.py", "turns.py", "standins.py", "pump.py",
           "rows_buffer.py", "rows_restart.py", "dropin.py")
# The loop the loaded rows lay through `install_loop`: the harness's echo wires,
# carried as the catcher's `loop-echo.py` and judged with the bundle.
LOOP_SOURCE = os.path.join(HERE, "..", "..", "crates", "weaver-coordinator", "tests",
                           "fixtures", "loop-wires-echo.py")
LOOP_AS = "loop-echo.py"
TARGET = re.compile(r"\A[a-z_][a-z0-9_-]{0,31}@[A-Za-z0-9.:-]{1,253}\Z")
SHA = re.compile(r"\A[0-9a-f]{64}\Z")
PREFIX = "/opt/weaver"
STUB_DIR = "/usr/local/libexec/weaver-ct"
STUB = STUB_DIR + "/weaver-spu-stub"
# The run's folder on the target: a neutral place, so no path the console or a
# traceback names carries the target's account.
RUN_PARENT = "/var/tmp"
AGENTS = ("cta1", "cta2")
# The words the run writes itself, as whole words, in what comes back.
OWN_WORDS = ("ct", *AGENTS)
# A placeholder model binding: no row of this child loads, and a load names no model
# file the stub reads.
PLACEHOLDER = PREFIX + "/models/ct-placeholder.gguf"
PLACEHOLDER_SHA = hashlib.sha256(b"").hexdigest()


# The console and the fixtures leave the target only where neither names its account,
# its host name or an address of its own, each matched as a whole word (CodeRabbit on
# #844): an account `ct` is no match inside `connect`.
CLEAN = ("for w in \"$(id -un)\" \"$HOME\" \"$(hostname)\" \"$(hostname -s)\" "
         "$(hostname -I); do if grep -rqwF -- \"$w\" rows.log fixtures; then "
         "echo 'what comes back names the target account, host or address: it stays "
         "there' >&2; exit 1; fi; done")


def execute(argv):
    """Run one step's command; the tests answer it in its place."""
    return subprocess.run(argv)


def ssh_base(target, key):
    # `-F none`: no user's ssh configuration applies, so the target named is the host
    # reached.
    return ["-F", "none", "-i", key, "-o", "BatchMode=yes", "-o", "IdentitiesOnly=yes",
            "-o", "StrictHostKeyChecking=yes"]


def ssh(target, key, command):
    return ["ssh", *ssh_base(target, key), target, command]


def scp_to(target, key, sources, dest):
    return ["scp", "-r", "-q", *ssh_base(target, key), *sources, f"{target}:{dest}"]


def set_archive(set_dir, dest):
    """Write the carry set at `set_dir` to the tar file `dest`, every link as a link
    and every mode as it stands, rooted at `.`."""
    with tarfile.open(dest, "w") as tar:
        tar.add(set_dir, arcname=".", recursive=True)


def unpack_step():
    """The shell text, run in the run's folder, that unpacks `set.tar` into `set` and
    removes the tar file."""
    return "mkdir set && tar -xf set.tar -C set --no-same-owner && rm -f set.tar"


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
    if not os.path.isfile(LOOP_SOURCE):
        reasons.append(f"no echo loop at {os.path.normpath(LOOP_SOURCE)}")
    if args.apply:
        if not args.target:
            reasons.append("no target: name it with --target or CT_TARGET")
        elif not TARGET.match(args.target):
            reasons.append("the target is not user@host")
        elif args.target.split("@", 1)[0] in OWN_WORDS:
            # The run's own words name the run's folder and agents, so the check of
            # what comes back would find the account in every fixture.
            reasons.append("the target's account is a word the run itself writes "
                           f"({', '.join(OWN_WORDS)}): name another")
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
    shutil.copyfile(LOOP_SOURCE, os.path.join(stage_dir, "catcher", LOOP_AS))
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
    # Each agent's root names the stand-in driver's folder, since the machine
    # has no driver of its own (standins.py).
    agents = [
        f"{PREFIX}/deploy/create-agent.sh {a} --artifact {PLACEHOLDER} "
        f"--sha256 {PLACEHOLDER_SHA} --file-type bf16 --spu {STUB} --apply && "
        f"echo {standins.DRIVER_FOLDER} | sudo tee /etc/weaver/admin/{a}/driver-folder >/dev/null && "
        f"sudo chmod 0644 /etc/weaver/admin/{a}/driver-folder"
        for a in AGENTS]
    ids = " ".join(q(i) for i in args.ids)
    rows = (f"set -o pipefail; cd {run} && sudo python3 -I catcher/live.py --out fixtures "
            f"--stand-ins stand-ins/SUMS.json {ids} 2>&1 | tee rows.log")
    lay_stub = lay_stub_step(getattr(args, "stub_sha", None) or "<sha256>")
    return [
        ("make the run's folder", "lay", ssh(t, k, f"mkdir -m 0700 {run}")),
        ("copy the bundle", "lay", scp_to(t, k, [os.path.join(args.stage, x)
                                                for x in sorted(os.listdir(args.stage))]
                                          if os.path.isdir(args.stage) else ["<bundle>"],
                                          run + "/")),
        ("copy the set", "lay", scp_to(t, k, [getattr(args, "set_tar", None) or "<set.tar>"],
                                        run + "/set.tar")),
        ("unpack the set", "lay", ssh(t, k, f"cd {run} && {unpack_step()}")),
        ("check the bundle and the set", "lay",
         ssh(t, k, f"cd {run} && {check_step(args.manifest)}")),
        ("check nothing the run lays stands", "lay",
         ssh(t, k, f"sudo sh -c {q(nothing_stands_step())}")),
        ("place the stand-ins", "stand-ins",
         ssh(t, k, f"cd {run} && sudo sh stand-ins/place.sh")),
        ("install the carry set", "stack",
         ssh(t, k, f"cd {run} && set/deploy/install-carry.sh set {args.manifest} --install")),
        ("lay the stub SPU", "stub", ssh(t, k, f"cd {run} && sudo sh -c {q(lay_stub)}")),
        *[("make the agent " + a, "stack", ssh(t, k, c)) for a, c in zip(AGENTS, agents)],
        ("run the rows", "rows", ssh(t, k, f"bash -c {q(rows)}")),
        ("own the fixtures", "back",
         ssh(t, k, f"cd {run} && sudo chown -R \"$(id -u):$(id -g)\" fixtures")),
        ("check what comes back", "back", ssh(t, k, f"cd {run} && {CLEAN}")),
        ("bring the fixtures back", "back",
         scp_from(t, k, f"{run}/fixtures", os.path.join(args.stage, "back"))),
        ("bring the console back", "back", scp_from(t, k, f"{run}/rows.log", args.log or
                                                    "<log>")),
    ]


def nothing_stands_step(root="/"):
    """The shell text, run as root, that refuses where the target already holds what
    the run lays: a stack (its record, its configuration or the prefix's bin, lib or
    deploy), the stub SPU or a stand-in. **It runs before any part is laid**, so a
    refusal takes nothing down (CodeRabbit on #844): a part's step that refused for
    what stood would otherwise be taken down as laid, the stack's by a decommission
    of a stack this run never installed."""
    places = ["/etc/weaver/stack", "/etc/weaver/admin", *(f"{PREFIX}/{p}" for p in
              ("bin", "lib", "deploy")), STUB, *standins.PLACES.values(),
              standins.DRIVER_FOLDER, dropin.path()]
    places = [os.path.join(root, p.lstrip("/")) for p in places]
    return ("for p in " + " ".join(shlex.quote(p) for p in places) + "; do "
            "if [ -e \"$p\" ] || [ -L \"$p\" ]; then echo \"$p stands on the target "
            "already: the run lays nothing over it\" >&2; exit 1; fi; done")


def check_step(manifest):
    """The shell text, run in the run's folder, that judges the bundle against
    `BUNDLE.sha256` and the copied set's `MANIFEST` against `manifest`."""
    return (f"sha256sum --quiet --strict -c BUNDLE.sha256 && "
            f"{{ [ \"$(sha256sum < set/MANIFEST | cut -d' ' -f1)\" = {shlex.quote(manifest)} ] "
            f"|| {{ echo 'the set copied is not the one --manifest names' >&2; exit 1; }}; }}")


def lay_stub_step(sha, stub=None, owner="-o root -g root "):
    """The shell text, run as root in the run's folder, that lays the staged stub SPU at
    `stub`: refused where a file stands there, or where the staged file is not `sha`."""
    stub = shlex.quote(stub or STUB)
    return (f"if [ -e {stub} ] || [ -L {stub} ]; then echo 'a file stands at the stub "
            f"SPU place already: it is not laid' >&2; exit 1; fi; "
            f"[ \"$(sha256sum < spu-stub | cut -d' ' -f1)\" = {sha} ] || "
            f"{{ echo 'the stub SPU is not the one staged' >&2; exit 1; }}; "
            f"install -D {owner}-m 0755 spu-stub {stub}")


def remove_stub_step(sha, stub=None):
    """The shell text, run as root, that removes the stub SPU and its folder where the
    file at `stub` is the one laid (`sha`); nothing there is no fault, and any other
    file is left and named."""
    stub = stub or STUB
    q, d = shlex.quote(stub), shlex.quote(os.path.dirname(stub))
    return (f"if [ ! -e {q} ] && [ ! -L {q} ]; then exit 0; fi; "
            f"if [ -f {q} ] && [ ! -L {q} ] && "
            f"[ \"$(sha256sum < {q} | cut -d' ' -f1)\" = {sha} ]; then "
            f"rm -f {q} && rmdir {d}; else echo 'the file at the stub SPU place is not "
            f"the stub SPU laid: left' >&2; exit 1; fi")


def take_down(args, run, sums, laid):
    """The take-down of what `laid` names, the stand-ins last."""
    t, k = args.target or "<target>", args.key or "<key>"
    out = []
    if "drop-in" in laid:
        out.append(("remove the row's drop-in", ssh(
            t, k, f"cd {run} && sudo python3 -I catcher/dropin.py --remove && "
                  f"sudo systemctl daemon-reload")))
    if "stack" in laid:
        out.append(("take the stack down", ssh(
            t, k, f"cd {run} && sudo set/deploy/decommission.sh --archive archive && "
                  f"sudo set/deploy/decommission.sh --purge archive")))
    if "stub" in laid:
        remove = remove_stub_step(getattr(args, "stub_sha", None) or "<sha256>")
        out.append(("remove the stub SPU", ssh(t, k, f"sudo sh -c {shlex.quote(remove)}")))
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
    parser.add_argument("--fixtures",
                        help="where the fixtures go (a folder of the run's own by default)")
    parser.add_argument("--log")
    parser.add_argument("--keep", action="store_true",
                        help="leave the stack, the stub and the stand-ins laid")
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("ids", nargs="*", help="rows to run, every row where none")
    args = parser.parse_args(argv)
    # Local paths made absolute, so scp never reads one with a colon as a host.
    started = time.strftime("%Y%m%dT%H%M%SZ", time.gmtime())
    for name in ("set", "stub", "fixtures", "log", "key"):
        if getattr(args, name):
            setattr(args, name, os.path.abspath(getattr(args, name)))
    run = RUN_PARENT + "/ct-run-" + started
    reasons = judge(args)
    print(f"target    {args.target or '(none named)'}")
    print(f"set       {args.set}  manifest {args.manifest}")
    print(f"rows      {' '.join(args.ids) or 'every row'}")
    print(f"run       {run} on the target")
    print(f"fixtures  {args.fixtures or 'a new folder of this run, under ' + RUN_PARENT}")
    with tempfile.TemporaryDirectory(prefix="ct-bundle-") as stage_dir:
        args.stage = stage_dir
        sums = {}
        if not reasons:
            try:
                args.stub_sha = sha256(args.stub)
                sums = stage(stage_dir, args.stub)
            except (OSError, subprocess.CalledProcessError) as err:
                reasons.append(f"the bundle could not be staged: {err}")
        if not sums:
            sums = {name: "<sha256>" for name in standins.PLACES}
        # Beside the set, on its own disk: the tar file is as large as the set. Made
        # only where the run acts, and inside the guard (CodeRabbit on #844), so a
        # plan, or a set folder that cannot be written beside, refuses cleanly.
        set_dir = None
        if args.apply and not reasons:
            try:
                set_dir = tempfile.TemporaryDirectory(
                    prefix="ct-set-", dir=os.path.dirname(args.set.rstrip("/")))
                args.set_tar = os.path.join(set_dir.name, "set.tar")
                set_archive(args.set, args.set_tar)
            except (OSError, tarfile.TarError) as err:
                reasons.append(f"the set could not be packed: {err}")
        plan = steps(args, run, sums)
        down = take_down(args, run, sums, {"drop-in", "stack", "stub", "stand-ins"})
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
        if set_dir is not None and reasons:
            set_dir.cleanup()
        if reasons:
            return 1
        if not args.apply:
            print("plan only: rerun with --apply to act")
            return 0
        try:
            return act(args, run, sums, plan)
        finally:
            set_dir.cleanup()


def act(args, run, sums, plan):
    """Run `plan`, bring the fixtures back and take down what was laid."""
    stage_dir = args.stage
    laid, failed, rows_rc, copy_failed = set(), None, None, None
    # **The take-down runs whatever the steps and the copy back raise**
    # (CodeRabbit on #844): a local error that escaped here left what was laid
    # standing on the target.
    try:
        for name, part, argv_ in plan:
            print(f"== {name}", flush=True)
            # A part is laid before its step runs, so a step that fails part way
            # still has its take-down, which removes only what it laid.
            if part in ("stand-ins", "stack", "stub"):
                laid.add(part)
            # T13 lays its drop-in inside the rows' step, so the rows count as laying it.
            if part == "rows":
                laid.add("drop-in")
            code = run_step(argv_)
            if part == "rows":
                # A row that fails is the run's result, not the driver's: the
                # fixtures still come back.
                rows_rc = code
                continue
            if code != 0:
                failed = name
                break
        back = os.path.join(stage_dir, "back")
        if os.path.isdir(back):
            # Made here and new, its name not to be guessed, so that nobody has laid a
            # link in it.
            args.fixtures = args.fixtures or tempfile.mkdtemp(
                prefix=os.path.basename(run).replace("run", "fixtures") + "-", dir=RUN_PARENT)
            os.makedirs(args.fixtures, exist_ok=True)
            print(f"fixtures  {args.fixtures}")
            for name in sorted(os.listdir(back)):
                if name.endswith(".ndjson"):
                    shutil.copyfile(os.path.join(back, name),
                                    os.path.join(args.fixtures, name))
                    print(f"fixture   {name}")
    except OSError as err:
        copy_failed = str(err)
    if rows_rc is not None:
        print(f"rows      exit {rows_rc}")
    if args.keep and failed is None and copy_failed is None:
        print("kept: the stack, the stub SPU and the stand-ins stand on the target")
        return 0 if rows_rc == 0 else 1
    down_failed = []
    for name, argv_ in take_down(args, run, sums, laid):
        print(f"== {name}", flush=True)
        if run_step(argv_) != 0:
            down_failed.append(name)
    if copy_failed:
        print(f"refused: the fixtures could not be brought back: {copy_failed}",
              file=sys.stderr)
    if failed:
        print(f"refused: the step '{failed}' failed", file=sys.stderr)
    for name in down_failed:
        print(f"refused: the take-down step '{name}' failed; what it removes may "
              f"stand on the target", file=sys.stderr)
    return 1 if failed or copy_failed or down_failed or rows_rc != 0 else 0


def run_step(argv):
    """One step's exit status, 127 where its command could not be started, so one
    step that cannot start fails as a step and the take-down's others still run."""
    try:
        return execute(argv).returncode
    except OSError as err:
        print(f"the command could not be started: {err}", file=sys.stderr)
        return 127


if __name__ == "__main__":
    sys.exit(main())
