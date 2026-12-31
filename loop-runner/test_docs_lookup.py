"""test_docs_lookup: the library's docs lookup loop and its control against
Loops/docs-lookup-loop.md, standard library only. Run as
python3 -I -B test_docs_lookup.py; exits 1 on a run with a failure.

Each case runs a wire file under the runner's own load and serve, over a socket pair
whose other end answers from a script and keeps every ask. The tool results are written
here in the shapes the gate's and the coordinator loop's code gives them: shell-con's
answer object, compact and in its member order, and the coordinator loop's sentence for
an outcome that is no result."""
import importlib.util
import io
import json
import os
import re
import socket
import sys
import threading

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("runner", os.path.join(HERE, "runner.py"))
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)
wb = runner.board_module()
LOOKUP = os.path.join(HERE, "library", "docs-lookup.py")
CONTROL = os.path.join(HERE, "library", "docs-lookup-control.py")

failed = []
passed = 0


def check(name, ok):
    global passed
    if ok:
        passed += 1
        print("ok   " + name)
    else:
        failed.append(name)
        print("FAIL " + name)


# ---- The stand-in seat.

CLEAN = {"resident_before": 900, "resident_after": 0}
SEATED = {"resident_before": 900, "resident_after": 340}


def generation(n, text, cut=None):
    return {"decode": n, "text": text, "finish": "completed", "resident": 400, "capacity": 8192, "cut": cut}


def drive(path, request, script):
    """One pass of the wire file at path. script maps an ask, or a query's name, to its
    answers in order, the last standing for every later one. Gives the asks as short
    tuples, the tags in order, and what the runner said."""
    digest, on_turn = runner.load(path)
    script = {ask: list(answers) for ask, answers in script.items()}
    loop_end, seat = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
    seat.settimeout(20)
    err = io.StringIO()
    thread = threading.Thread(target=runner.serve, args=(loop_end, digest, on_turn, err))
    thread.start()
    asks, tags = [], []
    try:
        wb.recv_frame(seat)
        wb.send_frame(seat, wb.encode({"kind": "pass", "pass": 1, "text": request}))
        while True:
            frame = json.loads(wb.recv_frame(seat))
            if frame["kind"] == "refuse":
                asks.append("refuse")
                break
            ask = frame["ask"]
            tags.append((frame["tag"], ask))
            if ask == "end":
                asks.append(("end", frame["reply"]))
                break
            if ask == "query":
                asks.append(("query", frame["name"], frame["params"]))
                ask = frame["name"]
            elif ask == "decode":
                if [frame["sampling"], frame["adapter"], frame["scale"]] != [None, None, None]:
                    asks.append("a decode with settings of its own")
                asks.append(("decode", [(m["role"], [b["text"] for b in m["content"]]) for m in frame["delta"]]))
            elif ask == "flush":
                asks.append(("flush", frame["keep"], frame["scale"]))
            else:
                asks.append(ask)
            answers = script[ask]
            value = answers.pop(0) if len(answers) > 1 else answers[0]
            wb.send_frame(seat, wb.encode({"kind": "return", "pass": 1, "tag": frame["tag"], "value": value}))
    finally:
        seat.close()
        thread.join(20)
        loop_end.close()
    return asks, tags, err.getvalue()


# ---- The tool results, in the shapes the code gives them.

def ran(stderr="", stdout="", end='"exit":1', dropped=0, more=""):
    """shell-con's answer for a program that ended, or, with another end, was killed."""
    return ('{"id":"0123456789abcdef",%s,"stdout":%s,"stderr":%s,"stdout_dropped":0,"stderr_dropped":%d%s,"wall_ms":41}'
            % (end, json.dumps(stdout, ensure_ascii=False), json.dumps(stderr, ensure_ascii=False), dropped, more))


def killed(sentence, by):
    return sentence + ". Partial output before the kill:\n" + ran("half a line", end='"by":"%s"' % by)


def result(content):
    return {"columns": ["content"], "rows": [[content]], "more": False}


SITE = "/opt/x/lib/python3.10/site-packages/"
COLUMNS = ["name", "kind", "package", "version", "signature", "aliases", "body", "exact"]


def traceback(line, *frames):
    said = 'Traceback (most recent call last):\n  File "/tmp/.weaver-request.py", line 7, in <module>\n    out = run()\n'
    for path, function in frames:
        said += '  File "%s", line 9, in %s\n    inner()\n' % (path, function)
    return said + line + "\n"


def row(name, package="pandas", signature="def f(a)", aliases=None, body="What it does.", version="2.0.3"):
    return [name, "function", package, version, signature, aliases, body, 0]


def rows(*held):
    return {"columns": COLUMNS, "rows": list(held), "more": False}


NONE = rows()
TO_CSV = traceback("TypeError: NDFrame.to_csv() got an unexpected keyword argument 'line_terminator'")
TO_CSV_ROW = row("pandas.core.generic.NDFrame.to_csv", signature="def to_csv(self, lineterminator=None)",
                 body="Write object to a comma-separated values (csv) file.")
REPLY = "Here it is.\n```python\nimport pandas as pd\n```\nDone."
REQUEST = "Write f()."
TOLD = {"exit": "it ended with exit status 1.", "signal": "it was ended by signal 11.",
        "clock": "it ran past its time limit and was killed."}


def script(content=None, docs=(NONE,), first=REPLY, flushes=(CLEAN,), seated=False, cut=None,
           second="fixed"):
    return {"seated": [seated], "flush": list(flushes),
            "decode": [first if isinstance(first, dict) else generation(1, first, cut),
                       second if isinstance(second, dict) else generation(2, second)],
            "last_tool_result": [result(content)], "find_docs": list(docs)}


def second(asks):
    """The second decode's user text, or None where no second decode was asked."""
    decodes = [a for a in asks if a[0] == "decode"]
    return decodes[1][1][-1][1][0] if len(decodes) == 2 else None


def searched(asks):
    return [a[2]["q"] for a in asks if a[:2] == ("query", "find_docs")]


def names(*held):
    """The MATCH text for a name, or a name inside a package."""
    return " AND ".join('{name aliases} : "%s"' % name for name in held)


FIRST = [("system", [""]), ("user", [REQUEST])]
ONE_DECODE = ["seated", ("flush", 0, None), ("decode", FIRST), ("query", "last_tool_result", {}), ("end", {"decode": 1})]

# 1. Both files are wire files, as an install's load takes them, and they are one file but
# for the docstring and one constant.
sources = {}
for path in (LOOKUP, CONTROL):
    base = os.path.basename(path)
    data = open(path, "rb").read()
    try:
        digest, _ = runner.load(path)
    except runner.Grammar as e:
        digest = str(e)
    check("%s loads under the runner's grammar" % base, re.fullmatch("[0-9a-f]{64}", digest) is not None)
    check("%s is ASCII and opens with its docstring" % base, data.isascii() and data.startswith(b'"""'))
    sources[path] = data[data.index(b'"""', 3) + 3:]
shown, withheld = b"\nSHOW_HITS = True\n", b"\nSHOW_HITS = False\n"
check("the two files are one, byte for byte, past the docstring but for SHOW_HITS",
      sources[LOOKUP].count(shown) == 1 and sources[LOOKUP].replace(shown, withheld) == sources[CONTROL])

# 2. The outcomes, each against tool.call.completed's reading (docs-lookup-loop.md 2.03): what the
# loop reads as a failure is what the record marks as one, and it says nothing of the rest.
GONE = "the command was killed by the operator's stop"
OUTCOMES = (
    ("a program that ended with status 0", {"outcome": "result"}, ran(end='"exit":0'), None),
    ("a program that ended with status 1", {"outcome": "result"}, ran("boom"), "exit"),
    ("a program ended by a signal of its own", {"outcome": "result"}, ran("boom", end='"signal":11'), "signal"),
    ("a file written", {"outcome": "result"},
     '{"id":"0123456789abcdef","path":"a.py","bytes":8,"sha256":"' + "0" * 64 + '"}', None),
    ("a call refused", {"outcome": "refused"},
     'the call was refused: {"id":null,"word":"busy","detail":"a request already runs"}', None),
    ("a call errored", {"outcome": "errored"},
     'the tool machinery failed: {"id":"0123456789abcdef","word":"start_failed","detail":"no file"}', None),
    ("a call the clock killed", {"outcome": "killed", "by": "clock"},
     killed("the command ran past the clock and was killed", "clock"), "clock"),
    ("a call the clock killed with nothing printed", {"outcome": "killed", "by": "clock"},
     "the command ran past the clock and was killed, with no output before the kill", "clock"),
    ("a call the stop killed", {"outcome": "killed", "by": "cancel"}, killed(GONE, "cancel"), None),
    ("a call the unload killed", {"outcome": "killed", "by": "unload"},
     killed("the command was interrupted by the agent's unload", "unload"), None),
    ("a call contained after the state flow failed", {"outcome": "killed", "by": "flow_failure"},
     killed("the command was contained after the agent's state flow failed", "unload"), None),
    ("a call open when the gate failed", {"outcome": "killed", "by": "fault"},
     "the gate failed with the command open, and its outcome is unknown, with no output before the kill", None),
)


def marked(completed, content):
    """tool.call.completed's reading, as the trace's reader takes it: a failure or not."""
    if completed["outcome"] == "result":
        value = json.loads(content)
        return "signal" in value or value.get("exit", 0) != 0
    return completed["outcome"] == "killed" and completed["by"] == "clock"


for name, completed, content, told in OUTCOMES:
    asks, _, said = drive(LOOKUP, REQUEST, script(content))
    text = second(asks)
    if told is None:
        check("%s asks no second decode, as the record marks no failure" % name,
              asks == ONE_DECODE and not marked(completed, content))
    else:
        check("%s asks a second decode saying so, as the record marks a failure" % name,
              marked(completed, content) and text is not None
              and "\n\nThe last program you ran failed: " + TOLD[told] in text and asks[-1] == ("end", {"decode": 2}))

# The first outcome where the two readings differ: a turn whose tool time is used up runs no further
# call, so no second decode is asked, though the record marks the clock's kill.
content = killed("the turn's total tool time ran out and the command was killed", "clock")
asks, _, _ = drive(LOOKUP, REQUEST, script(content))
check("a call the turn's total tool time killed asks no second decode, though the record marks a failure",
      asks == ONE_DECODE and marked({"outcome": "killed", "by": "clock"}, content))

# The second one: a kill for memory, which leaves no error whose names could be looked up.
content = killed("the command ran out of memory and was killed; use less memory", "memory")
asks, _, _ = drive(LOOKUP, REQUEST, script(content))
check("a call killed for memory asks no second decode, though the record marks a failure",
      asks == ONE_DECODE)

# 3. Where the loop cannot say, the pass ends with its first decode.
for name, answer in (
        ("a query the member did not answer", None),
        ("a query refused", {"refused": "unknown-query"}),
        ("a turn with no tool result, an older turn's not answered", {"columns": ["content"], "rows": [], "more": False}),
        ("an answer past the query's bound", {"columns": ["content"], "rows": [], "more": True}),
        ("a tool result the election carried no text of", result(None)),
        ("a text that is no object", result("exit status 1")),
        ("a list", result('[{"id":"0","exit":1}]')),
        ("an object with no id", result('{"exit":1}')),
        ("an object with both ends", result('{"id":"0","exit":1,"signal":9}')),
        ("an exit that is no integer", result('{"id":"0","exit":true}')),
        ("a text nested past the interpreter's limits", result("[" * 60000)),
):
    asks, _, said = drive(LOOKUP, REQUEST, dict(script(), last_tool_result=[answer]))
    check("%s ends the pass with the first decode" % name, asks == ONE_DECODE and '"refused": 0' in said)

# 4. The whole pass, its asks in order and the second message to the byte.
MESSAGE = (REQUEST + "\n\nYour last answer was:\nimport pandas as pd"
           "\n\nThe last program you ran failed: it ended with exit status 1. The end of its error output:\n"
           + TO_CSV.rstrip() + "%s\n\nAnswer the request again, whole and corrected.")
HITS = ("\n\nThe documentation of the installed libraries for the names in that error:\n"
        "pandas.core.generic.NDFrame.to_csv (pandas 2.0.3)\ndef to_csv(self, lineterminator=None)\n"
        "Write object to a comma-separated values (csv) file.")
found = script(ran(TO_CSV), docs=(rows(TO_CSV_ROW),))


def whole(message, lead=(("system", [""]),), search=names("NDFrame.to_csv")):
    return ["seated", ("flush", 0, None), ("decode", list(lead) + [("user", [REQUEST])]),
            ("query", "last_tool_result", {}), ("query", "find_docs", {"q": search}),
            ("flush", 0, None), ("decode", list(lead) + [("user", [message])]), ("end", {"decode": 2})]


lookup, lookup_tags, _ = drive(LOOKUP, REQUEST, found)
control, control_tags, _ = drive(CONTROL, REQUEST, found)
check("the lookup loop's asks, in order, its second message holding the hit", lookup == whole(MESSAGE % HITS))
check("the control's asks, in order, its second message the same but for the hits", control == whole(MESSAGE % ""))
check("the two loops send each ask under the same tag, the second decode's among them",
      lookup_tags == control_tags and (6, "decode") in lookup_tags)
asks, _, _ = drive(LOOKUP, REQUEST, dict(found, seated=[True], flush=[SEATED]))
check("under a seated prompt neither decode leads with a system message", asks == whole(MESSAGE % HITS, lead=()))

# 5. Hits none, refused and unreadable: the second decode goes on, its message the control's.
for name, docs, count in (
        ("no row", (NONE,), 2),
        ("a refusal at the time bound", ({"refused": "interrupted"},), 2),
        ("no answer", (None,), 2),
        ("rows that do not bear the name", (rows(row("pandas.io.formats.to_csv_table")),), 2),
        ("a schema of other columns", ({"columns": ["title"], "rows": [["to_csv"]], "more": False},), 2),
        ("a refusal, then a row", ({"refused": "engine"}, rows(TO_CSV_ROW)), 2)):
    answered = len(docs) > 1
    asks, _, _ = drive(LOOKUP, REQUEST, script(ran(TO_CSV), docs=docs))
    check("%s: the second decode's message %s" % (name, "holds the hit" if answered else "is the control's"),
          second(asks) == MESSAGE % (HITS if answered else "")
          and searched(asks) == [names("NDFrame.to_csv"), names("to_csv")][:count])

# 6. The names sought, by the error's shape.
GENERIC = SITE + "pandas/core/generic.py"
for name, error, wanted in (
        ("a module's missing member", traceback("AttributeError: module 'scipy' has no attribute 'comb'"),
         [names("scipy.comb"), names("comb", "scipy"), names("comb")]),
        ("an object's missing member, inside the innermost library frame's package",
         traceback("AttributeError: 'DataFrame' object has no attribute 'append'", (GENERIC, "__getattr__")),
         [names("DataFrame.append"), names("append", "pandas"), names("append")]),
        ("a dotted class's missing member, inside the package it names",
         traceback("AttributeError: 'numpy.ndarray' object has no attribute 'append'"),
         [names("numpy.ndarray.append"), names("append", "numpy"), names("append")]),
        ("a class's missing member", traceback("AttributeError: type object 'Path' has no attribute 'walk'"),
         [names("Path.walk"), names("walk")]),
        ("an unexpected keyword", traceback("TypeError: read_csv() got an unexpected keyword argument 'sepp'"),
         [names("read_csv")]),
        ("a constructor's unexpected keyword names its class",
         traceback("TypeError: LinearRegression.__init__() got an unexpected keyword argument 'normalize'"),
         [names("LinearRegression")]),
        ("a missing argument", traceback("TypeError: DataFrame.drop() missing 1 required positional argument: 'x'"),
         [names("DataFrame.drop"), names("drop")]),
        ("too many arguments", traceback("TypeError: heatmap() takes 1 positional argument but 2 were given"),
         [names("heatmap")]),
        ("a built-in's keyword", traceback("TypeError: 'cmp' is an invalid keyword argument for sort()"),
         [names("sort")]),
        ("a name that does not import",
         traceback("ImportError: cannot import name 'joblib' from 'sklearn.externals' (unknown location)"),
         [names("sklearn.externals.joblib"), names("joblib", "sklearn"), names("joblib")]),
        ("a name from a module half imported",
         traceback("ImportError: cannot import name 'a' from partially initialized module 'm' (most likely ...)"),
         [names("m.a"), names("a", "m"), names("a")]),
        ("a module not installed", traceback("ModuleNotFoundError: No module named 'sklearn.cross_validation'"),
         [names("sklearn.cross_validation"), names("cross_validation", "sklearn"), names("cross_validation")]),
        ("a name not defined", traceback("NameError: name 'sqrt' is not defined. Did you mean: 'str'?"),
         [names("sqrt")]),
        ("no name in the line: the innermost library frame with a public name, then the outermost",
         traceback("KeyError: \"['b'] not found in axis\"", (SITE + "pandas/core/frame.py", "drop"),
                   (GENERIC, "_drop_axis"), (SITE + "pandas/core/indexes/__init__.py", "get_loc"), (GENERIC, "_x")),
         [names("get_loc", "pandas.core.indexes"), names("drop", "pandas.core.frame")]),
        ("a standard library's frame", traceback("ValueError: bad", ("/opt/x/lib/python3.10/json/decoder.py", "decode")),
         [names("decode", "json.decoder")]),
        ("the last traceback of a chain",
         traceback("NameError: name 'first' is not defined") + "\nDuring handling of the above exception, another"
         " exception occurred:\n\n" + traceback("NameError: name 'sqrt' is not defined"), [names("sqrt")]),
        ("a chain's earlier traceback gives no frame",
         traceback("KeyError: 'a'", (SITE + "pandas/core/frame.py", "drop")) + "\nDuring handling of the above"
         " exception, another exception occurred:\n\n" + traceback("KeyError: 'b'"), []),
        ("a user's own function inside another",
         traceback("TypeError: main.<locals>.inner() missing 1 required positional argument: 'x'"), []),
        ("no name at all", traceback("ZeroDivisionError: division by zero"), []),
        ("no traceback", "NameError: name 'sqrt' is not defined", []),
        ("a program that does not parse", '  File "/tmp/.weaver-request.py", line 1\n    x =\n       ^\nSyntaxError: invalid syntax', []),
        ("no error output", "", [])):
    asks, _, _ = drive(LOOKUP, REQUEST, script(ran(error)))
    same, _, _ = drive(CONTROL, REQUEST, script(ran(error)))
    check("%s seeks %s, and both loops decode again with one message" % (name, wanted or "nothing"),
          searched(asks) == wanted and asks == same and second(asks) is not None and "documentation" not in second(asks))

asks, _, _ = drive(LOOKUP, REQUEST, script(
    ran(traceback("AttributeError: module 'a' has no attribute 'b'", (SITE + "p/q.py", "f"), (SITE + "p/r.py", "g"),
                  (SITE + "p/s.py", "h")))))
check("at most five searches, the innermost frame's before the outermost's",
      searched(asks) == [names("a.b"), names("b", "a"), names("b"), names("h", "p.s"), names("f", "p.q")])
for line, defined in (("TypeError: solve() missing 1 required positional argument: 'b'", "def solve(a, b): pass"),
                      ("AttributeError: 'Tree' object has no attribute 'walk'", "class Tree: pass")):
    asks, _, _ = drive(LOOKUP, REQUEST, script(ran(traceback(line)), first="```python\n%s\n```" % defined))
    check("a name the reply's own code defines is not sought (%s)" % defined, searched(asks) == [] and second(asks))

for said in ("# def read_csv(path): the library's", "x = 1  # class read_csv", "print('def read_csv(')"):
    asks, _, _ = drive(LOOKUP, REQUEST, script(
        ran(traceback("TypeError: read_csv() got an unexpected keyword argument 'sepp'")), first="```python\n%s\n```" % said))
    check("a comment or a string that names a definition defines nothing (%s)" % said, searched(asks) == [names("read_csv")])
for defined in ("    def read_csv(path): pass", "async def read_csv(path): pass", "class  read_csv: pass"):
    asks, _, _ = drive(LOOKUP, REQUEST, script(
        ran(traceback("TypeError: read_csv() got an unexpected keyword argument 'sepp'")), first="```python\n%s\n```" % defined))
    check("a definition begins its line (%s)" % defined, searched(asks) == [])

METHOD = traceback("TypeError: LinearRegression.predict() missing 1 required positional argument: 'X'")
for defined, wanted in (("def predict(X): pass", [names("LinearRegression.predict"), names("predict")]),
                        ("class LinearRegression: pass", [])):
    asks, _, _ = drive(LOOKUP, REQUEST, script(ran(METHOD), first="```python\n%s\n```" % defined))
    check("a method is the reply's own where its class is, not where its name is (%s)" % defined, searched(asks) == wanted)

# 7. The inherited member: found by its own name, where the dotted name finds no row.
asks, _, _ = drive(LOOKUP, REQUEST, script(
    ran(traceback("TypeError: DataFrame.to_csv() got an unexpected keyword argument 'x'")),
    docs=(NONE, rows(row("pandas.io.formats.to_csv_table"), TO_CSV_ROW))))
check("a member with no row under its subclass is found by its own name, and only the row bearing it is shown",
      searched(asks) == [names("DataFrame.to_csv"), names("to_csv")] and HITS in second(asks)
      and "to_csv_table" not in second(asks))
asks, _, _ = drive(LOOKUP, REQUEST, script(ran(traceback("TypeError: read_csv() got an unexpected keyword argument 'x'")), docs=(
    rows(row("pandas.io.parsers.readers.read_csv", aliases="pandas.io.api.read_csv pandas.read_csv")),)))
check("a row is taken by its name's last part", "pandas.io.parsers.readers.read_csv (pandas 2.0.3)" in second(asks))
asks, _, _ = drive(LOOKUP, REQUEST, script(ran(traceback("TypeError: Regression() got an unexpected keyword argument 'x'")), docs=(
    rows(row("a._base.Base", aliases="a.Regression b.Regression")),)))
check("a row is taken by an alias", "a._base.Base (pandas 2.0.3)" in second(asks))

# 8. A search text no error can write: nothing but the name's own characters leaves the loop.
for line in ("TypeError: x\" OR name : \"y() got an unexpected keyword argument 'k'",
             "AttributeError: module 'a' has no attribute 'b\" OR \"c'",
             "ModuleNotFoundError: No module named 'a\" NEAR(\"b'",
             "ModuleNotFoundError: No module named 'a..b'", "ModuleNotFoundError: No module named '.'",
             "ModuleNotFoundError: No module named '%s'" % ("a" * 129),
             "NameError: name '\u00e9' is not defined",
             "ModuleNotFoundError: No module named 'a* OR b'"):
    asks, _, _ = drive(LOOKUP, REQUEST, script(ran(traceback(line, ("/x/lib/python3.10/a b/\"c.py", "f\" OR \"g")))))
    form = r'\{name aliases\} : "[A-Za-z0-9_.]{1,128}"'
    check("a hostile line sends no text outside the quoted names (%s)" % line[:48].encode("ascii", "replace").decode(),
          second(asks) is not None
          and all(re.fullmatch(form + "(?: AND " + form + ")?", q) and ".." not in q for q in searched(asks)))

# 9. The bounds.
long_error = "START" + "e\u00e9" * 4000 + "\nValueError: the last line"
asks, _, _ = drive(LOOKUP, REQUEST, script(ran(long_error)))
tail = second(asks).split("The end of its error output:\n")[1].split("\n\nAnswer the request")[0]
check("a long error keeps its end, 1024 bytes at most, cut between characters",
      1022 <= len(tail.encode()) <= 1024 and tail.endswith("ValueError: the last line") and "START" not in tail)
big = [row("p.m%d.f" % n, signature="def f(%s)" % ("\u00e9" * 900), body="\u00e8" * 1200) for n in range(5)]
asks, _, _ = drive(LOOKUP, REQUEST, script(ran(traceback("NameError: name 'f' is not defined")), docs=(rows(*big),)))
hits = second(asks).split("in that error:\n")[1].split("\n\nAnswer the request")[0]
check("long hits are three, 2048 bytes in all, each its name and signature first",
      1900 < len(hits.encode()) <= 2048 and re.findall(r"^p\.m\d\.f \(pandas 2\.0\.3\)\ndef f\(", hits, re.M) ==
      ["p.m%d.f (pandas 2.0.3)\ndef f(" % n for n in range(3)] and "p.m3" not in hits)
asks, _, _ = drive(LOOKUP, REQUEST, script(ran(traceback("NameError: name 'f' is not defined")), docs=(rows(big[0]),)))
hits = second(asks).split("in that error:\n")[1].split("\n\nAnswer the request")[0]
check("one long hit has the whole room, its signature cut at 600 bytes and its text after it",
      1900 < len(hits.encode()) <= 2048 and len(hits.split("\n")[1].encode()) in (599, 600) and "\u00e8" in hits)
asks, _, _ = drive(LOOKUP, REQUEST, script(ran("boom"), first="x" * 7000))
check("a reply with no fence is sent whole, its first 6144 bytes",
      "\n\nYour last answer was:\n" + "x" * 6144 + "\n\nThe last program" in second(asks))
asks, _, _ = drive(LOOKUP, REQUEST, script(
    ran("boom"), first="```python\na = 1\n```\n```Python\nb = 2\n```\nOutput:\n```\n5\n```\n```python\nc = "))
check("the reply's last closed fence marked as Python is its code, past an output's",
      "Your last answer was:\nb = 2\n\nThe last" in second(asks))
asks, _, _ = drive(LOOKUP, REQUEST, script(ran("boom"), first="```\na = 1\n```\nthen\n```\nb = 2\n```\n"))
check("with none marked it is the last closed fence", "Your last answer was:\nb = 2\n\nThe last" in second(asks))
for name, first, held in (
        ("a fence of tildes", "Intro\n~~~~python\nb = 2\n~~~~\nDone", "b = 2"),
        ("a longer fence with a shorter one inside", "````python\nb = 2\n```\n5\n```\n````\nDone", "b = 2\n```\n5\n```"),
        ("a fence closed by a longer one", "```py\nb = 2\n`````\nDone", "b = 2"),
        ("a fence that a mark with text after it leaves open", "```py\nb = 2\n```x\n5\n```", "b = 2\n```x\n5"),
        ("a fence of tildes with backticks inside", "~~~python\nb = 2\n```\n~~~\nDone", "b = 2\n```")):
    asks, _, _ = drive(LOOKUP, REQUEST, script(ran("boom"), first=first))
    check("%s is the reply's code" % name, "Your last answer was:\n%s\n\nThe last" % held in second(asks))
asks, _, _ = drive(LOOKUP, REQUEST, script(ran("boom"), first=""))
check("an empty reply leaves its lines out", second(asks).startswith(REQUEST + "\n\nThe last program you ran failed: "))
coded = ran("x").replace('"stderr":"x"', '"stderr_base64":"G1szMW0="')
for name, content in (("an error output that is not text", coded), ("no error output", ran(""))):
    asks, _, _ = drive(LOOKUP, REQUEST, script(content))
    check("%s is said to be none that can be shown" % name,
          "exit status 1. It wrote no error output that can be shown.\n\nAnswer the request" in second(asks))
asks, _, _ = drive(LOOKUP, REQUEST, script('{"id":"0","exit":1,"stderr":"a\\ud800b"}'))
check("a lone surrogate in the error does not cost the turn", "output:\na?b\n\n" in second(asks))
asks, _, _ = drive(LOOKUP, REQUEST, script("the command ran past the clock and was killed. Partial output before the kill:\nraw text"))
check("a partial that is no object is shown as it is", "and was killed. The end of its error output:\nraw text\n\n" in second(asks))

# 10. Halts, cuts and flushes.
halt = {"decode": 1, "halted": "refused"}
asks, _, said = drive(LOOKUP, REQUEST, script("x", first=halt))
check("a first decode halted ends the pass with no reply and asks nothing more",
      asks == ONE_DECODE[:3] + [("end", None)] and '"refused": 0' in said)
asks, _, _ = drive(LOOKUP, REQUEST, script(ran("boom"), cut="unload"))
check("a first decode a leave cut ends the pass with it and asks nothing more",
      asks == ONE_DECODE[:3] + [("end", {"decode": 1})])
asks, _, said = drive(LOOKUP, REQUEST, script(ran("boom"), second={"decode": 2, "halted": "directive"}))
check("a second decode halted ends the pass with no reply", asks[-1] == ("end", None) and '"refused": 0' in said)
for name, seated, flushed in (("not confirmed", False, None), ("that grows the context", True, {"resident_before": 1, "resident_after": 2}),
                              ("that leaves an unseeded context holding tokens", False, {"resident_before": 9, "resident_after": 3}),
                              ("that leaves a seated context empty", True, {"resident_before": 9, "resident_after": 0})):
    asks, _, _ = drive(LOOKUP, REQUEST, script("x", seated=seated, flushes=(flushed,)))
    check("a first flush %s refuses the pass" % name, asks == ["seated", ("flush", 0, None), "refuse"])
    good = SEATED if seated else CLEAN
    asks, _, _ = drive(LOOKUP, REQUEST, script(ran("boom"), seated=seated, flushes=(good, flushed)))
    check("a second flush %s ends the pass with the first decode" % name,
          asks[-2:] == [("flush", 0, None), ("end", {"decode": 1})] and second(asks) is None)

print("== %d passed, %d failed" % (passed, len(failed)))
sys.exit(1 if failed else 0)
