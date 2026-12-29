#!/usr/bin/env python3
"""**The programs a deployed copy of deploy/ calls that an image does not carry**
(#610, which a live take-down found: decommission.sh called hostname, and the
image has no hostname program, while the deploy suite passed throughout).

usage: program_check.py --programs LIST [--dynamic] (--copy LIST | FILE...)

--programs LIST  the image's program names, one per line (# lines and blank
                 lines are skipped): deploy/image-programs.txt, or the names a
                 sealed image's MANIFEST holds under its bin directories.
--copy LIST      check every file deploy/deployed-copy.txt names, beside it.
                 A listed data file (DATA_SUFFIXES: the schema template, TOML)
                 runs nothing and is not read as a program.
--dynamic        also print each command named through a variable or by a
                 path outside the bin directories, for a reader to review.

For a shell script it reads every command position: a line's start, after
`;`, `&`, `|`, `&&`, `||`, `(`, `{`, `!` and the shell's keywords, inside
`$( )`, `<( )`, arithmetic, `${ }` and double quotes, the code strings
`sh -c`, `tar -I`, `trap` and `eval` run, a heredoc a shell reads, and the
substitutions in an unquoted heredoc. Through each wrapper (sudo, env, xargs,
exec, command, find -exec, and the scripts' own wrapper functions in
OWN_WRAPPERS) it reads the command the wrapper runs. Each wrapper, and each
leaf whose options can run a program (awk, sed, sort, install, visudo,
pacman), passes an option only by its row in OPTIONS: the spellings the
copied scripts use, each with its reading and a line that uses it. A
program named by its path in a bin directory is read by its name, as a
program. An array run as a command it reads from its one assignment in each
state its appends can leave, when all of them stand in the run's own
function or all at the top level.
Each command word, and each program a `command -v`, `type` or `hash` looks
up, is a builtin or keyword, a function the script or a sibling it sources
defines, or a program, and a program must be on LIST or stand in GUARDED,
inside the guard its entry names. A function that runs a command it was
handed (its own arguments, or a name it took from them) must stand in
OWN_WRAPPERS, so a new wrapper cannot hide the commands handed to it. A
Python file, and the Python a shell script carries, passes only when it
starts no program. What a wrapper execs must be a program, never a builtin
or a function, and a program that runs a command this reader does not read
(UNREAD_RUNNERS: unshare, chroot, su, watch, perl, ..., and the wrappers no
copied script names as a command: runuser, timeout, flock, bash, ...) is
named.

Prints one line per finding, `FILE:LINE: WORD: why`, and exits 1 when any
stands, 0 when none does, 2 when a file cannot be read. A run bounds itself
to BOUND_SECONDS of wall clock and BOUND_BYTES of address space: reaching
either ends it with a refusal naming the file it was reading, after the
findings already printed, with exit 1.

What it cannot see: a program named through a variable or assembled with
`set --` and run later (listed with --dynamic), a program another program
starts on its own, a variable that holds code at run time (arithmetic that
evaluates a string), an option or a behaviour the image's build of a program
lacks, and anything about the image that is not a program. A construct this
reader does not follow (a backtick substitution, coproc, a shell reading a
standard input that is not its own heredoc, a heredoc whose $( ) closes
before its body) is a finding, never a pass.

**It reads the copied scripts, not bash.** Where it cannot positively
recognise what a line runs, it refuses the line, and the command line prints
what the script's author does: rewrite to a form it reads, or stand the
line in a stated allowance with its reason. The allowances are LEAVES (a
program on the list that runs nothing it is handed), OPTIONS (an option
spelling a copied script uses, with its reading), DYNAMIC (a command word it
cannot name), GUARDED and OWN_WRAPPERS, and an entry no line uses is named.
It never reads a tool's whole grammar: a spelling OPTIONS does not hold is
refused, so a shape none of the copied scripts uses is refused, never read.

**It stands in four files and is one module**: this one, the entry, runs
program_check_tables.py, program_check_siblings.py and
program_check_reader.py, in that order, inside its own namespace, as if their
text stood here. Every name they define is this module's own, as when it was
one file, so a name changed or rebound on this module reaches all the code
that reads it. Each file is found beside the file this one resolves to,
whatever sys.path holds, and its source is compiled and run as a script's
is, reading and writing no bytecode.
"""
import argparse
import bisect
import contextlib
import os
import re
import resource
import signal
import sys
import threading
import time


# **The three other files run here, in this namespace**, in the order their
# names depend on: the tables, the sibling reader, then the shell reader. Each
# file's own docstring would become this module's, so this one's is kept.
_DOC = __doc__
_HERE = os.path.dirname(os.path.realpath(__file__))
for _path in (os.path.join(_HERE, "program_check_tables.py"),
              os.path.join(_HERE, "program_check_siblings.py"),
              os.path.join(_HERE, "program_check_reader.py")):
    # **One of them that cannot be read ends a run with 2**, as any file the
    # checker cannot read does (run), never with 1, which a caller reads as a
    # finding. Imported, the error itself is raised.
    try:
        with open(_path, "rb") as _file:
            _source = _file.read()
    except OSError as _error:
        if __name__ != "__main__":
            raise
        print(f"program_check: {_error}", file=sys.stderr)
        sys.exit(2)
    exec(compile(_source, _path, "exec"))
__doc__ = _DOC
del _DOC, _HERE, _path, _file, _source

# **A program the image lacks, allowed only inside its guard**: (script,
# program, the guard's text, which holds the program's word, what the guard
# leaves). A use passes only where its word lies inside the guard's text on
# its line, so a bare call beside a guard is still named. **A box that has the
# program passes the same use**, since the guard's text holds the call whole.
GUARDED = (
    ("decommission.sh", "nvcc", "command -v nvcc ||",
     "a lookup whose failure leaves NVCC empty, so the archive's record reads nvcc none"),
    ("decommission.sh", "rustup", "as_op rustup show active-toolchain 2>/dev/null | cut -d' ' -f1 || echo unknown)",
     "under pipefail the archive's record reads toolchain unknown"),
    # **The SELinux module** (deploy/selinux.sh). A box that lacks a tool of
    # it loads and labels nothing: every call but the build's is reached only
    # once selinux_loads has looked each up and asked selinuxenabled, and
    # the build's only once selinux_build_refusal has found make.
    *(("selinux.sh", program, "command -v selinuxenabled >/dev/null && command -v semodule >/dev/null "
       "&& command -v restorecon >/dev/null", "a lookup whose failure ends selinux_loads with SELinux off")
      for program in ("selinuxenabled", "semodule", "restorecon")),
    ("selinux.sh", "selinuxenabled", "&& selinuxenabled",
     "asked only after the lookups of the line before, and its failure reads SELinux off"),
    ("selinux.sh", "restorecon", 'then admin_root restorecon -R -- "$p"',
     "label_selinux returns before it where selinux_loads fails"),
    ("selinux.sh", "semodule", 'admin_root semodule -i "$1"',
     "load_selinux_module returns before it where selinux_loads fails"),
    ("selinux.sh", "semodule", "listed=$(admin_root semodule -l)",
     "selinux_module_stands returns before it where selinux_loads fails"),
    ("selinux.sh", "rpm", "v=$(rpm -q --qf '%{VERSION}-%{RELEASE}\\n' selinux-policy 2>/dev/null) || v=unknown",
     "a lookup whose failure leaves the refusal's text naming this machine's policy unknown"),
    ("selinux.sh", "make", '|| make -C "$work"',
     "the build scripts refuse by selinux_build_refusal, naming make, before they build"),
)

_STARTS = r"(?:system|popen|exec\w*|spawn\w*|posix_spawn\w*|fork\w*)"
PYTHON_RUNS = re.compile(r"\bsubprocess\b|\b(?:os|posix|nt)\." + _STARTS + r"\b"
                         r"|\bfrom\s+(?:os|posix|nt)\s+import\b[^\n]*(?:\b" + _STARTS + r"\b|\*|\()"
                         r"|\bimport\s+(?:[\w.]+(?:\s+as\s+\w+)?\s*,\s*)*(?:os|posix|nt)\s+as\b"
                         r"|\bpty\b|\bcreate_subprocess_\w+|\bmultiprocessing\b")


def read_names(path):
    with open(path) as f:
        return [n.strip() for n in f if n.strip() and not n.lstrip().startswith("#")]


def read_script(path, scope=None, scope_functions=frozenset(), arrays=None):
    global READING
    READING = path
    with open(path) as f:
        text = f.read()
    script = Script(path, text)
    reader = Reader(script, 0, len(text), scope or {}, frozenset(scope_functions), arrays=arrays)
    try:
        reader.read()
    except Refused as e:
        script.refusals.append((script.line(reader.i), f"this reader does not follow {e}"))
    except (IndexError, RecursionError) as e:  # pragma: no cover - a defect of the reader
        script.refusals.append((script.line(reader.i), f"this reader failed: {e!r}"))
    return script


def sourced_functions(path, seen=None):
    """The functions PATH and the siblings it sources define."""
    seen = set() if seen is None else seen
    if path in seen or not os.path.isfile(path):
        return set()
    seen.add(path)
    first = read_script(path)
    funcs = set(first.functions)
    for name, _ in first.sources:
        funcs |= sourced_functions(os.path.join(os.path.dirname(path), name), seen)
    return funcs


def sourcer_functions(paths):
    """**A helper runs inside its sourcer**: for each shell file in PATHS, the
    functions in scope where it runs, its own and its siblings' and those of
    every file in PATHS that sources it."""
    own = {p: sourced_functions(p) for p in paths}
    sources = {p: {os.path.join(os.path.dirname(p), n) for n, _ in read_script(p).sources} for p in paths}
    scope = {p: set(f) for p, f in own.items()}
    changed = True
    while changed:
        changed = False
        for g in paths:
            for f in sources[g]:
                f = next((q for q in paths if os.path.samefile(q, f)), None) if os.path.exists(f) else None
                if f is not None and not scope[g] <= scope[f]:
                    scope[f] |= scope[g]
                    changed = True
    return scope


def check_shell(path, programs, funcs=None):
    """The findings for one shell script, as (line, word, why)."""
    funcs = sourced_functions(path) if funcs is None else funcs
    scope = {f: g for f, g in OWN_WRAPPERS.items() if f in funcs}
    script = read_script(path, scope, funcs, arrays=read_script(path, scope, funcs).arrays)
    findings = [(line, "-", why) for line, why in script.refusals]
    for m in re.finditer(CODE_VARIABLES, script.text):
        findings.append((script.line(m.start()), "-", f"this reader does not follow a variable bash runs as code: "
                                                      f"{m.group(0)}"))
    for fn in sorted(set(script.runs_args) - set(OWN_WRAPPERS)):
        findings.append((script.runs_args[fn], fn, "a function that runs its arguments as a command, "
                                                    "with no entry in OWN_WRAPPERS"))
    allowed = [(p, guard) for s, p, guard, _ in GUARDED if s == script.name]
    used = set()
    lines = script.text.split("\n")

    def inside(guard, line, pos):
        at = pos - script.lines[line - 1]
        return any(m.start() <= at < m.end() for m in re.finditer(re.escape(guard), lines[line - 1]))

    dynamic_used = set()
    for kind, word, line, pos in script.refs:
        guards = [g for p, g in allowed if p == word]
        guarded = any(inside(g, line, pos) for g in guards)
        if guarded:
            used.add(word)
        if kind == "handed" or kind == "lookup" and word in programs:
            continue
        if kind == "dynamic":
            if (script.name, word) in DYNAMIC:
                dynamic_used.add(word)
            else:
                findings.append((line, word, "this reader cannot name the program this runs"))
            continue
        if guarded:
            continue
        if word in programs:
            if word not in LEAF_NAMES and word not in WRAPPERS and word not in UNREAD_RUNNERS:
                findings.append((line, word, "this reader does not know whether it runs a command it is handed"))
            continue
        what = "looked up" if kind == "lookup" else "called"
        why = f"{what} here, and not a program the image carries"
        if guards:
            why += f", and this use lies outside its guard {guards[0]!r}"
        findings.append((line, word, why))
    for n, why_, word in python_runs(lines):
        findings.append((n, word, why_))
    for p, guard in allowed:
        if p not in used and not any(f[1] == p for f in findings):
            findings.append((0, p, f"GUARDED allows it behind {guard!r}, and no line of the script uses that"))
    for s_, word in DYNAMIC:
        if s_ == script.name and word not in dynamic_used:
            findings.append((0, word, "DYNAMIC allows it, and no line of the script runs that"))
    spelled = {(p, sp) for p, sp, _ in script.options_used}
    for (program, spelling), (_, cited) in OPTIONS.items():
        s_, at = cited.rsplit(":", 1)
        if s_ == script.name and (program, spelling) not in spelled:
            findings.append((int(at), spelling, f"OPTIONS holds {program} {spelling} for this script, and no line of "
                                                f"it uses that spelling"))
    return script, sorted(set(findings))


def unheld_rows(names):
    """The rows of OPTIONS that cite a script outside NAMES, the copy's
    files, which no check of the copy would read."""
    return [(0, spelling, f"OPTIONS holds {program} {spelling} for {cited}, a script the copy does not hold")
            for (program, spelling), (_, cited) in OPTIONS.items() if cited.rsplit(":", 1)[0] not in names]


def python_runs(lines):
    """(line, why, word) for each line outside comments that names a way
    Python starts a program, in a Python file or the Python a shell script
    carries (`python3 -c`, a heredoc), which this checker does not read."""
    return [(n, "starts a program, which this checker does not read in Python", PYTHON_RUNS.search(line).group(0))
            for n, line in enumerate(lines, 1) if not line.lstrip().startswith("#") and PYTHON_RUNS.search(line)]


def check_python(path):
    with open(path) as f:
        return [(n, word, why) for n, why, word in python_runs(f.read().split("\n"))]


# **The checker's own bound**: a run that reaches either limit ends as a
# refusal naming the file it was reading, so a loop this reader did not
# foresee cannot hang a suite or take the box's memory. The seven copied
# scripts take 0.25 s and 26 MB of address space.
BOUND_SECONDS = 5
BOUND_BYTES = 256 << 20
READING = None  # the file being read, which the bound's refusal names


class BoundReached(Exception):
    pass


@contextlib.contextmanager
def bound(seconds=None, address_space=None):
    """Run the body under a wall-clock limit of SECONDS (BOUND_SECONDS by
    default), which raises BoundReached, and, given ADDRESS_SPACE, an
    address-space limit in bytes, past which an allocation raises
    MemoryError. Yields the address-space limit set, or None. That limit
    binds the whole process and every child it starts, so the program sets
    it and a caller that imports this module does not. The wall-clock limit
    is a signal, which only the main thread receives, so elsewhere it
    refuses to run rather than read unbounded. A timer the caller had armed
    runs on afterwards from where it stood."""
    seconds = BOUND_SECONDS if seconds is None else seconds
    if threading.current_thread() is not threading.main_thread():
        raise RuntimeError("the checker's wall-clock bound needs the main thread, which alone receives its signal")

    def reached(signum, frame):
        raise BoundReached(f"the wall-clock limit of {seconds:g} s")

    limits = resource.getrlimit(resource.RLIMIT_AS)
    installed, before, earlier, applied = False, None, (0.0, 0.0), None
    began = time.monotonic()
    try:
        before = signal.signal(signal.SIGALRM, reached)
        installed = True
        earlier = signal.setitimer(signal.ITIMER_REAL, seconds)
        if address_space is not None:
            applied = min(v for v in (address_space, *limits) if v != resource.RLIM_INFINITY)
            resource.setrlimit(resource.RLIMIT_AS, (applied, limits[1]))
        yield applied
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        if installed:
            signal.signal(signal.SIGALRM, signal.SIG_DFL if before is None else before)
        if earlier[0]:
            signal.setitimer(signal.ITIMER_REAL, max(earlier[0] - (time.monotonic() - began), 1e-6), earlier[1])
        if applied is not None:
            resource.setrlimit(resource.RLIMIT_AS, limits)


def bound_refusal(limit):
    """The refusal a run that reached LIMIT ends with, naming the file it
    was reading."""
    why = f"the checker's bound was reached ({limit}) while reading this file, so it is refused unread"
    print(f"{READING or '-'}:0: -: {why} (to pass: {remedy(why)})")
    return 1


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--programs", required=True)
    ap.add_argument("--copy")
    ap.add_argument("--dynamic", action="store_true")
    ap.add_argument("files", nargs="*")
    args = ap.parse_args(argv)
    try:
        with bound(BOUND_SECONDS, BOUND_BYTES):
            try:
                return run(ap, args)
            except MemoryError:
                # The limit in force, read from the kernel, not the one asked for.
                soft = resource.getrlimit(resource.RLIMIT_AS)[0]
                limit = ("memory ran out with no address-space limit in force" if soft == resource.RLIM_INFINITY
                         else f"the address-space limit of {soft >> 20} MiB")
    except BoundReached as e:
        limit = str(e)
    return bound_refusal(limit)


# A listed file with one of these suffixes is data a script reads, never a
# program: the copy lists it so a deployed copy carries it, and it is not
# checked as a script.
DATA_SUFFIXES = (".toml",)


def run(ap, args):
    """The checker's run, as main() bounds it. READING names the file each
    step works on: the lists, each file read for its sourced functions,
    each file checked, then the copy list for its unheld rows."""
    global READING
    try:
        READING = args.programs
        programs = set(read_names(args.programs))
        files = list(args.files)
        if args.copy:
            READING = args.copy
            here = os.path.dirname(os.path.abspath(args.copy))
            files += [os.path.join(here, n) for n in read_names(args.copy)]
        listed = files
        files = [p for p in files if not p.endswith(DATA_SUFFIXES)]
        if not files:
            ap.error("name the files to check, or --copy")
        bad = 0
        scopes = sourcer_functions([p for p in files if not p.endswith(".py")])
        for path in files:
            READING = path
            if path.endswith(".py"):
                findings = check_python(path)
                script = None
            else:
                script, findings = check_shell(path, programs, scopes[path])
            for line, word, why in findings:
                todo = remedy(why)
                print(f"{path}:{line}: {word}: {why}" + (f" (to pass: {todo})" if todo else ""))
                bad += 1
            if args.dynamic and script is not None:
                for kind, word, line, _ in script.refs:
                    if kind in ("dynamic", "handed"):
                        print(f"{path}:{line}: {kind}: {word}")
        if args.copy:
            READING = args.copy
            for line, word, why in unheld_rows({os.path.basename(p) for p in listed}):
                print(f"{args.copy}:{line}: {word}: {why} (to pass: {remedy(why)})")
                bad += 1
    except OSError as e:
        print(f"program_check: {e}", file=sys.stderr)
        return 2
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
