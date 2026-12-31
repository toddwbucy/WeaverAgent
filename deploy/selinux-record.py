#!/usr/bin/env python3
"""**What our SELinux domains would refuse, and whether each program runs in its
own** (weaver-admin-Spec section 12.7). Run as root on a machine that runs the
agent, for a trial and never in normal use. No install lays it: it is copied to the
machine for the trial, with selinux.sh beside it.

    sudo python3 -I selinux-record.py check [AGENT]
    sudo python3 -I selinux-record.py start
    sudo python3 -I selinux-record.py stop FOLDER

- `check` changes nothing. Each process of ours must be in the domain the Spec
  names, and each name in our folders must have the label the module gives it.
  With AGENT, that agent must be loaded, or nothing was looked at.
- `start` turns off the policy's rules that keep a refusal out of the record
  (`semodule -DB`). That loads the policy anew, so a permissive domain, which
  records each kind of refusal once, records them all again.
- `stop` turns those rules on again (`semodule -B`) and writes two files into
  FOLDER, a new one: `records.raw`, every record between the two marks, and
  `list.txt`, one line for each kind that touches a type of ours.

**A list is taken only where it is whole.** Each end writes a mark into the audit
log. A mark that is not found there says that the log is stopped, full or has
been turned over, and a kernel that counts lost records says the rest.

Exit status: 0 right, 1 something is wrong or a list is not whole, 2 no answer: the
words say why, and what was done.
"""

import collections
import json
import os
import pwd
import re
import secrets
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROC = Path("/proc")
SELINUX = Path("/sys/fs/selinux/enforce")
CONFIG_ROOTS = Path("/etc/weaver/admin")
# Gone at a reboot, and with it the run it stands for.
STATE = Path("/run/weaver-selinux-record.json")
MODULE = "weaver"
MARK = "weaver-selinux-record"
KINDS = ("AVC", "USER_AVC", "SELINUX_ERR")
# Beside those: the marks, and auditd's own start and end.
READ = ",".join((*KINDS, "USER", "DAEMON_START", "DAEMON_END"))
MARK_WAIT_S = 5.0

# Each program of ours and the domains it may run in, the first the one that its
# label gives it and the second one that a start names. SelinuxModuleTests holds
# this equal to deploy/selinux/weaver.fc, which a machine does not carry.
PROGRAMS = {
    "/opt/weaver/bin/worker": ("weaver_agent_t",),
    "/opt/weaver/bin/weaver-loop-launch": ("weaver_loop_t",),
    "/opt/weaver/bin/weaver-admin": ("weaver_admin_t",),
    "/opt/weaver/bin/weaver-admin-service": ("weaver_service_t",),
    "/opt/weaver/bin/weaver-spu": ("weaver_spu_t",),
    "/opt/weaver/bin/weaver-spu-classify": ("weaver_spu_t",),
    "/opt/weaver/bin/weaver-state": ("weaver_state_t",),
    "/opt/weaver/bin/weaver-gate": ("weaver_gate_t",),
    "/opt/weaver/bin/busybox": ("weaver_shell_t",),
    "/opt/weaver/bin/weaver-shell-con": ("weaver_shellcon_t",),
    "/opt/weaver-web/bin/gate-con": ("weaver_gatecon_t",),
    "/opt/weaver-web/bin/admin-con": ("weaver_admincon_t", "weaver_pairing_t"),
}
# What an agent's account runs that is no program of ours, each in the domain of
# the program that starts it or becomes it: the loop's Python, what the shell runs, shell-con's Python,
# and a stand-in for the model's program.
BENEATH = ("weaver_loop_t", "weaver_shell_t", "weaver_shellcon_t", "weaver_spu_t")


class Refused(Exception):
    """There is no answer, and the words say why."""


def run(*argv):
    try:
        return subprocess.run(argv, stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace")
    except FileNotFoundError:
        raise Refused(f"{argv[0]} is not on this machine") from None


def must(*argv):
    done = run(*argv)
    if done.returncode != 0:
        said = (done.stderr or done.stdout).strip().splitlines()
        raise Refused(f"{' '.join(argv)} failed: {said[-1] if said else f'exit {done.returncode}'}")
    return done.stdout


def ready(module=True):
    if os.geteuid() != 0:
        raise Refused("this reads other accounts' processes and the audit log, so it runs as root")
    if not SELINUX.exists():
        raise Refused("SELinux is off here, so there is no domain to look at")
    if module and MODULE not in must("semodule", "-l").split():
        raise Refused(f"the SELinux module {MODULE} is not loaded here: an install loads it")


# ---------------------------------------------------------------- check


def agent_accounts():
    """The uid of each account of an agent that has a config root, by name."""
    agents = [p.name for p in CONFIG_ROOTS.iterdir() if p.is_dir()] if CONFIG_ROOTS.is_dir() else []
    return {u.pw_uid: u.pw_name for u in pwd.getpwall()
            for a in agents if u.pw_name == f"weaver-{a}" or u.pw_name.startswith(f"weaver-{a}-")}


def processes():
    """(pid, program, uid, domain) of each process, but for the kernel's own and
    one that ends while it is read."""
    for folder in sorted((p for p in PROC.iterdir() if p.name.isdigit()), key=lambda p: int(p.name)):
        try:
            program = os.readlink(folder / "exe").removesuffix(" (deleted)")
            uid = int(re.search(r"^Uid:\s+(\d+)", (folder / "status").read_text(), re.M)[1])
            label = (folder / "attr" / "current").read_text().strip("\0\n")
        except (FileNotFoundError, ProcessLookupError):
            continue
        yield int(folder.name), program, uid, (label.split(":") + ["", "", ""])[2] or label


def judge(program, uid, domain, accounts):
    """Why a process is in the wrong domain, or None. An empty string says that
    it is no process of ours."""
    if program in PROGRAMS:
        want = PROGRAMS[program]
    elif uid in accounts:
        want = BENEATH
    elif domain == "weaver_service_t":
        return "only the admin service runs in weaver_service_t"
    else:
        return ""
    return None if domain in want else f"it belongs in {' or '.join(want)}"


def labelled_paths():
    said = must("bash", "-c", 'source "$1" && printf "%s\\n" $SELINUX_PATHS', "bash", str(HERE / "selinux.sh"))
    return [p for p in said.split() if os.path.lexists(p)]


def check(agent=None):
    ready()
    accounts = agent_accounts()
    wrong = looked = 0
    names = set()
    for pid, program, uid, domain in processes():
        why = judge(program, uid, domain, accounts)
        if why == "":
            continue
        looked += 1
        if accounts.get(uid) == f"weaver-{agent}":
            names.add(program)
        wrong += why is not None
        print(f"{'WRONG' if why else 'ok':6} {pid:>8} {domain:22} {program}{'  ' + why if why else ''}")
    if agent is not None and "/opt/weaver/bin/worker" not in names:
        raise Refused(f"the agent {agent} is not loaded here, so its processes were not looked at")
    if not looked:
        raise Refused("no process of ours runs here, so none was looked at")
    left = []
    for path in labelled_paths():
        left += must("restorecon", "-R", "-n", "-v", "--", path).splitlines()
    for line in left:
        print(f"WRONG  {line}")
    print(f"{looked} processes looked at, {wrong} in the wrong domain. "
          f"{len(left)} names in our folders with a wrong label.")
    return 1 if wrong or left else 0


# ---------------------------------------------------------------- the record


def lost():
    m = re.search(r"^lost (\d+)$", must("auditctl", "-s"), re.M)
    if m is None:
        raise Refused("auditctl -s does not say how many records were lost")
    return int(m[1])


def records():
    # Where nothing matches, ausearch prints nothing and fails.
    # A line may hold a \x1d, where auditd names the numbers of a record, and
    # splitlines() would cut it there.
    return run("ausearch", "--input-logs", "--raw", "-m", READ).stdout.removesuffix("\n").split("\n")


def mark(name):
    """NAME written into the audit log, and what the log holds once it is there."""
    must("auditctl", "-m", name)
    until = time.monotonic() + MARK_WAIT_S
    while True:
        lines = records()
        if any(is_mark(line, name) for line in lines):
            return lines
        if time.monotonic() > until:
            raise Refused("a mark written into the audit log is not found there. auditd is stopped or has "
                          "suspended itself, as it does where a disk ran full: look at it before a trial")
        time.sleep(0.2)


def is_mark(line, name):
    return line.startswith("type=USER ") and re.search(rf"\btext={re.escape(name)}\s", line) is not None


def start():
    ready()
    if STATE.exists():
        raise Refused("a record is open already: end it with stop")
    began, count = f"{MARK}-start-{secrets.token_hex(8)}", lost()
    mark(began)
    # Before the rules go, so that stop knows of a run whose start was cut.
    with open(STATE, "x") as f:
        json.dump({"mark": began, "lost": count}, f)
    try:
        must("semodule", "-DB")
    except Refused:
        run("semodule", "-B")
        STATE.unlink()
        raise
    print("The record is open. Load, use and unload each agent, run every verb once, then: stop FOLDER")
    return 0


def refusals(lines):
    """The records of a refusal. ausearch gives an event whole, so where system
    calls are audited each comes with a SYSCALL and other lines."""
    return [line for line in lines if line.startswith(tuple(f"type={kind} " for kind in KINDS))]


def kinds(lines):
    """The lines of a list: each kind that touches a type of ours, with its
    rights, their counts and one program that asked. Then the refusals that
    were real, whose count is a permissive domain's nought."""
    asked = collections.defaultdict(collections.Counter)
    by, other = {}, []
    real = 0
    for line in lines:
        if "weaver_" not in line:
            continue
        rights = re.search(r"\{ ([^}]*) \}", line)
        ends = [re.search(rf"\b{k}=\S+?:\S+?:(\w+)", line) for k in ("scontext", "tcontext")]
        of = re.search(r"\btclass=(\w+)", line)
        if not (rights and all(ends) and of):
            other.append(line)
            continue
        # The records that a permissive domain's own type did not let pass.
        real += "permissive=1" not in line
        key = (ends[0][1], ends[1][1], of[1])
        asked[key].update(rights[1].split())
        who = re.search(r'\bcomm="?([^"\s]+)', line)
        by.setdefault(key, who[1] if who else "?")
    out = [f"{s:20} {t:26} {c:22} {' '.join(f'{r}:{n}' for r, n in sorted(asked[s, t, c].items()))}  [{by[s, t, c]}]"
           for s, t, c in sorted(asked)]
    return out + [f"other: {line}" for line in other], real


def stop(folder):
    # The rules go on again where our module is gone too.
    ready(module=False)
    folder = Path(folder)
    if not STATE.exists():
        must("semodule", "-B")
        raise Refused("no record is open, or the machine was started again since. The policy's rules that "
                      "keep refusals out of the record are on again. There is no list: start anew")
    try:
        folder.mkdir(mode=0o700)
    except OSError as error:
        raise Refused(f"{folder} could not be made, a new folder for the list: {error.strerror}. "
                      "The record stays open") from None
    opened = json.loads(STATE.read_text())
    missing = []
    ended = f"{MARK}-stop-{secrets.token_hex(8)}"
    try:
        lines = mark(ended)
    except Refused as error:
        lines = records()
        missing.append(str(error))
    finally:
        # Whatever the log says, the machine gets its own rules back.
        must("semodule", "-B")
        STATE.unlink()
    at = {name: next((i for i, line in enumerate(lines) if is_mark(line, name)), None)
          for name in (opened["mark"], ended)}
    if at[opened["mark"]] is None:
        missing.append("the first mark is no longer in the audit log, which was turned over since")
    more = lost() - opened["lost"]
    if more:
        missing.append(f"the kernel lost {more} records")
    first, last = at[opened["mark"]], at[ended]
    between = lines[(first + 1 if first is not None else 0):last]
    if any(line.startswith(("type=DAEMON_START ", "type=DAEMON_END ")) for line in between):
        missing.append("auditd was stopped or started between the marks")
    of_refusals = refusals(between)
    listed, real = kinds(of_refusals)
    policy = run("rpm", "-q", "selinux-policy").stdout.strip() or "unknown"
    head = [f"# {time.strftime('%Y-%m-%d %H:%M UTC', time.gmtime())}, policy {policy}",
            f"# {len(of_refusals)} records, {len(listed)} kinds of ours, {real} of ours really refused"]
    head += [f"# NOT WHOLE: {why}" for why in missing]
    for name, body in (("records.raw", between), ("list.txt", head + listed)):
        with open(folder / name, "x") as f:
            f.write("".join(line + "\n" for line in body))
    print("\n".join(line[2:] for line in head) + f"\nWritten to {folder}/records.raw and list.txt")
    return 1 if missing else 0


def main(argv):
    try:
        match argv:
            case ["check"]:
                return check()
            case ["check", agent]:
                return check(agent)
            case ["start"]:
                return start()
            case ["stop", folder]:
                return stop(folder)
    except Refused as error:
        print(f"REFUSED: {error}", file=sys.stderr)
        return 2
    print("usage: selinux-record.py check [AGENT] | start | stop FOLDER", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
