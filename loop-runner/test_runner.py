"""test_runner: the runner against weaver-coordinator-loop-contract section 7, standard library
only. Run as python3 -I -B test_runner.py; exits 1 on the first run with a failure."""
import atexit
import fcntl
import hashlib
import importlib.util
import io
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import threading

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("runner", os.path.join(HERE, "runner.py"))
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)
wb = runner.board_module()

failed = []
passed = 0
SCRATCH = tempfile.mkdtemp(prefix="test-runner.")
atexit.register(shutil.rmtree, SCRATCH, True)


def check(name, ok):
    global passed
    if ok:
        passed += 1
        print("ok   " + name)
    else:
        failed.append(name)
        print("FAIL " + name)


def wire(text, name="wires.py"):
    path = os.path.join(SCRATCH, name)
    with open(path, "w") as f:
        f.write(text)
    return path


def grammar(text):
    """'' where the grammar takes text, else the refusal."""
    try:
        runner.load(wire(text))
    except runner.Grammar as e:
        return str(e)
    return ""


GOOD = '''"""A wire file."""
import weaver_board
import json
import re

KEEP = 0
WORDS = ("run", "runs")
LIMIT = 600
RATIO = 0.8
ON = True
NOTHING = None


def helper(board):
    return board.seated()


def on_turn(board, text):
    if helper(board):
        board.turn([{"role": "user", "content": [{"type": "text", "text": text}]}])
    else:
        board.refuse()
'''

# 1. The grammar, as what is allowed (section 7).
check("a wire file inside the grammar is taken", grammar(GOOD) == "")
for name, text, refusal in [
    ("import os", GOOD.replace("import re", "import os"), "line 4: import os is not import weaver_board, json or re, whole"),
    ("an aliased import", GOOD.replace("import re", "import re as r"), "line 4: import re is not import weaver_board, json or re, whole"),
    ("from json import loads", GOOD.replace("import re", "from json import loads"), "line 4: a ImportFrom at the top level"),
    ("a call assigned at the top level", GOOD.replace("KEEP = 0", "KEEP = len('x')"), "line 6: the constant KEEP is not a literal"),
    ("a list assigned at the top level", GOOD.replace("KEEP = 0", "KEEP = [0]"), "line 6: the constant KEEP is not a literal"),
    ("a name assigned twice", GOOD.replace("LIMIT = 600", "LIMIT = 600\nLIMIT = 7"), "line 9: the name LIMIT is assigned twice"),
    ("two names at once", GOOD.replace("KEEP = 0", "KEEP = LIMIT2 = 0"), "line 6: a top-level assignment is to one name"),
    ("a statement at the top level", GOOD + "\nprint('x')\n", "line 24: a Expr at the top level"),
    ("a class at the top level", GOOD + "\nclass C:\n    pass\n", "line 24: a ClassDef at the top level"),
    ("an async function", GOOD + "\nasync def f():\n    pass\n", "line 24: a AsyncFunctionDef at the top level"),
    ("a decorator", GOOD.replace("def helper", "@staticmethod\ndef helper"), "line 15: the function helper carries a decorator"),
    ("global inside a function", GOOD.replace("    return board.seated()", "    global KEEP\n    return board.seated()"), "line 15: global or nonlocal inside a function"),
    ("an import inside a function", GOOD.replace("    return board.seated()", "    import os\n    return board.seated()"), "line 15: an import inside a function"),
    ("a class inside a function", GOOD.replace("    return board.seated()", "    class C:\n        pass\n    return board.seated()"), "line 15: a class inside a function"),
    ("open inside a function", GOOD.replace("    return board.seated()", "    open('/x')\n    return board.seated()"), "line 15: the name open"),
    ("getattr inside a function", GOOD.replace("    return board.seated()", "    getattr(board, 'x')\n    return board.seated()"), "line 15: the name getattr"),
    ("eval in a default argument", GOOD.replace("def helper(board):", "def helper(board, x=eval('1')):"), "line 14: the name eval"),
    ("an underscore attribute", GOOD.replace("    return board.seated()", "    return board._sock"), "line 15: the attribute _sock"),
    ("a function defined twice", GOOD + "\n\ndef helper(board):\n    return 1\n", "line 25: the name helper is defined twice"),
    ("no on_turn", GOOD.replace("def on_turn(board, text):", "def other(board, text):"), "no on_turn(board, text)"),
    ("on_turn with three arguments", GOOD.replace("def on_turn(board, text):", "def on_turn(board, text, x):"), "line 18: on_turn takes exactly (board, text)"),
    ("on_turn with a default", GOOD.replace("def on_turn(board, text):", "def on_turn(board, text='x'):"), "line 18: on_turn takes exactly (board, text)"),
    ("a docstring that is not first", "KEEP = 0\n'''late'''\n" + GOOD.split('"""A wire file."""\n', 1)[1], "line 2: a Expr at the top level"),
    ("a file that does not parse", "def on_turn(board, text)\n", None),
]:
    said = grammar(text)
    check("the grammar refuses %s, naming the line (%r)" % (name, said),
          said == refusal if refusal is not None else said.startswith("the wire file does not parse"))

# 1a. What compile refuses after the parse took it, and the interpreter's limits
# (act 2, section 9, findings 12 and 13): each a refusal, never a raise.
def raw_grammar(text):
    try:
        runner.load(wire(text))
    except runner.Grammar as e:
        return str(e)
    except BaseException as e:
        return "raised %s" % type(e).__name__
    return ""


said = raw_grammar('"""w"""\nimport weaver_board\n\ndef on_turn(board, text):\n    break\n')
check("a break outside a loop, which the parse takes and compile refuses, is a grammar refusal naming"
      " its line (%r)" % said, said == "line 5: 'break' outside loop")
said = raw_grammar('"""w"""\nimport weaver_board\n\ndef on_turn(board, text):\n    return '
                   + "+".join(["text"] * 40000) + "\n")
check("a sum of 40000 terms, which parses and meets the limit in compile, is refused as nesting (%r)" % said,
      said == "the wire file nests past the interpreter's limits")
said = raw_grammar('"""w"""\nimport weaver_board\n\ndef on_turn(board, text):\n    return '
                   + "-" * 200000 + "1\n")
check("a minus chain the parser cannot hold (MemoryError) is refused as nesting (%r)" % said,
      said == "the wire file nests past the interpreter's limits")
said = raw_grammar('"""w"""\nimport weaver_board\n\ndef on_turn(board, text):\n    return text'
                   + ".a" * 200000 + "\n")
check("an attribute chain the parse cannot build (RecursionError) is refused as nesting (%r)" % said,
      said == "the wire file nests past the interpreter's limits")
old = subprocess.run(["/usr/bin/python3", "-I", "-B", "-S", "-c",
                      "import runpy, sys\nsys.version_info = (3, 11, 9, 'final', 0)\n"
                      "sys.argv = ['runner.py', 'w.py']\nrunpy.run_path(sys.argv[0] if False else %r, run_name='__main__')"
                      % os.path.join(HERE, "runner.py")], capture_output=True)
check("on an interpreter before 3.12 the runner refuses before anything else, one start line, exit 1 (%r)"
      % old.stderr[:120],
      old.returncode == 1 and old.stdout == b""
      and json.loads(old.stderr) == {"loop": "start",
                                     "reason": "weaver-loop runner needs Python 3.12 or later, and this is 3.11"})

# 1b. The fix round's grammar (the Planner's list of 2026-11-25, point 7, and the leading
# minus): each refusal names its line.
def small(body):
    """A wire file of a docstring, one import and the body, on_turn last."""
    return '"""w"""\nimport weaver_board\n' + body + "\n\ndef on_turn(board, text):\n    board.refuse()\n"


for name, body, refusal in [
    ("__builtins__ inside a function", "def f():\n    return __builtins__", "line 4: the name __builtins__ begins with two underscores"),
    ("a top-level name of two underscores", "__x = 1", "line 3: the name __x begins with two underscores"),
    ("a function of two underscores", "def __f():\n    return 1", "line 3: the name __f begins with two underscores"),
    ("an argument of two underscores", "def f(__a):\n    return 1", "line 3: the name __a begins with two underscores"),
    ("hash", "def f(x):\n    return hash(x)", "line 4: the name hash"),
    ("id", "def f(x):\n    return id(x)", "line 4: the name id"),
    ("an assignment to the board's attribute", "def f(board):\n    board.seen = 1", "line 4: an assignment to the attribute seen"),
    ("an assignment to weaver_board's function", "def f():\n    weaver_board.encode = None", "line 4: an assignment to the attribute encode"),
    ("an assignment to a function's attribute", "def f():\n    f.count = 1", "line 4: an assignment to the attribute count"),
    ("an augmented assignment to an attribute", "def f(board):\n    board.n += 1", "line 4: an assignment to the attribute n"),
    ("del of an attribute", "def f(board):\n    del board.n", "line 4: an assignment to the attribute n"),
    ("a list as a default", "def f(x=[]):\n    return x", "line 3: a default argument that is not a literal"),
    ("a dict as a default", "def f(x={}):\n    return x", "line 3: a default argument that is not a literal"),
    ("a set as a default", "def f(*, x={1}):\n    return x", "line 3: a default argument that is not a literal"),
    ('list() as a default', 'def f(x=list()):\n    return x', 'line 3: a default argument that is not a literal'),
    ('set() as a default', 'def f(x=set()):\n    return x', 'line 3: a default argument that is not a literal'),
    ('a tuple holding a list as a default', 'def f(x=([],)):\n    return x', 'line 3: a default argument that is not a literal'),
    ('a generator as a default', 'def f(x=(i for i in (1, 2))):\n    return x', 'line 3: a default argument that is not a literal'),
    ("a store into weaver_board's member", "def f():\n    weaver_board.ARGUMENTS['flush'] = ()", 'line 4: an assignment by subscript into the attribute ARGUMENTS'),
    ("a store into the board's attribute", 'def f(board):\n    board.outstanding[0] = 1', 'line 4: an assignment by subscript into the attribute outstanding'),
    ('except as a name of two underscores', 'def f():\n    try:\n        return 1\n    except ValueError as __e:\n        return 2', 'line 6: the name __e begins with two underscores'),
    ('a match capture of two underscores', 'def f(x):\n    match x:\n        case [*__r]:\n            return 1', 'line 5: the name __r begins with two underscores'),
    ('a match as of two underscores', 'def f(x):\n    match x:\n        case _ as __x:\n            return 1', 'line 5: the name __x begins with two underscores'),
    ('a mapping rest of two underscores', 'def f(x):\n    match x:\n        case {**__m}:\n            return 1', 'line 5: the name __m begins with two underscores'),
    ('a nested function of two underscores, never read', 'def f():\n    def __g():\n        return 1\n    return 2', 'line 4: the name __g begins with two underscores'),
    ('a type parameter', 'def f[T](x):\n    return x', 'line 3: a type parameter'),
    ('a type parameter of two underscores', 'def f[__T](x):\n    return x', 'line 3: a type parameter'),
    ("a nested function's parameter spec", 'def f():\n    def g[**P]():\n        return 1\n    return g', 'line 4: a type parameter'),
    ("a plus sign", "X = +1", "line 3: the constant X is not a literal"),
    ("a second minus", "X = --1", "line 3: the constant X is not a literal"),
    ("a minus over True", "X = -True", "line 3: the constant X is not a literal"),
    ("a minus over a string", "X = -'a'", "line 3: the constant X is not a literal"),
    ("a second minus in a tuple", "X = (1, --2)", "line 3: the constant X is not a literal"),
    ("a list deep in a constant", "X = ((1, 2), ((3, [4]),))", "line 3: the constant X is not a literal"),
    ("a call deep in a constant", "X = ((1, 2), ((3, len('x')),))", "line 3: the constant X is not a literal"),
    ("a list deep in a default", "def f(x=((1, ([2],)),)):\n    return x", "line 3: a default argument that is not a literal"),
    ("a call deep in a default", "def f(*, x=((1, (list(),)),)):\n    return x", "line 3: a default argument that is not a literal"),
]:
    said = grammar(small(body))
    check("the grammar refuses %s, naming the line (%r)" % (name, said), said == refusal)
check("one leading minus over an integer or a float is taken, alone and in a tuple",
      grammar(small("X = -1\nY = -1.5\nZ = (1, -2, -0.5)\nW = 18446744073709551615")) == "")
check("a tuple default and an attribute read are taken",
      grammar(small("def f(board, x=(1, 2)):\n    return board.seated()")) == "")
check("literal defaults are taken: a string, a negative number, None, a tuple of these",
      grammar(small("def f(a='s', b=-1, c=None, *, d=(1, -2.5, 'x')):\n    return a")) == "")
check("a tuple of tuples is taken as a constant, to depth",
      grammar(small("X = ((1, 2), (3, 4))\nY = (((-1, 'a'), ()), (((None,),),))")) == "")
check("a tuple of tuples is taken as a default argument",
      grammar(small("def f(a=((1, 2),), *, b=(((-2.5,), ()),)):\n    return a")) == "")
check("a store into a local list is taken", grammar(small('def f():\n    seen = [0]\n    seen[0] = 1\n    return seen')) == "")
bom = wire("x", "bom.py")
with open(bom, "wb") as f:
    f.write(b'\xef\xbb\xbf"""w"""\nimport weaver_board\n\ndef on_turn(board, text):\n    board.refuse()\n')
try:
    runner.load(bom)
    bom_said = ""
except runner.Grammar as e:
    bom_said = str(e)
check("a UTF-8 wire file that opens with a byte-order mark is taken (%r)" % bom_said, bom_said == "")
latin = wire("x", "latin.py")
with open(latin, "wb") as f:
    f.write(b'# -*- coding: latin-1 -*-\n"""caf\xe9"""\n\ndef on_turn(board, text):\n    board.refuse()\n')
try:
    runner.load(latin)
    latin_said = ""
except runner.Grammar as e:
    latin_said = str(e)
check("a wire file that is not UTF-8 is refused, whatever its coding line names (%r)" % latin_said,
      latin_said.startswith("the wire file is not UTF-8"))
cookie = wire("x", "cookie.py")
with open(cookie, "wb") as f:
    f.write(b'# -*- coding: latin-1 -*-\n"""w"""\nimport weaver_board\nX = "caf\xc3\xa9"\n\n'
            b'def on_turn(board, text):\n    board.refuse()\n')
_, cookie_turn = runner.load(cookie)
check("a UTF-8 wire file is read as UTF-8 whatever its coding line names",
      cookie_turn.__globals__["X"] == "caf\u00e9")

# 2. The file is read once: the digest is of the bytes compiled.
path = wire(GOOD.replace("LIMIT = 600", "LIMIT = 601"), "once.py")
real_check = runner.check_grammar


def rewrite_then_check(tree):
    # After the read, the file on disk changes: a second read would compile this.
    with open(path, "w") as f:
        f.write(GOOD.replace("LIMIT = 600", "LIMIT = 999"))
    return real_check(tree)


runner.check_grammar = rewrite_then_check
try:
    digest, on_turn = runner.load(path)
finally:
    runner.check_grammar = real_check
check("the wires are compiled from the bytes first read, not from the path again",
      on_turn.__globals__["LIMIT"] == 601)
check("the digest is the sha256 of those bytes",
      digest == hashlib.sha256(GOOD.replace("LIMIT = 600", "LIMIT = 601").encode()).hexdigest())


# 3. Serving: the hello, the passes, and the wires' own failures (section 7).
def harness_pair():
    loop_end, harness = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
    harness.settimeout(5)
    loop_end.settimeout(5)
    return loop_end, harness


def frame(harness):
    return wb.read_frame(wb.recv_frame(harness))


def send(harness, value):
    wb.send_frame(harness, json.dumps(value).encode())


def served(on_turn, script):
    """Run serve() on the loop's end in a thread, the harness's side scripted here."""
    loop_end, harness = harness_pair()
    err = io.StringIO()
    result = {}

    def go():
        # The runner's process ends at serve's return, and its end of the pair with it:
        # the harness's side then reads an end of file, never a read that timed out.
        try:
            result.update(rc=runner.serve(loop_end, "d" * 64, on_turn, err))
        finally:
            loop_end.close()

    worker = threading.Thread(target=go)
    worker.start()
    try:
        seen = script(harness)
    except (wb.Closed, wb.Refused, OSError) as e:
        # The harness's side met something its script did not: the check fails by name.
        seen = "the harness's side raised %s: %s" % (type(e).__name__, e)
        print("     " + seen)
    finally:
        harness.close()
        worker.join(10)
    return seen, result.get("rc"), err.getvalue()


def typed(err):
    """Every line the runner wrote, each one ASCII JSON object carrying a loop word, or
    None where any line is not."""
    out = []
    for line in err.splitlines():
        try:
            value = json.loads(line)
        except ValueError:
            return None
        if not line.isascii() or not isinstance(value, dict) or not isinstance(value.get("loop"), str):
            return None
        out.append(value)
    return out


def ended(passes, ended_by_end, refused):
    return {"loop": "end", "passes": passes, "ended": ended_by_end, "refused": refused}


# A decode's generation, as the harness returns it (the contract's section 2.2).
GENERATION = {"decode": 1, "text": "the answer", "finish": "completed", "resident": 7, "capacity": 100,
              "cut": None}


def at_end(harness):
    """True where the harness's side reads an end of file: not a frame, and not a timeout."""
    try:
        data, _, _, _ = harness.recvmsg(wb.ENVELOPE)
    except OSError as e:
        print("     the read raised %s, no end of file" % type(e).__name__)
        return False
    return data == b""


_, on_turn = runner.load(wire(GOOD))


def two_passes(harness):
    seen = [frame(harness)]
    send(harness, {"kind": "pass", "pass": 1, "text": "hello"})
    seen.append(frame(harness))
    send(harness, {"kind": "return", "pass": 1, "tag": 0, "value": True})
    seen.append(frame(harness))
    send(harness, {"kind": "return", "pass": 1, "tag": 1, "value": GENERATION})
    seen.append(frame(harness))
    send(harness, {"kind": "pass", "pass": 2, "text": "again"})
    seen.append(frame(harness))
    send(harness, {"kind": "return", "pass": 2, "tag": 0, "value": False})
    seen.append(frame(harness))
    return seen


seen, rc, err = served(on_turn, two_passes)
check("the hello carries the version and the digest", seen[0] == {"kind": "hello", "version": "weaver-loop/8", "wires_sha256": "d" * 64})
check("pass 1: the wires ask seated, then decode the text, then end naming that decode",
      seen[1] == {"kind": "ask", "pass": 1, "tag": 0, "ask": "seated"}
      and seen[2] == {"kind": "ask", "pass": 1, "tag": 1, "ask": "decode",
                      "delta": [{"role": "user", "content": [{"type": "text", "text": "hello"}]}],
                      "sampling": None, "adapter": None, "scale": None}
      and seen[3] == {"kind": "ask", "pass": 1, "tag": 2, "ask": "end", "reply": {"decode": 1}})
check("pass 2: tags start again at 0, and the wires refuse",
      seen[4] == {"kind": "ask", "pass": 2, "tag": 0, "ask": "seated"} and seen[5] == {"kind": "refuse", "pass": 2})
check("the harness's end closing ends the runner with 0 and one end line counting the passes (%r)" % err,
      rc == 0 and typed(err) == [ended(2, 1, 1)])


def one_pass(harness):
    frame(harness)
    send(harness, {"kind": "pass", "pass": 1, "text": "x"})
    seen = [frame(harness)]
    send(harness, {"kind": "pass", "pass": 2, "text": "y"})
    seen.append(frame(harness))
    return seen


def raising(board, text):
    raise ValueError("the wires failed")


seen, rc, err = served(raising, one_pass)
check("on_turn raising refuses the pass, names it, and the next pass still runs",
      seen == [{"kind": "refuse", "pass": 1}, {"kind": "refuse", "pass": 2}] and rc == 0
      and typed(err) == [{"loop": "refused", "pass": 1, "reason": "ValueError: the wires failed"},
                         {"loop": "refused", "pass": 2, "reason": "ValueError: the wires failed"},
                         ended(2, 0, 2)])


def raising_long(board, text):
    raise ValueError("x" * 100000)


seen, rc, err = served(raising_long, one_pass)
said = (typed(err) or [{}])[0].get("reason", "")
check("a reason past REASON_MOST is cut there and says so, and the line stays one typed line",
      seen[0] == {"kind": "refuse", "pass": 1} and rc == 0
      and said == "ValueError: " + "x" * (runner.REASON_MOST - 12)
      + " ... (cut at %d of %d characters)" % (runner.REASON_MOST, 100012)
      and all(len(line) < 2 * runner.REASON_MOST for line in err.splitlines()))


def returning(board, text):
    board.seated


seen, rc, err = served(returning, one_pass)
check("on_turn returning without ending its pass refuses it",
      seen[0] == {"kind": "refuse", "pass": 1}
      and typed(err)[0] == {"loop": "refused", "pass": 1, "reason": "Limit: on_turn returned without ending its pass"})


def raising_with_two_out(board, text):
    board.ask("seated")
    board.ask("first_turn")
    raise ValueError("mid-flight")


def answers_then_reads(harness):
    frame(harness)
    send(harness, {"kind": "pass", "pass": 1, "text": "x"})
    seen = [frame(harness), frame(harness)]
    send(harness, {"kind": "return", "pass": 1, "tag": 0, "value": True})
    send(harness, {"kind": "return", "pass": 1, "tag": 1, "value": False})
    seen.append(frame(harness))
    return seen


seen, rc, err = served(raising_with_two_out, answers_then_reads)
check("a raise with asks outstanding reads their returns before it refuses",
      [f["kind"] for f in seen] == ["ask", "ask", "refuse"])


def after_turn_raising(board, text):
    board.turn([{"role": "user", "content": [{"type": "text", "text": text}]}])
    raise ValueError("late")


def two_turns(harness):
    """Two passes, each answering the wires' one decode, and the frames each sent."""
    frame(harness)
    seen = []
    for number, text in ((1, "x"), (2, "y")):
        send(harness, {"kind": "pass", "pass": number, "text": text})
        seen.append(frame(harness))
        send(harness, {"kind": "return", "pass": number, "tag": 0, "value": GENERATION})
        seen.append(frame(harness))
    return seen


seen, rc, err = served(after_turn_raising, two_turns)
check("a raise after the turn sends nothing more, and says so",
      isinstance(seen, list) and [f.get("ask") for f in seen] == ["decode", "end", "decode", "end"]
      and typed(err) == [{"loop": "raised", "pass": 1, "reason": "on_turn raised after the pass ended: ValueError: late"},
                         {"loop": "raised", "pass": 2, "reason": "on_turn raised after the pass ended: ValueError: late"},
                         ended(2, 2, 0)])


def refuse_then_raise(board, text):
    board.refuse()
    raise ValueError("after the refuse")


seen, rc, err = served(refuse_then_raise, one_pass)
check("a raise after the wires' own refuse is counted refused, not ended (%r)" % err[-80:],
      seen == [{"kind": "refuse", "pass": 1}, {"kind": "refuse", "pass": 2}] and typed(err)[-1] == ended(2, 0, 2))


def raising_unicode(board, text):
    raise ValueError("caf\u00e9 \u2028 \U0001F600")


seen, rc, err = served(raising_unicode, one_pass)
check("a reason outside ASCII is written as ASCII JSON, read back whole (%r)" % err[:80],
      err.isascii() and (typed(err) or [{}])[0].get("reason") == "ValueError: caf\u00e9 \u2028 \U0001F600")


def limit_between_passes(raw):
    # The runner's thread alone: the pass frame meets the interpreter's limit as it parses.
    if threading.current_thread() is not threading.main_thread() and b'"kind": "pass"' in raw:
        raise RecursionError()
    return real_read_between(raw)


def sends_one_pass(harness):
    frame(harness)
    send(harness, {"kind": "pass", "pass": 1, "text": "x"})
    return "closed" if at_end(harness) else "no end of file"


real_read_between = wb.read_frame
wb.read_frame = limit_between_passes
try:
    seen, rc, err = served(on_turn, sends_one_pass)
finally:
    wb.read_frame = real_read_between
check("a frame between passes that meets the interpreter's limits ends the runner with 1, one broken line (%r)"
      % err,
      rc == 1 and seen == "closed"
      and typed(err) == [{"loop": "broken",
                          "reason": "a frame between passes met the interpreter's limits: RecursionError: "}])


class Shut(io.StringIO):
    def write(self, text):
        raise ValueError("I/O operation on closed file")


loop_end, harness = harness_pair()
shut_result = {}


def shut_serve():
    try:
        shut_result["rc"] = runner.serve(loop_end, "d" * 64, raising, Shut())
    except BaseException as e:
        shut_result["raised"] = type(e).__name__
    finally:
        loop_end.close()


shut_worker = threading.Thread(target=shut_serve)
shut_worker.start()
try:
    shut_seen = one_pass(harness)
except (wb.Closed, wb.Refused, OSError) as e:
    shut_seen = str(e)
harness.close()
shut_worker.join(10)
check("a standard error that cannot be written is let go: the passes are refused and the runner ends 0",
      shut_seen == [{"kind": "refuse", "pass": 1}, {"kind": "refuse", "pass": 2}] and shut_result == {"rc": 0})


def wrong_between(harness):
    frame(harness)
    send(harness, {"kind": "return", "pass": 1, "tag": 0, "value": None})
    return None


seen, rc, err = served(on_turn, wrong_between)
check("a frame other than pass between passes ends the runner with 1, one broken line (%r)" % err,
      rc == 1 and typed(err) == [{"loop": "broken", "reason":
                                  "the harness broke the contract: a frame of the kind 'return' between passes"}])


def skipped_pass(harness):
    frame(harness)
    send(harness, {"kind": "pass", "pass": 2, "text": "x"})
    return None


seen, rc, err = served(on_turn, skipped_pass)
check("a pass numbered out of order ends the runner with 1",
      rc == 1 and len(typed(err)) == 1 and typed(err)[0]["loop"] == "broken" and "not pass 1" in typed(err)[0]["reason"])


def broken_return(harness):
    frame(harness)
    send(harness, {"kind": "pass", "pass": 1, "text": "x"})
    frame(harness)
    harness.sendmsg([b'{"kind":"return","pass":1,"tag":0,"value":true,"value":false}'])
    return None


seen, rc, err = served(on_turn, broken_return)
lines = typed(err) or [{}]
check("a broken return inside a pass ends the runner with 1, named (%r)" % err,
      rc == 1 and len(lines) == 1 and lines[0].get("loop") == "broken" and lines[0].get("pass") == 1
      and lines[0]["reason"].startswith("the seam broke: ") and "named twice" in lines[0]["reason"])


def cut_series(harness):
    frame(harness)
    send(harness, {"kind": "pass", "pass": 1, "text": "x"})
    frame(harness)
    # A preamble and the first of its two slices, then the harness's end closes.
    harness.sendmsg([b'{"segments":2,"bytes":131072}'])
    harness.sendmsg([b"y" * wb.ENVELOPE])
    return None


seen, rc, err = served(on_turn, cut_series)
lines = typed(err) or [{}]
check("a close inside a segment series is a breach: the runner ends with 1, not the clean end (%r)" % err,
      rc == 1 and len(lines) == 1 and lines[0].get("loop") == "broken" and lines[0].get("pass") == 1
      and "closed inside a segment series" in lines[0]["reason"])


# 3a. A limit of the interpreter's met while a return parses loses no frame (act 2,
# section 9, item 1): the runner's refusal reads the kept frame, and the next pass runs.
real_read = wb.read_frame
limit_calls = []


def limit_on_the_wait(raw):
    # Armed by the wires. The first call is recv_frame's look for a preamble, the second
    # the wait's parse, the third the runner's own read as it refuses.
    # The harness's side reads through this module too, on the main thread.
    if limit_calls and threading.current_thread() is not threading.main_thread():
        limit_calls.append(raw)
        if len(limit_calls) == 3:
            raise MemoryError()
    return real_read(raw)


def limited(board, text):
    if text == "y":
        board.refuse()
        return
    tag = board.ask("seated")
    limit_calls.append("armed")
    board.wait(tag)


def answers_one(harness):
    frame(harness)
    send(harness, {"kind": "pass", "pass": 1, "text": "x"})
    seen = [frame(harness)]
    send(harness, {"kind": "return", "pass": 1, "tag": 0, "value": True})
    seen.append(frame(harness))
    send(harness, {"kind": "pass", "pass": 2, "text": "y"})
    seen.append(frame(harness))
    return seen


wb.read_frame = limit_on_the_wait
try:
    seen, rc, err = served(limited, answers_one)
finally:
    wb.read_frame = real_read
check("a MemoryError while a return parses in the wires refuses the pass, the frame kept and read by the"
      " runner, and the next pass runs (%r)" % err,
      seen == [{"kind": "ask", "pass": 1, "tag": 0, "ask": "seated"}, {"kind": "refuse", "pass": 1},
               {"kind": "refuse", "pass": 2}]
      and typed(err) == [{"loop": "refused", "pass": 1, "reason": "MemoryError: "}, ended(2, 0, 2)]
      # armed, then pass 1's look, the wait's parse that met the limit, and the runner's
      # read of the same kept bytes (one object, never read again), then pass 2's look and parse
      and len(limit_calls) == 6 and limit_calls[2] is limit_calls[3])

# 3b. A wire file's own mistake refuses its pass, and the next pass runs (point 1), as does
# its SystemExit (point 4).
class Unprintable(Exception):
    def __str__(self):
        raise RuntimeError("no text")


def mistaken(kind):
    def on_turn(board, text):
        if text == "y":
            board.refuse()
        elif kind == "empty delta":
            board.turn([])
        elif kind == "the role assistant":
            board.turn([{"role": "assistant", "content": [{"type": "text", "text": "x"}]}])
        elif kind == "an unlisted ask":
            board.ask("seed")
        elif kind == "an argument named ask":
            board.ask("seated", ask="decode", delta=[{"role": "user", "content": [{"type": "text", "text": "x"}]}])
        elif kind == "keep -1":
            board.flush(-1)
        elif kind == "SystemExit":
            raise SystemExit(0)
        elif kind == "KeyboardInterrupt":
            raise KeyboardInterrupt()
        elif kind == "BaseException":
            raise BaseException("x")
        elif kind == "check_delta called by the wires":
            wb.check_delta([])
        elif kind == "Refused raised by the wires":
            raise wb.Refused("x")
        elif kind == "Closed raised by the wires":
            raise wb.Closed()
        elif kind == "an exception whose text raises":
            raise Unprintable()
        elif kind == "a lone surrogate in a turn":
            board.turn([{"role": "user", "content": [{"type": "text", "text": chr(0xD800)}]}])
    return on_turn


for kind in ("empty delta", "the role assistant", "an unlisted ask", "an argument named ask", "keep -1", "SystemExit",
             "KeyboardInterrupt", "BaseException", "a lone surrogate in a turn",
             "check_delta called by the wires", "Refused raised by the wires", "Closed raised by the wires",
             "an exception whose text raises"):
    seen, rc, err = served(mistaken(kind), one_pass)
    lines = typed(err) or [{}]
    check("a wire file's %s refuses its pass, nothing else sent, and the next pass runs (%r)" % (kind, err[:90]),
          seen == [{"kind": "refuse", "pass": 1}, {"kind": "refuse", "pass": 2}] and rc == 0
          and lines[0].get("loop") == "refused" and lines[0].get("pass") == 1 and lines[1:] == [ended(2, 0, 2)])

seen, rc, err = served(mistaken("an exception whose text raises"), one_pass)
check("an exception whose text raises is named by its type alone (%r)" % err[:80],
      (typed(err) or [{}])[0] == {"loop": "refused", "pass": 1, "reason": "Unprintable"})


# 3c. A breach the board met ends the runner, though the wires catch it and go on.
def caught(board, text):
    try:
        board.seated()
    except wb.Refused:
        pass
    try:
        board.refuse()
    except wb.Limit:
        pass


def bad_return(harness):
    seen = [frame(harness)]
    send(harness, {"kind": "pass", "pass": 1, "text": "x"})
    seen.append(frame(harness))
    send(harness, {"kind": "return", "pass": 1, "tag": 7, "value": True})
    # The runner ends at the breach: its end closes, an end of file, not a read that waits
    # out its timeout (act 2, section 9, finding 14).
    seen.append("closed" if at_end(harness) else "no end of file")
    return seen


seen, rc, err = served(caught, bad_return)
check("a wire file that catches the board's true Refused and goes on still ends the runner with 1, named (%r)"
      % err[:120],
      rc == 1 and seen[-1] == "closed"
      and typed(err) == [{"loop": "broken", "pass": 1,
                          "reason": "the seam broke: a return for pass 1 and tag 7 out of order"}])


def caught_returns(board, text):
    try:
        board.seated()
    except wb.Refused:
        return


seen, rc, err = served(caught_returns, bad_return)
check("a wire file that catches the board's true Refused and returns still ends the runner with 1 (%r)" % err[:120],
      rc == 1 and seen[-1] == "closed" and [line["loop"] for line in typed(err)] == ["broken"])


# 4. As deployed: python3 -I -B -S runner.py with the pair at descriptor 3.
# posix_spawn's dup2 action lands the pair at descriptor 3 without close-on-exec, and every
# other descriptor of this process is close-on-exec. The source sits above 3, so the dup2
# never meets itself.
loop_end, harness = harness_pair()
child_end = fcntl.fcntl(loop_end.fileno(), fcntl.F_DUPFD_CLOEXEC, 10)
loop_end.close()
wire_path = wire(GOOD, "deployed.py")
said_read, said_write = os.pipe2(os.O_CLOEXEC)
pid = os.posix_spawn("/usr/bin/python3",
                     ["/usr/bin/python3", "-I", "-B", "-S", os.path.join(HERE, "runner.py"), wire_path],
                     os.environ, file_actions=[(os.POSIX_SPAWN_DUP2, child_end, 3),
                                               (os.POSIX_SPAWN_DUP2, said_write, 2)])
os.close(child_end)
os.close(said_write)
try:
    hello = frame(harness)
    send(harness, {"kind": "pass", "pass": 1, "text": "deployed"})
    asked = frame(harness)
    send(harness, {"kind": "return", "pass": 1, "tag": 0, "value": True})
    turned = frame(harness)
    send(harness, {"kind": "return", "pass": 1, "tag": 1, "value": GENERATION})
    ending = frame(harness)
except (wb.Closed, wb.Refused, OSError) as e:
    print("     the harness's side raised %s: %s" % (type(e).__name__, e))
    hello, asked, turned, ending = {}, {}, {"delta": [{"content": [{"text": None}]}]}, {}
harness.close()
with os.fdopen(said_read, "rb") as f:
    deployed_said = f.read().decode("ascii", "replace")
rc = os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1])
check("as deployed, the runner finds weaver_board beside itself under -I -S and serves descriptor 3,"
      " handed non-blocking as harness_pair leaves it",
      hello.get("wires_sha256") == hashlib.sha256(GOOD.encode()).hexdigest()
      and asked.get("ask") == "seated" and turned["delta"][0]["content"][0]["text"] == "deployed"
      and ending.get("reply") == {"decode": 1} and rc == 0
      and typed(deployed_said) == [ended(1, 1, 0)])
p = subprocess.run(["/usr/bin/python3", "-I", "-B", "-S", os.path.join(HERE, "runner.py")], capture_output=True)
check("with no wire file it prints its usage as a start line and exits 2",
      p.returncode == 2 and json.loads(p.stderr) == {"loop": "start", "reason": "usage: runner.py <wire file>"})
p = subprocess.run(["/usr/bin/python3", "-I", "-B", "-S", os.path.join(HERE, "runner.py"),
                    wire(GOOD.replace("import re", "import os"), "bad.py")], capture_output=True)
check("a wire file outside the grammar exits 1 before any socket, naming the line",
      p.returncode == 1 and json.loads(p.stderr) == {
          "loop": "start", "reason": "line 4: import os is not import weaver_board, json or re, whole"})

# Two failures before the hello is through: each a typed start line and exit 1, never a
# traceback (the Planner's point (s), 2026-11-26).
loop_end, harness = harness_pair()
harness.close()
err = io.StringIO()
rc = runner.serve(loop_end, "d" * 64, raising, err)
loop_end.close()
said = typed(err.getvalue())
check("a hello that cannot be sent is a start line naming it, and exit 1",
      rc == 1 and said is not None and len(said) == 1 and said[0].get("loop") == "start"
      and said[0].get("reason", "").startswith("the hello could not be sent: Closed: "))
good_wires = wire(GOOD, "fd3.py")
for row, redirect in (("a regular file", '3<"$2"'), ("closed", "3<&-")):
    p = subprocess.run(["/bin/sh", "-c", 'exec %s; exec /usr/bin/python3 -I -B -S "$1" "$2"' % redirect, "sh",
                        os.path.join(HERE, "runner.py"), good_wires], capture_output=True)
    lines = p.stderr.decode("ascii", "replace").splitlines()
    first = json.loads(lines[0]) if len(lines) == 1 else {}
    check("descriptor 3 %s is a start line naming it, and exit 1, no traceback" % row,
          p.returncode == 1 and first.get("loop") == "start"
          and first.get("reason", "").startswith("descriptor 3 is not the loop's end of a socket pair: OSError"))

print("== %d passed, %d failed" % (passed, len(failed)))
sys.exit(1 if failed else 0)
