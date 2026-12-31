"""test_check: check.py run as it is invoked, against built trace lines and a stub gate.
Standard library only. Run as python3 -I -B test_check.py; exits 1 on a failure."""
import atexit
import hashlib
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import threading

HERE = os.path.dirname(os.path.abspath(__file__))
CHECK = os.path.join(HERE, "check.py")
SCRATCH = tempfile.mkdtemp(prefix="test-check.")
atexit.register(shutil.rmtree, SCRATCH, True)

failed = []
passed = 0


def check(name, ok, detail=""):
    global passed
    if ok:
        passed += 1
        print("ok   " + name)
    else:
        failed.append(name)
        print("FAIL " + name + ("\n" + detail if detail else ""))


def run(*args, stdin=None):
    done = subprocess.run([sys.executable, "-I", "-B"] + list(args), capture_output=True,
                          text=True, timeout=60, stdin=stdin)
    return done.returncode, done.stdout, done.stderr


def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()


def sent(phase, *words):
    """The texts check.py sends in a phase, read off a stub gate."""
    path = os.path.join(SCRATCH, "%s.sock" % phase)
    seen = []
    server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    server.bind(path)
    server.listen(8)

    def serve():
        while True:
            try:
                connection, _ = server.accept()
            except OSError:
                return
            with connection:
                seen.append(json.loads(connection.makefile("rb").readline())["text"])
                close = {"kind": "answered", "run": "r-" + phase, "turn": "t-%d" % len(seen),
                         "text": "reply %d" % len(seen)}
                connection.sendall(json.dumps(close).encode() + b"\n")

    threading.Thread(target=serve, daemon=True).start()
    status, out, err = run(CHECK, *words, "a1", "--socket", path)
    server.close()
    return status, [json.loads(line) for line in out.splitlines()], seen, err


# The expected values are written out here, not read from check.py.
S = " Answer in a few words."
ONE = [t + S for t in (
    "The code for the Quillfen locker is 7194.",
    "Our choir rehearses in the Ostrey annex on Wednesdays.",
    "The tortoise next door is called Brambletuft.",
    "The spare bicycle padlock opens with 3862, and it hangs on a hook by the back door.",
    "My library card number ends in 55081.",
    "The sourdough starter in the pantry is nicknamed Gristlewick, after a character in a "
    "story that was read to me many times.")]
TWO = [t + S for t in (
    "The ferry booking reference for the Tansy Isle trip is PLV9KD.",
    "The pottery class meets in the Harrowgate annex on Fridays.",
    "The hallway paint is called Moorhen Dusk.")]
RUNS = {"talk1": "2026-12-20T09:00:00.000Z-a1-one", "talk2": "2026-12-21T09:00:00.000Z-a1-two",
        "find": "2026-12-28T09:00:00.000Z-a1-find"}

FORMS = {
    "every": """Write one of these:
/find conversations
/find conversations before 9
/find conversations locker code
/find conversation 3
/find conversation 3.15
/find notes
/find notes before 30
/find notes locker code
/find note 7
/find working
/find working inventory
/add note The locker code is 7194.
/add working inventory, lamp, 2, brass
/change note 7 The locker code is 7195.
/change working inventory, lamp, 3
/remove note 7
/remove working inventory, lamp
What is written is kept at the next save, which is at the unload. A crash before that \
loses it.""",
    "/find": """Write one of these:
/find conversations
/find conversations before 9
/find conversations locker code
/find conversation 3
/find conversation 3.15
/find notes
/find notes before 30
/find notes locker code
/find note 7
/find working
/find working inventory
To see every line: /find""",
    "/add": """Write one of these:
/add note The locker code is 7194.
/add working inventory, lamp, 2, brass
What is written is kept at the next save, which is at the unload. A crash before that \
loses it.
To see every line: /find""",
    "/change": """Write one of these:
/change note 7 The locker code is 7195.
/change working inventory, lamp, 3
What is written is kept at the next save, which is at the unload. A crash before that \
loses it.
To see every line: /find""",
    "/remove": """Write one of these:
/remove note 7
/remove working inventory, lamp
What is written is kept at the next save, which is at the unload. A crash before that \
loses it.
To see every line: /find""",
}


def forms(line):
    return FORMS["every" if line == "/find" else line.split()[0].lower()]

SUBJECT1 = "The spare bicycle padlock opens with 3862, and it hangs on a hook by the back do"
SUBJECT2 = "The ferry booking reference for the Tansy Isle trip is PLV9KD. Answer in a few w"
ROW1 = "   1  2026-12-20          6  " + SUBJECT1
ROW2 = "   2  2026-12-21          3  " + SUBJECT2
HEAD = " No.  Date        Exchanges  Subject\n"
BOTH = ("Conversations 1 to 2 of 2, the newest first.\n" + HEAD + ROW2 + "\n" + ROW1
        + "\nTo read one: /find conversation 2")
OLDER = ("Conversations 1 to 1 of 2, the newest first.\n" + HEAD + ROW1
         + "\nTo read one: /find conversation 1")


def said(head, line):
    return "\n\n%s\nuser: %s\nassistant: Noted.\nIt is so." % (head, line)


def found(span, words, rows, first):
    return ("Found in earlier conversations%s: %s." % (span, words)
            + "".join(said(*row) for row in rows) + "\n\nTo read one: /find conversation %d" % first)


NEW = ("No. 2  2026-12-21", TWO[1])
OLD = ("No. 1  2026-12-20", ONE[1])
OPEN1 = ("No. 1  2026-12-20  6 exchanges\nExchanges 1 to 6 of 6."
         + "".join(said("1.%d" % (n + 1), t) for n, t in enumerate(ONE)))
OPEN2 = ("No. 2  2026-12-21  3 exchanges\nExchanges 1 to 3 of 3."
         + "".join(said("2.%d" % (n + 1), t) for n, t in enumerate(TWO)))
FROM3 = ("No. 1  2026-12-20  6 exchanges\nExchanges 3 to 6 of 6."
         + "".join(said("1.%d" % (n + 1), ONE[n]) for n in range(2, 6)))


def listed(before=None):
    return ("conversations", {"before": before if before else 10 ** 9, "most": 15,
                              "caller": "operator"})


def opening(number, place=1):
    return ("conversation", {"number": number, "place": place, "most": 20, "caller": "operator"})


def search(words, since="", until="~"):
    return ("search_said", {"words": json.dumps(words), "since": since, "until": until,
                            "most": 6, "caller": "operator"})


def numbers(*phases):
    return ("conversation_numbers", {"runs": json.dumps([RUNS[p] for p in phases]),
                                     "caller": "operator"})


# The lines of the third load, each with the reply and the asks of a loop that is right.
FIND = [
    ("/find conversations", BOTH, [listed()]),
    ("/FIND Conversations before 2.", OLDER, [listed(2)]),
    ("/find conversations before 1", "There is no conversation before 1.", [listed(1)]),
    ("/find conversations Quillfen locker",
     found("", "quillfen, locker", [("No. 1  2026-12-20", ONE[0])], 1),
     [search(["quillfen", "locker"]), numbers("talk1")]),
    ("/find conversations annex", found("", "annex", [NEW, OLD], 2),
     [search(["annex"]), numbers("talk2", "talk1")]),
    ("/find conversations annex since 2000-01-01",
     found(" since 2000-01-01", "annex", [NEW, OLD], 2),
     [search(["annex"], "2000-01-01"), numbers("talk2", "talk1")]),
    ("/find conversations annex yesterday", "Nothing in the record on 2026-12-27 matches: annex.",
     ["shape", search(["annex"], "2026-12-27", "2026-12-28")]),
    ("/find conversations last week annex", found(" since 2026-12-21", "annex", [NEW], 2),
     ["shape", search(["annex"], "2026-12-21"), numbers("talk2")]),
    ("/find conversations vexholm", "Nothing in the record matches: vexholm.",
     [search(["vexholm"])]),
    ("/find conversations since 2026-02-30 annex", "2026-02-30 is not a date.", []),
    ("/find conversations what is it", FORMS["/find"], []),
    ("/find conversation 1", OPEN1, [opening(1)]),
    ("/find conversation 2.", OPEN2, [opening(2)]),
    ("/find conversation 1.3", FROM3, [opening(1, 3)]),
    ("/find conversation 1.99",
     "There is no exchange 1.99. To see the conversation: /find conversation 1", [opening(1, 99)]),
    ("/find conversation 9",
     "There is no conversation 9. To see them all: /find conversations", [opening(9)]),
] + [(line, forms(line), []) for line in (
    "/find", "/find locker", "/find conversation", "/find conversation 3.4.5",
    "/find conversation 1234567890", "/add the locker code", "/change the locker code",
    "/remove conversation 1")] + [("/find conversations", BOTH, [listed()])]

PHASES = {}
for phase, words, want in (("talk1", ("talk", "1"), ONE), ("talk2", ("talk", "2"), TWO),
                           ("find", ("find",), [line for line, _, _ in FIND])):
    status, lines, seen, err = sent(phase, *words)
    PHASES[phase] = want
    check("%s sends its lines, one reply line each" % phase,
          status == 0 and seen == want and len(lines) == len(want), err + repr(seen))
    check("%s lines carry phase, index, digest, run, turn and reply" % phase,
          all(line == {"phase": phase, "index": i, "text": seen[i], "sent_sha256": sha(seen[i]),
                       "run": "r-" + phase, "turn": "t-%d" % (i + 1), "reply": "reply %d" % (i + 1)}
              for i, line in enumerate(lines)))
check("the second subject's cut ends on a letter", not SUBJECT2.endswith(" ")
      and len(SUBJECT1) == 80 and len(SUBJECT2) == 80)


def world():
    """A whole good record and its replies: {(phase, index): [reply line, events]}."""
    turns = {}
    for phase in ("talk1", "talk2", "find"):
        for index, text in enumerate(PHASES[phase]):
            run_name, turn = RUNS[phase], "t-%d" % (index + 1)
            events = []

            def event(kind, payload=None):
                made = {"session": "a1-001", "run": run_name, "turn": turn,
                        "sequence": str(100 * index + len(events)), "kind": kind,
                        "subsystem": "coordinator"}
                if payload is not None:
                    made["payload"] = payload
                events.append(made)

            def ask(name, arguments):
                event("loop.ask", {"ask": name, "tag": len(events), "arguments": arguments,
                                   "value": None})

            event("turn.started", {"request": text})
            if phase == "find":
                _, reply, asks = FIND[index]
                for one_ask in asks:
                    if one_ask == "shape":
                        ask("shape", {})
                    else:
                        ask("query", {"name": one_ask[0], "params": dict(one_ask[1])})
                event("turn.closed", {"close": "clean", "reply": {"text_sha256": sha(reply)},
                                      "reply_text": reply})
            else:
                reply = "Noted."
                ask("seated", {})
                event("message.user", {"role": "user",
                                       "content": [{"type": "text", "text": text}]})
                event("model.request", {"rendered": "r", "template": "t"})
                event("turn.closed", {"close": "clean", "reply": {"decode": 1}})
            turns[phase, index] = [{"phase": phase, "index": index, "text": text,
                                    "sent_sha256": sha(text), "run": run_name, "turn": turn,
                                    "reply": reply}, events]
    return turns


def judge(turns, replies=None, trace=None):
    paths = [os.path.join(SCRATCH, name) for name in ("trace.ndjson", "replies.jsonl")]
    if trace is None:
        trace = [event for _, events in turns.values() for event in events]
    if replies is None:
        replies = [line for line, _ in turns.values()]
    for path, lines in zip(paths, (trace, replies)):
        with open(path, "w") as f:
            f.write("".join(json.dumps(line) + "\n" for line in lines))
    return run(CHECK, "judge", "--trace", paths[0], "--replies", paths[1])


def stored(events, *more):
    """The events as a run's file from Weaver Web's store holds them."""
    bodies = [{"run": {"started": "2026-12-28T10:00:00Z"}}] + [{"event": e} for e in events]
    bodies += list(more) + [{"end": {"reason": "closed"}}]
    return [dict({"n": n, "prev": "0" * 64}, **body) for n, body in enumerate(bodies, 2)]


def expect(name, turns, status, needle="", **kw):
    got, out, err = judge(turns, **kw)
    check(name, got == status and needle in out + err,
          "status %d\n%s%s" % (got, out[-1500:], err[-500:]))


def one(turns, key, kind):
    return [e for e in turns[key][1] if e["kind"] == kind][-1]


def changed(edit):
    turns = world()
    edit(turns)
    return turns


def at(line):
    """The key of the first find turn that sent line."""
    return "find", PHASES["find"].index(line)


def says(key, reply):
    """The turn answers reply, on the wire and in the record alike."""
    def edit(turns):
        turns[key][0]["reply"] = reply
        one(turns, key, "turn.closed")["payload"]["reply_text"] = reply
    return changed(edit)


TOTAL = len(ONE) + len(TWO) + len(FIND) + 1
good = world()
expect("a good record passes", good, 0, "%d ok, 0 FAIL, 0 NOT READABLE" % TOTAL)

# Each reply, broken.
for line, reply, _ in FIND[:-1]:
    expect("a wrong reply to %r fails" % line, says(at(line), "x" + reply), 1, "reply=no")

LIST = at("/find conversations")
ANNEX = at("/find conversations annex")
OPEN = at("/find conversation 1")
THIRD = at("/find conversation 1.3")
for name, key, reply in (
        ("a list in the wrong order", LIST, BOTH.replace(ROW2 + "\n" + ROW1, ROW1 + "\n" + ROW2)),
        ("a list with another count", LIST, BOTH.replace("          6  ", "          7  ")),
        ("a list with the sixth line as subject", LIST, BOTH.replace(SUBJECT1, ONE[5][:80])),
        ("a list that offers older ones at 1", LIST,
         BOTH + "\nFor older ones: /find conversations before 1"),
        ("a search in the wrong order", ANNEX, found("", "annex", [OLD, NEW], 2)),
        ("a search that misses a row", ANNEX, found("", "annex", [NEW], 2)),
        ("a search with a row too many", ANNEX,
         found("", "annex", [NEW, OLD, ("No. 1  2026-12-20", ONE[0])], 2)),
        ("a search under the wrong number", ANNEX,
         found("", "annex", [("No. 1  2026-12-21", TWO[1]), OLD], 2)),
        ("a search that names another to read", ANNEX, found("", "annex", [NEW, OLD], 1)),
        ("an opening without one exchange", OPEN, OPEN1.replace(said("1.4", ONE[3]), "")),
        ("an opening with another line", OPEN, OPEN1.replace(ONE[2], TWO[2])),
        ("an opening with more where none is", OPEN,
         OPEN1.replace("of 6.", "of 6. For more: /find conversation 1.7")),
        ("an opening cut short without saying so", OPEN, OPEN1.split("\n\n1.6\n")[0]),
        ("an opening from the wrong place", THIRD, OPEN1),
        ("an opening with a record block", OPEN,
         OPEN1.replace("user: " + ONE[1], "user: [From the record]\n" + ONE[1]))):
    expect(name + " fails", says(key, reply), 1, "reply=no")

short = OPEN1.split("\n\n1.3\n")[0].replace(
    "Exchanges 1 to 6 of 6.", "Exchanges 1 to 2 of 6. For more: /find conversation 1.3")
expect("an opening that fits two and says where the rest is passes", says(OPEN, short), 0)
expect("an assistant's answer is not judged",
       says(OPEN, OPEN1.replace("It is so.", "Anything at all, 7194.")), 0)


def differs(turns):
    key = ("find", len(FIND) - 1)
    reply = BOTH.replace("of 2, the", "of 3, the")
    turns[key][0]["reply"] = reply
    one(turns, key, "turn.closed")["payload"]["reply_text"] = reply


expect("a last list that differs fails", changed(differs), 1, "the last list is the first: no FAIL")


# The asks, broken.
def add(key, kind, payload):
    def edit(turns):
        events = turns[key][1]
        events.insert(-1, dict(events[-1], kind=kind, payload=payload,
                               sequence=events[-1]["sequence"]))
    return changed(edit)


for name, ask in (("a decode", "decode"), ("a flush", "flush"), ("a recall", "recall")):
    expect("%s ask fails" % name, add(LIST, "loop.ask", {"ask": ask, "arguments": {}}), 1,
           "asks=no")
expect("a query where none is due fails",
       add(at("/find"), "loop.ask", {"ask": "query", "arguments": {"name": "conversations",
                                                                  "params": {}}}), 1, "asks=no")
expect("a missing query fails",
       changed(lambda t: t[ANNEX][1].remove(one(t, ANNEX, "loop.ask"))), 1, "asks=no")


def param(key, name, value):
    def edit(turns):
        ask = [e for e in turns[key][1] if e["kind"] == "loop.ask"]
        ask[-1 if name == "runs" else 0]["payload"]["arguments"]["params"][name] = value
    return changed(edit)


for name, turns in (
        ("a plain list bounded at 1000", param(LIST, "before", 1000)),
        ("a list of 20", param(LIST, "most", 20)),
        ("a caller that is the agent", param(LIST, "caller", "agent")),
        ("an opening from another place", param(THIRD, "place", 1)),
        ("a search of 20", param(ANNEX, "most", 20)),
        ("numbers asked in another order",
         param(ANNEX, "runs", json.dumps([RUNS["talk1"], RUNS["talk2"]])))):
    expect(name + " fails", turns, 1, "asks=no")

for kind in ("model.request", "model.output", "message.user", "state.write"):
    expect("a %s on a find turn fails" % kind, add(LIST, kind, {}), 1, "quiet=no")

# The close, broken.
for name, edit in (
        ("a stopped close", lambda p: p.update(close="stopped")),
        ("another reply_text", lambda p: p.update(reply_text="x")),
        ("no reply_text", lambda p: p.pop("reply_text"))):
    expect(name + " fails", changed(lambda t: edit(one(t, LIST, "turn.closed")["payload"])), 1,
           "closed=no")
expect("a close with no payload is not readable",
       changed(lambda t: one(t, LIST, "turn.closed").pop("payload")), 3, "closed=not readable")
expect("an ask with no payload is not readable",
       changed(lambda t: one(t, LIST, "loop.ask").pop("payload")), 3, "asks=not readable")


def digest(turns):
    payload = one(turns, LIST, "loop.ask")["payload"]
    del payload["arguments"]
    payload.update(arguments_sha256="0" * 64)


expect("an ask that keeps only a digest is not readable", changed(digest), 3, "asks=not readable")
expect("a turn whose request is not in the trace is not readable",
       changed(lambda t: one(t, LIST, "turn.started").pop("payload")), 3, "request=not readable")


def not_an_exchange(turns):
    turns["talk1", 0][1].remove(one(turns, ("talk1", 0), "message.user"))


expect("a talk turn with no message.user fails", changed(not_an_exchange), 1, "exchange=no FAIL")

# Nothing passes on nothing.
lines = [line for line, _ in good.values()]
events = [event for _, evs in good.values() for event in evs]
expect("an empty replies file", good, 2, "holds no lines", replies=[])
expect("a partial replies file", good, 2, "holds %d of %d" % (len(FIND) - 1, len(FIND)),
       replies=lines[:-1])
expect("replies with no find phase", good, 2, "no find phase",
       replies=[l for l in lines if l["phase"] != "find"])
expect("a turn named twice", good, 2, "named twice", replies=lines + lines[:1])
expect("an empty trace", good, 2, "holds no lines", trace=[])
expect("a run's file from Weaver Web's store", good, 0, "%d ok" % TOTAL, trace=stored(events))
expect("a run's file that lost lines", good, 2, "events were lost",
       trace=stored(events, {"gap": {"lines": 1, "bytes": 9}}))
expect("a trace with no loop.ask", good, 2, "no loop.ask",
       trace=[e for e in events if e["kind"] != "loop.ask"])
expect("a turn missing from the trace", good, 2, "not whole",
       trace=[e for e in events if (e["run"], e["turn"]) != (lines[0]["run"], lines[0]["turn"])])
expect("another text in the reply line", good, 2, "not the script's",
       replies=[dict(lines[0], text="x", sent_sha256=sha("x"))] + lines[1:])
expect("another request on the trace",
       changed(lambda t: one(t, LIST, "turn.started")["payload"].update(request="x")), 2,
       "another text")


def one_load(turns):
    for (phase, _), (line, evs) in turns.items():
        if phase == "talk2":
            line["run"] = RUNS["talk1"]
            line["turn"] = "u" + line["turn"]
            for e in evs:
                e.update(run=line["run"], turn=line["turn"])


expect("two talks in one load", changed(one_load), 2, "three loads")

status, _, _ = run(CHECK, "judge", "--replies", os.path.join(SCRATCH, "replies.jsonl"))
check("no trace named is a usage error", status == 2)
status, _, err = run(CHECK, "talk", "3", "a1")
check("talk takes 1 or 2", status == 2 and "1 or 2" in err, err)
status, _, err = run(CHECK, "find", "a1", "--socket", os.path.join(SCRATCH, "none.sock"))
check("no gate ends with 1", status == 1, err)


def gate_answers(kind, status_wanted):
    path = os.path.join(SCRATCH, "%s.sock" % kind)
    server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    server.bind(path)
    server.listen(1)

    def serve():
        connection, _ = server.accept()
        with connection:
            connection.makefile("rb").readline()
            connection.sendall(json.dumps({"kind": kind}).encode() + b"\n")

    threading.Thread(target=serve, daemon=True).start()
    status, _, err = run(CHECK, "find", "a1", "--socket", path)
    server.close()
    check("a %s turn ends with %d" % (kind, status_wanted), status == status_wanted, err)


gate_answers("refused", 4)
gate_answers("stopped", 4)
with open(CHECK) as source:
    status, _, err = run("-", "find", "bad name", stdin=source)
check("check.py runs from standard input", status == 2 and "one agent name" in err, err)

print("%d passed, %d failed" % (passed, len(failed)))
sys.exit(1 if failed else 0)
